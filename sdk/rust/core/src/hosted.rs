// Copyright (c) Microsoft. All rights reserved.

//! The hook runtime as the language bindings see it: JSON text in, JSON text out, and the
//! specification version chosen at run time by its wire string. For this repository's
//! bindings; not a stable API.
//!
//! See `v08/hosted.rs` for how an emission is driven.

pub mod ctk;

use crate::ffi_surface::FfiError;
use crate::{draft, v08};

/// The wire strings [`Emitter::load`] accepts, released versions first.
pub const SUPPORTED_SPECS: &[&str] = &[v08::SPEC_VERSION, draft::SPEC_VERSION];

/// Deepest nesting a request or an answer may have. A binding checks it before it walks or
/// serializes a value of its language.
pub const MAX_JSON_DEPTH: usize = v08::MAX_JSON_DEPTH;

/// The error code for a misuse of this interface by a binding, as opposed to a
/// `declaration_error:*` that the host's author caused.
const MARSHAL_ERROR: &str = "marshal_error";

fn misuse(detail: impl ToString) -> FfiError {
    (MARSHAL_ERROR.to_owned(), detail.to_string())
}

macro_rules! editions {
    ($($edition:ident => $module:ident),+ $(,)?) => {
        enum AnyEmitter { $($edition($module::HostedEmitter)),+ }
        enum AnyEmission { $($edition($module::HostedEmission)),+ }

        impl Emitter {
            /// Loads a host declaration (§7.7) under the version `spec` names. `host` is
            /// the JSON description of what the host registered. A refusal carries its
            /// `declaration_error:*` code and `{"findings":[...],"accepted":[...]}`.
            pub fn load(spec: &str, document: &str, host: &str) -> Result<Self, FfiError> {
                match spec {
                    $($module::SPEC_VERSION => $module::HostedEmitter::load(document, host)
                        .map(|emitter| Self(AnyEmitter::$edition(emitter)))
                        .map_err(|error| match error {
                            $module::HostedLoadError::Host(detail) => misuse(detail),
                            $module::HostedLoadError::Declaration(error) => (
                                error.code.as_str().to_owned(),
                                serde_json::json!({
                                    "findings": error.findings.iter().map(|f| {
                                        serde_json::json!({"pointer": f.pointer, "detail": f.detail})
                                    }).collect::<Vec<_>>(),
                                    "accepted": error.accepted,
                                })
                                .to_string(),
                            ),
                        }),)+
                    _ => Err(misuse(format!(
                        "unsupported spec; this runtime supports {}",
                        SUPPORTED_SPECS.join(", ")
                    ))),
                }
            }

            /// The resolved declaration in RFC 8785 form (§7.7.7).
            pub fn declaration_json(&self) -> &str {
                match &self.0 { $(AnyEmitter::$edition(e) => e.declaration_json()),+ }
            }

            /// Starts one emission for the request's JSON text.
            pub fn emit(&self, request: String) -> Emission {
                Emission(match &self.0 {
                    $(AnyEmitter::$edition(e) => AnyEmission::$edition(e.emit(request))),+
                })
            }

            /// Retained records, oldest first, as a JSON array.
            pub fn buffered_records_json(&self) -> String {
                match &self.0 { $(AnyEmitter::$edition(e) => e.buffered_records_json()),+ }
            }

            /// Records evicted because of `records.max_buffered`.
            pub fn dropped_records(&self) -> u64 {
                match &self.0 { $(AnyEmitter::$edition(e) => e.dropped_records()),+ }
            }
        }

        impl Emission {
            /// Reports how the call `id` ended: `returned` (with its JSON text), `failed`,
            /// `timed_out`, `cancelled` or `invalid`.
            pub fn answer(&self, id: u64, outcome: &str, value: String) -> Result<(), FfiError> {
                match &self.0 {
                    $(AnyEmission::$edition(e) => {
                        let outcome = $module::CallOutcome::from_wire(outcome)
                            .ok_or_else(|| misuse("unknown call outcome"))?;
                        e.answer(id, outcome, value).map_err(|e| misuse(e.message()))
                    }),+
                }
            }

            /// Runs until the emission needs the host or is done. Returns the step's JSON.
            pub fn step(&mut self) -> Result<String, FfiError> {
                match &mut self.0 {
                    $(AnyEmission::$edition(e) => e.step().map_err(|e| misuse(e.message()))),+
                }
            }
        }
    };
}

/// A sealed emitter whose interceptors and other user code run in the host language.
pub struct Emitter(AnyEmitter);

/// One emission in progress.
pub struct Emission(AnyEmission);

editions! { V08 => v08, Draft => draft }
