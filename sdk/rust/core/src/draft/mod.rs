// Copyright (c) Microsoft. All rights reserved.

//! Experimental runtime for the working draft, wire string `agent-hooks/draft`.
//!
//! Enable the `draft` Cargo feature to use this module. The draft changes without
//! notice and conformance to it is never claimed, so build on [`crate::v08`] unless you
//! are trying out the next specification version.
//!
//! The API is the one described in the `v08` module, with the types and rules of
//! `spec/draft`: it adds the `pre_skill_load` and `post_skill_load` points. A host that
//! loads skills lists `Capability::SkillLoads` on its [`HostSurface`] (§3.2).
//!
//! The runtime source files are shared with `v08` and compiled against this edition's
//! contracts. Only `edition.rs` and `generated/` are specific to the draft.

#[macro_use]
mod edition;

#[path = "../v08/approval.rs"]
mod approval;
#[path = "../v08/builder.rs"]
mod builder;
#[path = "../v08/canonical.rs"]
mod canonical;
#[path = "../v08/composition.rs"]
mod composition;
#[path = "../v08/declaration.rs"]
mod declaration;
#[path = "../v08/emitter.rs"]
mod emitter;
mod generated;
#[path = "../v08/hosted.rs"]
mod hosted;
#[path = "../v08/record.rs"]
mod record;
#[path = "../v08/verdict.rs"]
mod verdict;
#[path = "../v08/wire.rs"]
mod wire;

pub use approval::RawApprovalResolver;
pub use builder::{
    BindingOptions, ControlFailureNotice, HookEmitterBuilder, HookRequest, RawHookCall,
    RawHookOutcome,
};
pub use canonical::{
    compute_context_identity, IdentityProvider, JcsSha256IdentityProvider, JsonCanonicalizer,
};
pub use declaration::{
    BindingDefinition, DeclarationError, DeclarationFinding, HostRegistry, HostSurface,
    RawInterceptor, RegistryError, ResolvedDeclaration, TypedHook, MAX_DECLARATION_BYTES,
    MAX_DECLARATION_DEPTH,
};
pub use emitter::{EmitResult, HookEmitter, RawEmitResult, INVALID_ENVELOPE_POINT};
pub use generated::Mode as EnforcementMode;
pub use generated::*;
#[doc(hidden)] // For this repository's language bindings; not a stable API.
pub use hosted::{CallOutcome, HostedEmission, HostedEmitter, HostedLoadError};
pub use verdict::HookVerdict;
pub use wire::{
    check_raw_safe_integers, is_valid_rfc3339_datetime, parse_strict_safe_int, Json,
    PayloadTimestamp, WireError, MAX_JSON_DEPTH, MAX_SAFE_INTEGER,
};
