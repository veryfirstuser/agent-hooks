// Copyright (c) Microsoft. All rights reserved.

//! The draft edition's own API: the skill points (§3.2) that the 0.8 edition lacks. The
//! shared runtime is covered by the `v08_*` tests and by the draft vectors.
#![cfg(feature = "draft")]

use agent_hooks::draft::*;
use serde_json::{json, Value};
use std::convert::Infallible;
use InterceptionPoint::{PostSkillLoad, PreSkillLoad};

struct Skills;

#[async_trait::async_trait]
impl PreSkillLoadHook for Skills {
    type Error = Infallible;
    async fn pre_skill_load(
        &self,
        _: PreSkillLoadRequest,
    ) -> Result<PreSkillHookResponse, Infallible> {
        Ok(PreSkillHookResponse::allow())
    }
}

#[async_trait::async_trait]
impl PostSkillLoadHook for Skills {
    type Error = Infallible;
    async fn post_skill_load(
        &self,
        _: PostSkillLoadRequest,
    ) -> Result<PostSkillHookResponse, Infallible> {
        Ok(PostSkillHookResponse::deny("test:denied"))
    }
}

fn skill_request(point: InterceptionPoint) -> String {
    let mut request = json!({
        "spec": SPEC_VERSION,
        "interception_point": point.as_str(),
        "timestamp": "2026-01-01T00:00:00Z",
        "skill_load": {"id": "sl-1", "name": "pdf-forms", "args": {}},
    });
    if point == PostSkillLoad {
        request["skill_result"] = json!({"value": "content", "is_error": false});
    }
    request.to_string()
}

fn load(document: Value, surface: HostSurface) -> Result<HookEmitter, DeclarationError> {
    let registry = HostRegistry::new(surface)
        .add_hook_kind("test.skills", |_| {
            Ok::<_, Infallible>(TypedHook::from_skill_interceptor(Skills))
        })
        .unwrap();
    HookEmitter::from_declaration_str(&document.to_string(), &registry)
}

#[tokio::test]
async fn draft_skill_interceptor_covers_both_skill_points() {
    let emitter = HookEmitter::builder()
        .add_skill_interceptor(BindingOptions::default(), Skills)
        .build()
        .unwrap();
    assert!(
        emitter
            .emit_raw(&skill_request(PreSkillLoad))
            .await
            .proceeds
    );
    let post = emitter.emit_raw(&skill_request(PostSkillLoad)).await;
    assert!(!post.proceeds);
    assert_eq!(post.record.interceptors_registered, 1);
}

#[tokio::test]
async fn draft_runtime_refuses_a_released_wire_version() {
    let emitter = HookEmitter::builder()
        .add_skill_interceptor(BindingOptions::default(), Skills)
        .build()
        .unwrap();
    let request = skill_request(PreSkillLoad).replace(SPEC_VERSION, "agent-hooks/0.8");
    let result = emitter.emit_raw(&request).await;
    assert!(!result.proceeds);
    assert_eq!(
        result.verdict.reason.as_deref(),
        Some("host_error:context_invalid")
    );
}

#[test]
fn draft_surface_lists_the_skill_points_only_with_the_capability() {
    let without = HostSurface::buffered().interception_points();
    assert!(!without.contains(&PreSkillLoad) && !without.contains(&PostSkillLoad));
    assert_eq!(
        HostSurface::buffered()
            .with_capability(Capability::SkillLoads)
            .interception_points(),
        InterceptionPoint::ALL
    );
}

#[test]
fn draft_declaration_binds_a_skill_interceptor_only_where_it_applies() {
    let surface = || HostSurface::buffered().with_capability(Capability::SkillLoads);
    let binding = |at: Value| json!({"spec": SPEC_VERSION, "bindings": [{"id": "s", "kind": "test.skills", "at": at}]});
    load(
        binding(json!(["pre_skill_load", "post_skill_load"])),
        surface(),
    )
    .unwrap();
    let error = load(
        binding(json!(["pre_skill_load", "pre_tool_call"])),
        surface(),
    )
    .unwrap_err();
    assert_eq!(error.code, DeclarationErrorCode::BindingRejected);
}
