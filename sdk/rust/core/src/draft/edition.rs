// Copyright (c) Microsoft. All rights reserved.

//! What the shared runtime needs to know about spec `draft` beyond its
//! generated contracts. Every other runtime file is common to all editions.

use super::declaration::OptionalPoints;
use super::{Capability, InterceptionPoint};

/// Point pairs a host may omit, each declared by one capability (§3.2).
pub(super) const OPTIONAL_POINTS: &[OptionalPoints] = &[
    OptionalPoints {
        name: "model",
        capability: Capability::ModelCalls,
        pre: InterceptionPoint::PreModelCall,
        post: InterceptionPoint::PostModelCall,
    },
    OptionalPoints {
        name: "tool",
        capability: Capability::ToolCalls,
        pre: InterceptionPoint::PreToolCall,
        post: InterceptionPoint::PostToolCall,
    },
    OptionalPoints {
        name: "skill",
        capability: Capability::SkillLoads,
        pre: InterceptionPoint::PreSkillLoad,
        post: InterceptionPoint::PostSkillLoad,
    },
];

/// Calls the macro `$callback` once per logical interceptor interface of the spec, with the
/// names of its composite methods and one row per interception point.
macro_rules! for_each_hook_group {
    ($callback:ident) => {
        $callback! {
            Interceptor, add_interceptor, from_interceptor;
            (on_agent_startup, add_agent_startup_hook, with_agent_startup_hook, agent_startup, AgentStartupHook, AgentStartupRequest, AgentStartupHookResponse),
            (on_input, add_input_hook, with_input_hook, input, InputHook, InputRequest, InputHookResponse),
            (on_pre_model_call, add_pre_model_call_hook, with_pre_model_call_hook, pre_model_call, PreModelCallHook, PreModelCallRequest, PreModelHookResponse),
            (on_post_model_call, add_post_model_call_hook, with_post_model_call_hook, post_model_call, PostModelCallHook, PostModelCallRequest, PostModelHookResponse),
            (on_pre_tool_call, add_pre_tool_call_hook, with_pre_tool_call_hook, pre_tool_call, PreToolCallHook, PreToolCallRequest, PreToolHookResponse),
            (on_post_tool_call, add_post_tool_call_hook, with_post_tool_call_hook, post_tool_call, PostToolCallHook, PostToolCallRequest, PostToolHookResponse),
            (on_output, add_output_hook, with_output_hook, output, OutputHook, OutputRequest, OutputHookResponse),
            (on_agent_shutdown, add_agent_shutdown_hook, with_agent_shutdown_hook, agent_shutdown, AgentShutdownHook, AgentShutdownRequest, AgentShutdownHookResponse),
        }
        $callback! {
            SkillInterceptor, add_skill_interceptor, from_skill_interceptor;
            (on_pre_skill_load, add_pre_skill_load_hook, with_pre_skill_load_hook, pre_skill_load, PreSkillLoadHook, PreSkillLoadRequest, PreSkillHookResponse),
            (on_post_skill_load, add_post_skill_load_hook, with_post_skill_load_hook, post_skill_load, PostSkillLoadHook, PostSkillLoadRequest, PostSkillHookResponse),
        }
    };
}
