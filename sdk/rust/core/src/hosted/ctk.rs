// Copyright (c) Microsoft. All rights reserved.

//! Conformance support for the hosted runtime (§13.2).
//!
//! Each SDK runs the vectors through its own emitter, but the parts that must not differ
//! between SDKs live here: the scripted agent, the scripted seams, the declaration a
//! vector stands for, and the assertions. An SDK's test supplies only the emitter.

use super::FfiError;
use crate::ctk_engine::{self, RunRecord};
use crate::{draft, v08};
use futures_util::future::BoxFuture;
use serde::{Deserialize, Serialize};
use serde_json::value::{to_raw_value, RawValue};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::future::poll_fn;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};

type Raw = Box<RawValue>;
type Fault = Box<dyn std::error::Error + Send + Sync>;

fn bad(detail: impl ToString) -> FfiError {
    super::misuse(detail)
}

fn raw<T: Serialize + ?Sized>(value: &T) -> Raw {
    to_raw_value(value).expect("serializable CTK data")
}

fn object<const N: usize>(fields: [(&str, Raw); N]) -> Raw {
    raw(&BTreeMap::from(fields))
}

fn member(object: &RawValue, key: &str) -> Result<Raw, Fault> {
    serde_json::from_str::<BTreeMap<String, Raw>>(object.get())?
        .remove(key)
        .ok_or_else(|| format!("no member {key}").into())
}

fn typed<T: for<'de> Deserialize<'de>>(value: &RawValue) -> Result<T, Fault> {
    Ok(serde_json::from_str(value.get())?)
}

// ---- the scripted agent ----------------------------------------------------

/// A vector's `scenario`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    input: Raw,
    #[serde(default)]
    tools: Vec<Tool>,
    #[serde(default)]
    skills: Vec<Skill>,
    /// Loads the host performs on its own account, before the first model call.
    #[serde(default)]
    skill_loads: Vec<SkillLoad>,
    model_script: Vec<ModelStep>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tool {
    name: String,
    #[serde(rename = "schema")]
    _schema: Option<Raw>,
    behavior: Vec<Behavior>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Skill {
    name: String,
    behavior: Vec<Behavior>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SkillLoad {
    id: String,
    name: String,
    args: Raw,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Behavior {
    when_args: Option<Value>,
    #[serde(rename = "return")]
    value: Raw,
    #[serde(default)]
    is_error: bool,
    /// Tools only: the skill this invocation loads with args `{}`. The skill result
    /// replaces `value`.
    loads_skill: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ModelStep {
    respond: ModelResponse,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ModelResponse {
    content: Raw,
    tool_calls: Vec<Raw>,
    finish_reason: String,
    #[serde(skip_serializing)]
    stream: Option<Vec<String>>,
    #[serde(default, skip_serializing)]
    stream_truncated: bool,
}

/// What a run did, beyond what its records say.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    /// `completed` or `blocked`.
    pub outcome: &'static str,
    pub final_output: Value,
    pub tool_invocations: Vec<Value>,
    /// Loads the mock skill loader performed, in order.
    pub skill_loads: Vec<Value>,
}

/// The result of one emission, as far as an agent acts on it.
#[derive(Deserialize)]
struct Emitted {
    proceeds: bool,
    /// The effective request.
    request: Raw,
    reason: Option<String>,
}

#[derive(Default)]
struct Mailbox {
    request: Option<String>,
    reply: Option<Emitted>,
}

/// An agent that follows a [`Scenario`] and emits at every point, as a conformant host
/// does. It buffers caller-bound output and continues after a `host_error:*` deny at a
/// tool or skill point (§6.2).
pub struct Agent {
    mailbox: Arc<Mutex<Mailbox>>,
    work: BoxFuture<'static, Result<Run, Fault>>,
    run: Option<Run>,
}

impl Agent {
    pub fn new(spec: &str, scenario: Scenario) -> Self {
        let mailbox = Arc::<Mutex<Mailbox>>::default();
        let host = Host {
            spec: spec.to_owned(),
            mailbox: mailbox.clone(),
            scenario,
            run: Run::default(),
        };
        Self {
            mailbox,
            work: Box::pin(host.session()),
            run: None,
        }
    }

    /// Continues with the result of the previous emission (`None` at first), as
    /// `{"proceeds","request","reason"}`. Returns the next request to emit, or `None`
    /// when the session is over.
    pub fn next(&mut self, result: Option<&str>) -> Result<Option<String>, Fault> {
        if self.run.is_some() {
            return Err("the session is over".into());
        }
        if let Some(result) = result {
            self.mailbox.lock().unwrap().reply = Some(serde_json::from_str(result)?);
        }
        match self
            .work
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
        {
            Poll::Ready(run) => {
                self.run = Some(run?);
                Ok(None)
            }
            Poll::Pending => {
                let request = self.mailbox.lock().unwrap().request.take();
                request.map(Some).ok_or_else(|| "a result is due".into())
            }
        }
    }

    /// The finished run.
    pub fn run(&self) -> Option<&Run> {
        self.run.as_ref()
    }
}

struct Host {
    spec: String,
    mailbox: Arc<Mutex<Mailbox>>,
    scenario: Scenario,
    run: Run,
}

struct Loaded {
    value: Raw,
    is_error: bool,
}

/// The error a host surfaces in place of a blocked action (§6.2). It carries no content.
fn blocked(result: &Emitted) -> Raw {
    raw(&format!(
        "blocked: {}",
        result.reason.as_deref().unwrap_or("")
    ))
}

/// The first behavior whose `when_args` equals the arguments, or that has none.
fn behavior<'a>(clauses: &'a [Behavior], args: &Value, what: &str) -> Result<&'a Behavior, Fault> {
    clauses
        .iter()
        .find(|b| b.when_args.as_ref().is_none_or(|v| v == args))
        .ok_or_else(|| format!("no matching behavior for {what}").into())
}

impl Host {
    async fn emit<const N: usize>(
        &self,
        point: &str,
        fields: [(&str, Raw); N],
    ) -> Result<Emitted, Fault> {
        let mut request = BTreeMap::from(fields);
        request.insert("spec", raw(&self.spec));
        request.insert("interception_point", raw(point));
        // A fixed clock makes the records of independently built emitters comparable.
        request.insert("timestamp", raw("2026-01-01T00:00:00Z"));
        self.mailbox.lock().unwrap().request = Some(serde_json::to_string(&request)?);
        let mailbox = self.mailbox.clone();
        Ok(
            poll_fn(move |_| match mailbox.lock().unwrap().reply.take() {
                Some(reply) => Poll::Ready(reply),
                None => Poll::Pending,
            })
            .await,
        )
    }

    async fn session(mut self) -> Result<Run, Fault> {
        let output = self.turn().await?;
        let (outcome, reason, output) = match output {
            Some(output) => ("completed", "completed", output),
            None => ("blocked", "error", Value::Null),
        };
        // Shutdown reports a completed or blocked turn; it does not guard it.
        self.emit(
            "agent_shutdown",
            [("summary", raw(&json!({"reason": reason})))],
        )
        .await?;
        self.run.outcome = outcome;
        self.run.final_output = output;
        Ok(self.run)
    }

    /// Returns the final output, or `None` if a deny ended the turn.
    async fn turn(&mut self) -> Result<Option<Value>, Fault> {
        let mut registered: Vec<_> = self.scenario.tools.iter().map(|t| &t.name).collect();
        registered.sort();
        if registered.windows(2).any(|w| w[0] == w[1]) {
            return Err("duplicate tool registration".into());
        }
        let init = raw(&json!({"tools_registered": registered}));
        if !self
            .emit("agent_startup", [("agent_init", init)])
            .await?
            .proceeds
        {
            return Ok(None);
        }
        let input = self
            .emit("input", [("input", self.scenario.input.clone())])
            .await?;
        if !input.proceeds {
            return Ok(None);
        }
        let input = member(&input.request, "input")?;
        let mut messages = vec![object([
            ("role", member(&input, "role")?),
            ("content", member(&input, "content")?),
        ])];
        for load in std::mem::take(&mut self.scenario.skill_loads) {
            let load = object([
                ("id", raw(&load.id)),
                ("name", raw(&load.name)),
                ("args", load.args),
            ]);
            let loaded = self.load_skill(load).await?;
            messages.push(object([("role", raw("user")), ("content", loaded.value)]));
        }
        let model = raw(&json!({"id": "mock"}));
        for step in std::mem::take(&mut self.scenario.model_script) {
            if step.respond.stream.is_some() || step.respond.stream_truncated {
                return Err("a stream scenario requires incremental_output".into());
            }
            let pre = self
                .emit(
                    "pre_model_call",
                    [("model", model.clone()), ("messages", raw(&messages))],
                )
                .await?;
            if !pre.proceeds {
                return Ok(None);
            }
            messages = typed(&member(&pre.request, "messages")?)?;
            // Serialize the scripted response directly, never through Value: the integer
            // in AH-CTK-091 must reach the emitter as written.
            let post = self
                .emit(
                    "post_model_call",
                    [("model", model.clone()), ("response", raw(&step.respond))],
                )
                .await?;
            if !post.proceeds {
                return Ok(None);
            }
            let response = member(&post.request, "response")?;
            let calls: Vec<Raw> = typed(&member(&response, "tool_calls")?)?;
            let content = member(&response, "content")?;
            if calls.is_empty() {
                if content.get() == "null" {
                    break;
                }
                let output = self
                    .emit("output", [("output", object([("content", content)]))])
                    .await?;
                if !output.proceeds {
                    return Ok(None);
                }
                let output = member(&output.request, "output")?;
                return Ok(Some(typed(&member(&output, "content")?)?));
            }
            for call in calls {
                let value = self.call_tool(call).await?;
                messages.push(object([("role", raw("tool")), ("content", value)]));
            }
            let content = if content.get() == "null" {
                raw("")
            } else {
                content
            };
            messages.push(object([("role", raw("assistant")), ("content", content)]));
        }
        Ok(Some(Value::Null))
    }

    async fn call_tool(&mut self, call: Raw) -> Result<Raw, Fault> {
        let pre = self.emit("pre_tool_call", [("tool_call", call)]).await?;
        if !pre.proceeds {
            return Ok(blocked(&pre));
        }
        let call = member(&pre.request, "tool_call")?;
        let id: String = typed(&member(&call, "id")?)?;
        let name: String = typed(&member(&call, "name")?)?;
        let args: Value = typed(&member(&call, "args")?)?;
        let tool = self
            .scenario
            .tools
            .iter()
            .find(|t| t.name == name)
            .ok_or_else(|| format!("unregistered tool {name}"))?;
        let clause = behavior(&tool.behavior, &args, &format!("tool {name}"))?;
        let direct = Loaded {
            value: clause.value.clone(),
            is_error: clause.is_error,
        };
        let skill = clause.loads_skill.clone();
        self.run
            .tool_invocations
            .push(json!({"name": name, "args": args}));
        let outcome = match skill {
            Some(skill) => {
                let load = json!({"id": format!("{id}-skill"), "name": skill, "args": {}});
                self.load_skill(raw(&load)).await?
            }
            None => direct,
        };
        let result = object([
            ("value", outcome.value),
            ("is_error", raw(&outcome.is_error)),
        ]);
        let post = self
            .emit(
                "post_tool_call",
                [("tool_call", call), ("tool_result", result)],
            )
            .await?;
        if !post.proceeds {
            return Ok(blocked(&post));
        }
        member(&member(&post.request, "tool_result")?, "value")
    }

    /// Loads one skill between its two points (§3.1). A blocked load yields an error
    /// without the skill content.
    async fn load_skill(&mut self, load: Raw) -> Result<Loaded, Fault> {
        let refused = |result: Emitted| Loaded {
            value: blocked(&result),
            is_error: true,
        };
        let pre = self.emit("pre_skill_load", [("skill_load", load)]).await?;
        if !pre.proceeds {
            return Ok(refused(pre));
        }
        let load = member(&pre.request, "skill_load")?;
        let name: String = typed(&member(&load, "name")?)?;
        let args: Value = typed(&member(&load, "args")?)?;
        let skill = self
            .scenario
            .skills
            .iter()
            .find(|s| s.name == name)
            .ok_or_else(|| format!("unknown skill {name}"))?;
        let clause = behavior(&skill.behavior, &args, &format!("skill {name}"))?;
        let (value, is_error) = (clause.value.clone(), clause.is_error);
        self.run
            .skill_loads
            .push(json!({"name": name, "args": args}));
        let result = object([("value", value), ("is_error", raw(&is_error))]);
        let post = self
            .emit(
                "post_skill_load",
                [("skill_load", load), ("skill_result", result)],
            )
            .await?;
        if !post.proceeds {
            return Ok(refused(post));
        }
        Ok(Loaded {
            value: member(&member(&post.request, "skill_result")?, "value")?,
            is_error,
        })
    }
}

// ---- one vector ------------------------------------------------------------

/// The parts of a vector that configure an emitter.
#[derive(Deserialize)]
struct Setup {
    scenario: Scenario,
    host_declaration: Option<Raw>,
    mode: Option<Value>,
    composition: Option<Value>,
    #[serde(default = "default_provider")]
    identity_provider: Option<String>,
    interceptor_script: Option<Vec<Value>>,
    interceptor_scripts: Option<Vec<Vec<Value>>>,
    #[serde(default)]
    approval_script: Vec<Value>,
    #[serde(default)]
    redact_for_approval: Vec<String>,
}

fn default_provider() -> Option<String> {
    Some("jcs-sha256".to_owned())
}

/// One vector being run against an SDK's emitter.
///
/// The SDK registers the kinds `ctk.scripted` and `ctk.managed` (config `{"script": i}`),
/// the identity provider `ctk-fault`, the resolver `ctk-scripted` and the redactor
/// `ctk-redact`, loads [`Self::document`], and emits what [`Self::next`] asks for.
pub struct VectorRun {
    spec: String,
    vector: Value,
    document: String,
    scripts: Vec<Vec<Value>>,
    approval: Vec<Value>,
    redact: Vec<String>,
    recorded: Vec<Value>,
    agent: Agent,
}

/// The seam faults, which the SDK injects in its own language.
fn fault(name: &str) -> String {
    json!({"fault": name}).to_string()
}

fn returned(value: &Value) -> String {
    json!({"return": value}).to_string()
}

impl VectorRun {
    /// `spec` is the version to run under, one of [`super::SUPPORTED_SPECS`].
    pub fn new(spec: &str, vector: &str) -> Result<Self, FfiError> {
        if !super::SUPPORTED_SPECS.contains(&spec) {
            return Err(bad("unsupported spec"));
        }
        let setup: Setup = serde_json::from_str(vector).map_err(bad)?;
        let scripts = match (setup.interceptor_script, setup.interceptor_scripts) {
            (Some(_), Some(_)) => return Err(bad("two kinds of interceptor scripts")),
            (_, Some(scripts)) => scripts,
            (script, None) => vec![script.unwrap_or_default()],
        };
        let document = match setup.host_declaration {
            Some(document) => document.get().to_owned(),
            // The same configuration, written as the declaration it stands for.
            None => {
                let mut configuration = json!({
                    "identity_provider": setup.identity_provider,
                    "approval": {
                        "resolver": (!setup.approval_script.is_empty()).then_some("ctk-scripted"),
                        "redactor": (!setup.redact_for_approval.is_empty()).then_some("ctk-redact"),
                    },
                });
                if let Some(mode) = setup.mode {
                    configuration["mode"] = mode;
                }
                if let Some(composition) = setup.composition {
                    configuration["composition"] = composition;
                }
                let bindings: Vec<_> = (0..scripts.len())
                    .map(|i| {
                        json!({
                            "id": format!("interceptor-{i}"),
                            "kind": "ctk.scripted",
                            "config": {"script": i},
                        })
                    })
                    .collect();
                json!({"spec": spec, "configuration": configuration, "bindings": bindings})
                    .to_string()
            }
        };
        Ok(Self {
            spec: spec.to_owned(),
            vector: serde_json::from_str(vector).map_err(bad)?,
            document,
            scripts,
            approval: setup.approval_script,
            redact: setup.redact_for_approval,
            recorded: Vec::new(),
            agent: Agent::new(spec, setup.scenario),
        })
    }

    /// Why a host with `capabilities` skips this vector, if it does.
    pub fn skip_reason(&self, capabilities: &[&str]) -> Option<String> {
        ctk_engine::should_skip(&self.vector, capabilities)
    }

    /// The declaration to load, as JSON text.
    pub fn document(&self) -> &str {
        &self.document
    }

    /// How many interceptor scripts there are. A kind factory refuses any other index.
    pub fn script_count(&self) -> usize {
        self.scripts.len()
    }

    /// Scripted interceptor `script`: `{"return": <response>}` or `{"fault": <name>}`.
    /// Script 0 also records the request (§13.2).
    pub fn intercept(&mut self, script: usize, request: &str) -> Result<String, FfiError> {
        let request: Value = serde_json::from_str(request).map_err(bad)?;
        let rules = self
            .scripts
            .get(script)
            .ok_or_else(|| bad("no such interceptor script"))?;
        let rule = ctk_engine::matching_rule(rules, &request);
        let answer = match rule.and_then(|r| r.get("fault")).and_then(Value::as_str) {
            Some("malformed_verdict") => returned(&json!({"verdict": {"decision": "transform"}})),
            Some(name) => fault(name),
            None => match rule.and_then(|r| r.get("return")) {
                Some(response) => returned(response),
                None => returned(&json!({"verdict": {"decision": "allow"}})),
            },
        };
        if script == 0 {
            self.recorded.push(request);
        }
        Ok(answer)
    }

    /// The scripted approval resolver: `{"return": <resolution>}` or `{"fault": <name>}`.
    pub fn resolve(&self, request: &str) -> Result<String, FfiError> {
        let fields: BTreeMap<String, Raw> = serde_json::from_str(request).map_err(bad)?;
        let field = |name: &str| {
            fields
                .get(name)
                .ok_or_else(|| bad(format!("approval request has no {name}")))
        };
        let context = field("context")?;
        let view: Value = typed(context).map_err(bad)?;
        let mut identity: Value = typed(field("context_identity")?).map_err(bad)?;
        let Some(script) = self
            .approval
            .iter()
            .find(|rule| ctk_engine::rule_matches(rule, &view))
            .map(|rule| &rule["resolve"])
        else {
            return Ok(returned(
                &json!({"outcome": "unresolved", "context_identity": identity}),
            ));
        };
        if let Some(name) = script.get("fault").and_then(Value::as_str) {
            return Ok(fault(name));
        }
        if let Some(other) = script.get("identity_override") {
            identity = other.clone();
        } else if script.get("echo_recomputed") == Some(&Value::Bool(true)) {
            // Recomputed from the context the resolver received, so a host that computed
            // the identity over the unredacted context fails the echo (§9).
            identity = json!(self.identity(&view, context.get()));
        }
        let mut resolution = json!({"outcome": script["outcome"], "context_identity": identity});
        if let Some(verdict) = script.get("verdict") {
            resolution["verdict"] = verdict.clone();
        }
        Ok(returned(&resolution))
    }

    /// The scripted approval redactor: masks the vector's paths.
    pub fn redact(&self, context: &str) -> Result<String, FfiError> {
        let mut view: Value = serde_json::from_str(context).map_err(bad)?;
        for path in &self.redact {
            *ctk_engine::lookup_mut(&mut view, path)
                .ok_or_else(|| bad("a redaction path did not resolve"))? = "[redacted]".into();
        }
        Ok(view.to_string())
    }

    /// The next request to emit; see [`Agent::next`].
    pub fn next(&mut self, result: Option<&str>) -> Result<Option<String>, FfiError> {
        self.agent.next(result).map_err(bad)
    }

    /// Checks the run. `load_error` is the refusal code if the declaration did not load.
    /// `paths_equivalent` says whether every way the SDK can load the document gave the
    /// same resolved form or the same refusal (§7.7.7).
    /// Returns a `VectorResult` as JSON text.
    pub fn check(
        &self,
        records: &str,
        host_messages: &str,
        load_error: Option<&str>,
        paths_equivalent: bool,
    ) -> Result<String, FfiError> {
        let run = match (load_error, self.agent.run()) {
            (Some(_), _) => Run {
                outcome: "error",
                ..Run::default()
            },
            (None, Some(run)) => run.clone(),
            (None, None) => return Err(bad("the run is not over")),
        };
        let records: Vec<Value> = serde_json::from_str(records).map_err(bad)?;
        let load = self.vector.get("host_declaration").map(|_| {
            json!({
                "outcome": if load_error.is_some() { "refused" } else { "accepted" },
                "class": load_error,
                "paths_equivalent": paths_equivalent,
            })
        });
        if let (None, Some(code)) = (&load, load_error) {
            return Err(bad(format!("the configuration was refused: {code}")));
        }
        let record: RunRecord = serde_json::from_value(json!({
            "outcome": run.outcome,
            "final_output": run.final_output,
            "tool_invocations": run.tool_invocations,
            "identities": records.iter().map(|r| json!({
                "input_identity": r["input_identity"],
                "enforced_identity": r["enforced_identity"],
            })).collect::<Vec<_>>(),
            "records": records,
            "host_messages": serde_json::from_str::<Value>(host_messages).map_err(bad)?,
            "load": load,
        }))
        .map_err(bad)?;
        let result = ctk_engine::assert_vector_with(
            &self.vector,
            &self.recorded,
            &record,
            &run.skill_loads,
            |request| self.validate_request(request),
        );
        serde_json::to_string(&result).map_err(bad)
    }

    /// One method by name, for a binding that has no objects: `{"<method>": {<arguments>}}`,
    /// with JSON text passed as strings. Returns the result as JSON.
    pub fn call(&mut self, call: &str) -> Result<String, FfiError> {
        #[derive(Deserialize)]
        #[serde(rename_all = "snake_case", deny_unknown_fields)]
        enum Call {
            SkipReason {
                capabilities: Vec<String>,
            },
            Document {},
            ScriptCount {},
            Intercept {
                script: usize,
                request: String,
            },
            Resolve {
                request: String,
            },
            Redact {
                context: String,
            },
            Next {
                result: Option<String>,
            },
            Check {
                records: String,
                host_messages: String,
                load_error: Option<String>,
                paths_equivalent: bool,
            },
        }
        let result = match serde_json::from_str(call).map_err(bad)? {
            Call::SkipReason { capabilities } => {
                let capabilities: Vec<&str> = capabilities.iter().map(String::as_str).collect();
                json!(self.skip_reason(&capabilities))
            }
            Call::Document {} => json!(self.document()),
            Call::ScriptCount {} => json!(self.script_count()),
            Call::Intercept { script, request } => json!(self.intercept(script, &request)?),
            Call::Resolve { request } => json!(self.resolve(&request)?),
            Call::Redact { context } => json!(self.redact(&context)?),
            Call::Next { result } => json!(self.next(result.as_deref())?),
            Call::Check {
                records,
                host_messages,
                load_error,
                paths_equivalent,
            } => json!(self.check(
                &records,
                &host_messages,
                load_error.as_deref(),
                paths_equivalent
            )?),
        };
        Ok(result.to_string())
    }

    fn validate_request(&self, request: &Value) -> Result<(), String> {
        macro_rules! validate {
            ($module:ident) => {{
                let point: $module::InterceptionPoint =
                    serde_json::from_value(request["interception_point"].clone())
                        .map_err(|_| "unknown interception point".to_owned())?;
                $module::validate_wire_json(point.metadata().schema_root, &request.to_string())
                    .map_err(|errors| format!("{errors:?}"))
            }};
        }
        if self.spec == draft::SPEC_VERSION {
            validate!(draft)
        } else {
            validate!(v08)
        }
    }

    fn identity(&self, view: &Value, context: &str) -> Option<String> {
        macro_rules! compute {
            ($module:ident) => {{
                let point = serde_json::from_value(view["interception_point"].clone()).ok()?;
                $module::compute_context_identity(point, context).ok()
            }};
        }
        if self.spec == draft::SPEC_VERSION {
            compute!(draft)
        } else {
            compute!(v08)
        }
    }
}
