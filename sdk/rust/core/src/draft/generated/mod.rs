// Copyright (c) Microsoft. All rights reserved.

// @generated from spec/draft by @agent-hooks/emitter-rust. Do not edit.

mod enums;
mod hooks;
mod models;
mod points;
mod responses;
mod validate;

pub use enums::*;
pub use hooks::*;
pub use models::*;
pub use points::*;
pub use validate::*;

/// The wire specification version string for these generated contracts.
pub const SPEC_VERSION: &str = "agent-hooks/draft";

/// TypeSpec public JSON Schema roots covered by this module.
pub const SCHEMA_ROOTS: &[&str] = &[
    "AgentContext",
    "AgentShutdownHookResponse",
    "AgentShutdownRequest",
    "AgentStartupHookResponse",
    "AgentStartupRequest",
    "ApprovalRequest",
    "ApprovalResolution",
    "DeclarationErrorCode",
    "HostDeclaration",
    "HostErrorReason",
    "HostWarningReason",
    "InputHookResponse",
    "InputRequest",
    "InterceptionPoint",
    "InterceptionRecord",
    "OutputHookResponse",
    "OutputRequest",
    "PostModelCallRequest",
    "PostModelHookResponse",
    "PostSkillHookResponse",
    "PostSkillLoadRequest",
    "PostToolCallRequest",
    "PostToolHookResponse",
    "PreModelCallRequest",
    "PreModelHookResponse",
    "PreSkillHookResponse",
    "PreSkillLoadRequest",
    "PreToolCallRequest",
    "PreToolHookResponse",
];
