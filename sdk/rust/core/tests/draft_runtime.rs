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

fn draft_schema() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../spec/draft/schema")
}

fn read_json(path: &std::path::Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path:?}: {e}"))
}

/// The codes this API reports are the draft's inventories, in order (§7.7.6, §11).
#[test]
fn draft_codes_match_the_published_inventories() {
    fn wire<T>(all: &[T], text: impl Fn(&T) -> &str) -> Value {
        all.iter().map(|code| Value::from(text(code))).collect()
    }
    for (root, codes) in [
        (
            "HostErrorReason",
            wire(HostErrorReason::ALL, |c| c.as_str()),
        ),
        (
            "HostWarningReason",
            wire(HostWarningReason::ALL, |c| c.as_str()),
        ),
        (
            "DeclarationErrorCode",
            wire(DeclarationErrorCode::ALL, |c| c.as_str()),
        ),
    ] {
        let schema = read_json(&draft_schema().join(format!("generated/{root}.json")));
        // A set of one value is published as a const.
        let published = match &schema["enum"] {
            Value::Null => json!([schema["const"]]),
            values => values.clone(),
        };
        assert_eq!(codes, published, "{root}");
    }
}

/// Every declaration example loads on a host that offers what the example names, except
/// one that needs unbuffered output.
#[cfg(feature = "hosted")]
#[test]
fn draft_declaration_examples_load() {
    let mut loaded = 0;
    for entry in std::fs::read_dir(draft_schema().join("examples/HostDeclaration")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let document = read_json(&path);
        let named = |pointer| -> Vec<Value> {
            let name = document.pointer(pointer).filter(|v| v.is_string());
            name.cloned()
                .into_iter()
                .filter(|v| v != "jcs-sha256")
                .collect()
        };
        let mut kinds: Vec<&str> = document["bindings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|binding| binding["kind"].as_str().unwrap())
            .collect();
        kinds.sort_unstable();
        kinds.dedup();
        let host = json!({
            "capabilities": document
                .pointer("/surface/capabilities")
                .cloned()
                .unwrap_or(json!(["host_declaration", "model_calls", "tool_calls"])),
            "kinds": kinds,
            "identity_providers": named("/configuration/identity_provider"),
            "approval_resolvers": named("/configuration/approval/resolver"),
            "approval_redactors": named("/configuration/approval/redactor"),
            "control_failure_notifier": true,
            "conformance": false,
        });
        let result = agent_hooks::hosted::Emitter::load(
            SPEC_VERSION,
            &document.to_string(),
            &host.to_string(),
        )
        .map(|_| ())
        .map_err(|(code, _)| code);
        // This runtime buffers output, so it must refuse a host that says it does not.
        let expected = match document.pointer("/surface/buffered_output") {
            Some(Value::Bool(false)) => Err("declaration_error:surface_unsupported".to_owned()),
            _ => Ok(()),
        };
        assert_eq!(result, expected, "{path:?}");
        loaded += 1;
    }
    assert!(loaded > 0);
}
