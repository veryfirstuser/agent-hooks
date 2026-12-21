// Copyright (c) Microsoft. All rights reserved.

//! Step-by-step emission for hosts written in another language.
//!
//! A language binding cannot hand the runtime Rust closures, and calling back into its
//! language from inside a poll would tie the core to that language's scheduler. Instead,
//! every seam that runs user code (interceptor, approval resolver, redactor, identity
//! provider and control-failure notifier) becomes a *call*: [`HostedEmission::step`]
//! returns the calls to make, the host makes them in its own way, reports each one with
//! [`HostedEmission::answer`], and steps again until the emission is done. All rules
//! stay here: validation, composition, approval checks, identity and records.
//!
//! The host enforces deadlines, because only it can cancel its own code. Each call
//! carries the resolved `timeout_ms`.

use super::builder::RawHandler;
use super::wire::{decode, WireResult};
use super::*;
use futures_util::future::BoxFuture;
use serde::Deserialize;
use std::cell::RefCell;
use std::collections::HashMap;
use std::future::poll_fn;
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Context, Poll, Waker};

/// How a call to user code ended.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CallOutcome {
    /// It returned; the value is its JSON text.
    Returned,
    /// It raised.
    Failed,
    /// It exceeded `timeout_ms`.
    TimedOut,
    /// It was cancelled. Never continues under `on_error: continue` (§6.3.1).
    Cancelled,
    /// It returned something with no JSON form.
    Invalid,
}

impl CallOutcome {
    pub fn from_wire(name: &str) -> Option<Self> {
        Some(match name {
            "returned" => Self::Returned,
            "failed" => Self::Failed,
            "timed_out" => Self::TimedOut,
            "cancelled" => Self::Cancelled,
            "invalid" => Self::Invalid,
            _ => return None,
        })
    }
}

/// What a host can honour, as its binding describes it to [`HostedEmitter::load`].
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HostDescription {
    capabilities: Vec<String>,
    #[serde(default)]
    interception_points: Option<Vec<InterceptionPoint>>,
    #[serde(default)]
    tool_seam_host_error: Option<String>,
    #[serde(default)]
    exposure_bound: Option<String>,
    #[serde(default)]
    kinds: Vec<String>,
    #[serde(default)]
    identity_providers: Vec<String>,
    #[serde(default)]
    approval_resolvers: Vec<String>,
    #[serde(default)]
    approval_redactors: Vec<String>,
    #[serde(default)]
    control_failure_notifier: bool,
    /// Permits the `ctk.*` kinds (§7.7.5).
    #[serde(default)]
    conformance: bool,
}

/// Why [`HostedEmitter::load`] produced no emitter.
#[derive(Debug)]
pub enum HostedLoadError {
    /// The binding described the host wrongly. Payload-free.
    Host(String),
    Declaration(DeclarationError),
}

impl HostDescription {
    fn registry(self) -> Result<HostRegistry, HostedLoadError> {
        let host = |detail: String| HostedLoadError::Host(detail);
        let capabilities: Vec<_> = self
            .capabilities
            .iter()
            .map(|name| Capability::from_wire(name))
            .collect();
        if !capabilities.iter().all(Capability::is_known) {
            return Err(host("unknown host capability (see spec §13.1)".into()));
        }
        let mut surface = HostSurface::from_capabilities(capabilities);
        if let Some(points) = self.interception_points {
            surface = surface.with_interception_points(points);
        }
        if let Some(name) = &self.tool_seam_host_error {
            let posture = ToolSeamHostError::from_wire(name);
            if !posture.is_known() {
                return Err(host("unknown tool_seam_host_error (see spec §13.1)".into()));
            }
            surface = surface.with_tool_seam_host_error(posture);
        }
        if let Some(bound) = self.exposure_bound {
            surface = surface.with_exposure_bound(bound);
        }
        let mut registry = if self.conformance {
            HostRegistry::for_conformance(surface)
        } else {
            HostRegistry::new(surface)
        }
        .with_hosted_seams()
        .with_timeout_timer(approval_deadline);
        for kind in self.kinds {
            registry = registry
                .add_boxed_managed_kind(kind, |definition| interceptor(definition.id.clone()))
                .map_err(|error| host(error.to_string()))?;
        }
        for name in self.identity_providers {
            registry = registry.add_identity_provider(name, HostedIdentityProvider);
        }
        for name in self.approval_resolvers {
            registry = registry.add_raw_approval_resolver(name, resolve_approval);
        }
        for name in self.approval_redactors {
            // The emitter asks the host instead; see `HookEmitter::redact`.
            registry = registry.add_approval_redactor(name, |_| Err(NOT_IN_PROCESS));
        }
        if self.control_failure_notifier {
            registry = registry.on_control_failure(|_| Err(NOT_IN_PROCESS));
        }
        Ok(registry)
    }
}

/// Fails closed if a hosted seam were ever invoked as in-process code.
const NOT_IN_PROCESS: WireError = WireError("this seam runs in the host language");

struct HostedIdentityProvider;

impl IdentityProvider for HostedIdentityProvider {
    fn provider_name(&self) -> &str {
        "hosted"
    }
    fn compute(&self, _: InterceptionPoint, _: &Json) -> WireResult<String> {
        Err(NOT_IN_PROCESS)
    }
}

enum Slot {
    Waiting(Option<Waker>),
    Answered(CallOutcome, String),
}

/// The calls of one emission.
#[derive(Default)]
struct Exchange {
    next_id: u64,
    /// JSON text of the calls the host has not been given yet.
    announced: Vec<String>,
    slots: HashMap<u64, Slot>,
    /// The deadline of the approval call about to be made.
    approval_timeout_ms: Option<u64>,
    approval_timed_out: bool,
}

type SharedExchange = Arc<Mutex<Exchange>>;

fn lock(exchange: &SharedExchange) -> MutexGuard<'_, Exchange> {
    exchange.lock().unwrap_or_else(|e| e.into_inner())
}

thread_local! {
    /// The exchange of the emission being polled on this thread. Emitters are shared by
    /// concurrent emissions, so a seam finds its own emission here.
    static CURRENT: RefCell<Option<SharedExchange>> = const { RefCell::new(None) };
}

fn current() -> Option<SharedExchange> {
    CURRENT.with(|slot| slot.borrow().clone())
}

/// Sets [`CURRENT`] for one poll, and restores it even if the poll panics.
struct Entered(Option<SharedExchange>);

impl Entered {
    fn new(exchange: &SharedExchange) -> Self {
        Self(CURRENT.with(|slot| slot.replace(Some(exchange.clone()))))
    }
}

impl Drop for Entered {
    fn drop(&mut self) {
        CURRENT.with(|slot| *slot.borrow_mut() = self.0.take());
    }
}

fn text(value: &str) -> String {
    serde_json::to_string(value).expect("a string always serializes")
}

fn number_or_null(value: Option<u64>) -> String {
    value.map_or_else(|| "null".to_owned(), |n| n.to_string())
}

/// Announces one call and waits for its answer. `fields` is the JSON text of the members
/// specific to `kind`; it is spliced, not re-encoded, so payload tokens stay as written.
async fn ask(kind: &str, fields: String) -> (CallOutcome, String) {
    let Some(exchange) = current() else {
        // The emission is not driven by a HostedEmission: there is no host to ask.
        return (CallOutcome::Failed, String::new());
    };
    let id = {
        let mut state = lock(&exchange);
        let id = state.next_id;
        state.next_id += 1;
        state
            .announced
            .push(format!(r#"{{"id":{id},"kind":"{kind}",{fields}}}"#));
        state.slots.insert(id, Slot::Waiting(None));
        id
    };
    poll_fn(move |context| {
        let mut state = lock(&exchange);
        match state.slots.remove(&id) {
            Some(Slot::Answered(outcome, value)) => Poll::Ready((outcome, value)),
            _ => {
                state
                    .slots
                    .insert(id, Slot::Waiting(Some(context.waker().clone())));
                Poll::Pending
            }
        }
    })
    .await
}

fn interceptor(binding: String) -> Box<RawHandler> {
    Box::new(move |call: RawHookCall| {
        let fields = format!(
            r#""binding":{},"interception_point":{},"timeout_ms":{},"request":{}"#,
            text(&binding),
            text(call.point.as_str()),
            number_or_null(call.timeout_ms),
            call.request.as_raw_str()
        );
        Box::pin(async move {
            match ask("interceptor", fields).await {
                (CallOutcome::Returned, value) => RawHookOutcome::RawJson(value),
                (CallOutcome::Failed, _) => RawHookOutcome::Failed,
                (CallOutcome::TimedOut, _) => RawHookOutcome::TimedOut,
                (CallOutcome::Cancelled, _) => RawHookOutcome::Cancelled,
                (CallOutcome::Invalid, _) => RawHookOutcome::Invalid,
            }
        })
    })
}

/// The runtime starts this timer just before it consults the resolver. The host keeps the
/// time, so the timer only fires when the host reports the consultation as timed out.
fn approval_deadline(timeout_ms: u64) -> BoxFuture<'static, ()> {
    let exchange = current();
    if let Some(exchange) = &exchange {
        lock(exchange).approval_timeout_ms = Some(timeout_ms);
    }
    Box::pin(poll_fn(move |_| match &exchange {
        Some(exchange) if lock(exchange).approval_timed_out => Poll::Ready(()),
        _ => Poll::Pending,
    }))
}

fn resolve_approval(request: Json) -> BoxFuture<'static, WireResult<Json>> {
    let exchange = current();
    let timeout_ms = exchange.as_ref().and_then(|exchange| {
        let mut state = lock(exchange);
        state.approval_timed_out = false;
        state.approval_timeout_ms.take()
    });
    let fields = format!(
        r#""timeout_ms":{},"request":{}"#,
        number_or_null(timeout_ms),
        request.as_raw_str()
    );
    Box::pin(async move {
        match ask("approval", fields).await {
            (CallOutcome::Returned, value) => Json::from_raw_str(&value),
            (CallOutcome::TimedOut, _) if timeout_ms.is_some() => {
                if let Some(exchange) = &exchange {
                    lock(exchange).approval_timed_out = true;
                }
                // The deadline above now ends this consultation.
                std::future::pending().await
            }
            _ => Err(WireError("approval resolver failed")),
        }
    })
}

pub(super) async fn identity(point: InterceptionPoint, request: &Json) -> WireResult<String> {
    let fields = format!(
        r#""interception_point":{},"request":{}"#,
        text(point.as_str()),
        request.as_raw_str()
    );
    match ask("identity", fields).await {
        (CallOutcome::Returned, value) => decode(&Json::from_raw_str(&value)?),
        _ => Err(WireError("custom identity provider failed")),
    }
}

pub(super) async fn redact(context: &Json) -> WireResult<Json> {
    let fields = format!(r#""context":{}"#, context.as_raw_str());
    match ask("redact", fields).await {
        (CallOutcome::Returned, value) => Json::from_raw_str(&value),
        _ => Err(WireError("approval redactor failed")),
    }
}

pub(super) async fn notify(notice: &ControlFailureNotice) -> WireResult<()> {
    let fields = format!(
        r#""index":{},"binding":{},"reason":{},"message":{},"interception_point":{}"#,
        notice.index,
        text(&notice.label),
        text(notice.reason.as_str()),
        text(&notice.message),
        text(notice.point.as_str())
    );
    match ask("notify", fields).await {
        (CallOutcome::Returned, _) => Ok(()),
        _ => Err(WireError("control-failure notifier failed")),
    }
}

/// A sealed emitter whose user code runs in another language.
pub struct HostedEmitter(Arc<HookEmitter>);

impl HostedEmitter {
    /// Loads a host declaration (§7.7) against `host`, the JSON description of what the
    /// host registered. The host instantiates its own binding kinds afterwards, from
    /// [`Self::declaration_json`].
    pub fn load(document: &str, host: &str) -> Result<Self, HostedLoadError> {
        let host: HostDescription = serde_json::from_str(host)
            .map_err(|_| HostedLoadError::Host("invalid host description".into()))?;
        HookEmitter::from_declaration_str(document, &host.registry()?)
            .map(|emitter| Self(Arc::new(emitter)))
            .map_err(HostedLoadError::Declaration)
    }

    /// The resolved declaration in RFC 8785 form (§7.7.7).
    pub fn declaration_json(&self) -> &str {
        self.0
            .declaration()
            .expect("a hosted emitter is always loaded from a declaration")
            .canonical_json()
    }

    /// Starts one emission. Nothing runs until [`HostedEmission::step`].
    pub fn emit(&self, request: String) -> HostedEmission {
        let emitter = self.0.clone();
        HostedEmission {
            exchange: SharedExchange::default(),
            work: Some(Box::pin(async move { emitter.emit_raw(&request).await })),
        }
    }

    /// Retained records, oldest first, as a JSON array.
    pub fn buffered_records_json(&self) -> String {
        serde_json::to_string(&self.0.buffered_records()).expect("records serialize")
    }

    /// Records evicted because of `records.max_buffered`.
    pub fn dropped_records(&self) -> u64 {
        self.0.dropped_records()
    }
}

/// One emission in progress. Dropping it abandons the emission without a record, so a
/// host that is cancelled answers its open calls with [`CallOutcome::Cancelled`] first.
pub struct HostedEmission {
    exchange: SharedExchange,
    work: Option<BoxFuture<'static, RawEmitResult>>,
}

impl HostedEmission {
    /// Reports how the call `id` ended. `value` is read only for
    /// [`CallOutcome::Returned`]. Refuses an id that is not waiting for an answer.
    pub fn answer(&self, id: u64, outcome: CallOutcome, value: String) -> Result<(), WireError> {
        let mut state = lock(&self.exchange);
        match state.slots.get_mut(&id) {
            Some(slot @ Slot::Waiting(_)) => {
                let Slot::Waiting(waker) = std::mem::replace(slot, Slot::Answered(outcome, value))
                else {
                    unreachable!("matched above");
                };
                drop(state);
                if let Some(waker) = waker {
                    waker.wake();
                }
                Ok(())
            }
            _ => Err(WireError("no call with this id is waiting for an answer")),
        }
    }

    /// Runs the emission until it needs the host. Returns JSON text, either
    /// `{"done":false,"calls":[...]}` with the calls not returned before, or
    /// `{"done":true,"proceeds":...,"request":...,"verdict":...,"record":...}`.
    pub fn step(&mut self) -> Result<String, WireError> {
        let work = self
            .work
            .as_mut()
            .ok_or(WireError("the emission is already done"))?;
        let polled = {
            let _entered = Entered::new(&self.exchange);
            work.as_mut().poll(&mut Context::from_waker(Waker::noop()))
        };
        let Poll::Ready(result) = polled else {
            let calls = std::mem::take(&mut lock(&self.exchange).announced);
            return Ok(format!(r#"{{"done":false,"calls":[{}]}}"#, calls.join(",")));
        };
        self.work = None;
        Ok(format!(
            r#"{{"done":true,"proceeds":{},"request":{},"verdict":{},"record":{}}}"#,
            result.proceeds,
            result.request.as_raw_str(),
            result.verdict.raw.as_raw_str(),
            serde_json::to_string(&result.record)
                .map_err(|_| WireError("cannot serialize record"))?
        ))
    }
}
