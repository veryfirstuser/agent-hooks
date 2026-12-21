// Copyright (c) Microsoft. All rights reserved.

//! The stepping interface the language bindings use. Rules are covered by the runtime's
//! own tests and by the vectors; these tests cover the exchange of calls and answers.
#![cfg(feature = "hosted")]

use agent_hooks::hosted::{Emission, Emitter, SUPPORTED_SPECS};
use serde_json::{json, Value};

const ALLOW: &str = r#"{"verdict":{"decision":"allow"}}"#;
const ESCALATE: &str = r#"{"verdict":{"decision":"deny","reason":"test:ask","approval":{}}}"#;

fn host() -> Value {
    json!({
        "capabilities": ["host_declaration", "model_calls", "tool_calls"],
        "kinds": ["test.kind"],
        "identity_providers": ["custom"],
        "approval_resolvers": ["human"],
        "approval_redactors": ["mask"],
        "control_failure_notifier": true,
    })
}

fn load(spec: &str, configuration: Value, bindings: Value) -> Emitter {
    let document = json!({"spec": spec, "configuration": configuration, "bindings": bindings});
    Emitter::load(spec, &document.to_string(), &host().to_string()).unwrap()
}

fn input(spec: &str) -> String {
    json!({
        "spec": spec,
        "interception_point": "input",
        "timestamp": "2026-01-01T00:00:00Z",
        "input": {"role": "user", "content": "hi"},
    })
    .to_string()
}

fn step(emission: &mut Emission) -> Value {
    serde_json::from_str(&emission.step().unwrap()).unwrap()
}

/// Steps once and returns the only call, checking its kind.
fn one_call(emission: &mut Emission, kind: &str) -> Value {
    let step = step(emission);
    let calls = step["calls"].as_array().unwrap_or_else(|| panic!("{step}"));
    assert_eq!(calls.len(), 1, "{step}");
    assert_eq!(calls[0]["kind"], kind);
    calls[0].clone()
}

fn answer(emission: &Emission, call: &Value, outcome: &str, value: &str) {
    emission
        .answer(call["id"].as_u64().unwrap(), outcome, value.to_owned())
        .unwrap();
}

fn one_binding(on_error: &str) -> Value {
    json!([{"id": "b", "kind": "test.kind", "on_error": on_error, "timeout_ms": 250}])
}

#[test]
fn every_supported_version_dispatches_and_records() {
    for spec in SUPPORTED_SPECS {
        let emitter = load(spec, json!({}), one_binding("deny"));
        let mut emission = emitter.emit(input(spec));
        let call = one_call(&mut emission, "interceptor");
        assert_eq!(call["binding"], "b");
        assert_eq!(call["timeout_ms"], 250);
        assert_eq!(call["request"]["spec"], *spec);
        answer(&emission, &call, "returned", ALLOW);
        let done = step(&mut emission);
        assert_eq!(
            (&done["done"], &done["proceeds"]),
            (&json!(true), &json!(true))
        );
        assert_eq!(done["record"]["verdicts"][0]["name"], "b");
        assert!(emission.step().is_err(), "a finished emission cannot step");
        let kept: Value = serde_json::from_str(&emitter.buffered_records_json()).unwrap();
        assert_eq!(kept, json!([done["record"]]));
    }
}

#[test]
fn each_failed_outcome_denies_with_its_own_reason() {
    let spec = SUPPORTED_SPECS[0];
    for (outcome, value, reason) in [
        ("failed", "", "host_error:interceptor_failed"),
        ("cancelled", "", "host_error:interceptor_failed"),
        ("timed_out", "", "host_error:interceptor_timeout"),
        ("invalid", "", "host_error:verdict_invalid"),
        ("returned", "not json", "host_error:verdict_invalid"),
    ] {
        let emitter = load(spec, json!({}), one_binding("deny"));
        let mut emission = emitter.emit(input(spec));
        let call = one_call(&mut emission, "interceptor");
        answer(&emission, &call, outcome, value);
        let done = step(&mut emission);
        assert_eq!(done["proceeds"], false, "{outcome}");
        assert_eq!(done["record"]["verdict"]["reason"], reason, "{outcome}");
    }
}

#[test]
fn a_continued_failure_needs_a_working_notifier() {
    let spec = SUPPORTED_SPECS[0];
    for (failure, notified, proceeds) in [
        ("failed", Some("returned"), true),
        ("failed", Some("failed"), false),
        // §6.3.1: a cancelled call never continues, so nobody is notified.
        ("cancelled", None, false),
    ] {
        let emitter = load(spec, json!({}), one_binding("continue"));
        let mut emission = emitter.emit(input(spec));
        let call = one_call(&mut emission, "interceptor");
        answer(&emission, &call, failure, "");
        if let Some(outcome) = notified {
            let notice = one_call(&mut emission, "notify");
            assert_eq!(notice["binding"], "b");
            assert_eq!(notice["reason"], "host_error:interceptor_failed");
            answer(&emission, &notice, outcome, "null");
        }
        assert_eq!(
            step(&mut emission)["proceeds"],
            proceeds,
            "{failure} {notified:?}"
        );
    }
}

#[test]
fn approval_uses_the_redacted_view_and_the_custom_identity() {
    let spec = SUPPORTED_SPECS[0];
    let configuration = json!({
        "identity_provider": "custom",
        "approval": {"resolver": "human", "redactor": "mask"},
    });
    let bindings = one_binding("deny");
    // (how the resolver ends, does it proceed, recorded reason)
    let approved =
        json!({"outcome": "approve", "context_identity": "id-2", "verdict": {"decision": "allow"}});
    for (outcome, value, proceeds, reason) in [
        ("returned", approved.to_string(), true, Value::Null),
        (
            "timed_out",
            String::new(),
            false,
            json!("host_error:approval_resolver_failed"),
        ),
        (
            "failed",
            String::new(),
            false,
            json!("host_error:approval_resolver_failed"),
        ),
    ] {
        let emitter = load(spec, configuration.clone(), bindings.clone());
        let mut emission = emitter.emit(input(spec));
        let call = one_call(&mut emission, "identity");
        answer(&emission, &call, "returned", r#""id-1""#);
        let call = one_call(&mut emission, "interceptor");
        answer(&emission, &call, "returned", ESCALATE);
        let call = one_call(&mut emission, "redact");
        let mut masked = call["context"].clone();
        masked["input"]["content"] = "masked".into();
        answer(&emission, &call, "returned", &masked.to_string());
        let call = one_call(&mut emission, "identity");
        assert_eq!(call["request"], masked);
        answer(&emission, &call, "returned", r#""id-2""#);
        let call = one_call(&mut emission, "approval");
        assert_eq!(call["request"]["context"], masked);
        answer(&emission, &call, outcome, &value);
        let done = step(&mut emission);
        assert_eq!(done["proceeds"], proceeds, "{outcome}: {done}");
        assert_eq!(done["record"]["verdict"]["reason"], reason, "{outcome}");
        assert_eq!(done["record"]["input_identity"], "id-1");
    }
}

#[test]
fn a_failing_or_non_string_identity_denies() {
    let spec = SUPPORTED_SPECS[0];
    for (outcome, value) in [("failed", ""), ("returned", "7")] {
        let emitter = load(
            spec,
            json!({"identity_provider": "custom"}),
            one_binding("deny"),
        );
        let mut emission = emitter.emit(input(spec));
        let call = one_call(&mut emission, "identity");
        answer(&emission, &call, outcome, value);
        let done = step(&mut emission);
        assert_eq!(
            done["record"]["verdict"]["reason"],
            "host_error:context_invalid"
        );
    }
}

/// More bindings than `join_all` polls directly, so the wakers matter too.
#[test]
fn parallel_calls_arrive_together_and_may_be_answered_in_any_order() {
    const BINDINGS: usize = 40;
    let spec = SUPPORTED_SPECS[0];
    let bindings: Vec<_> = (0..BINDINGS)
        .map(|i| json!({"id": format!("b{i}"), "kind": "test.kind"}))
        .collect();
    let profile = json!({"composition": {"profile": "parallel/strictest"}});
    let emitter = load(spec, profile, bindings.into());
    let mut first = emitter.emit(input(spec));
    let mut second = emitter.emit(input(spec));
    let calls = step(&mut first)["calls"].as_array().unwrap().clone();
    assert_eq!(calls.len(), BINDINGS);
    // A concurrent emission has its own calls.
    assert_eq!(
        step(&mut second)["calls"].as_array().unwrap().len(),
        BINDINGS
    );
    for call in calls.iter().rev() {
        let not_yet = step(&mut first);
        assert_eq!(not_yet["calls"], json!([]), "calls are announced once");
        answer(&first, call, "returned", ALLOW);
    }
    assert_eq!(step(&mut first)["proceeds"], true);
    assert_eq!(step(&mut second)["done"], false);
}

#[test]
fn misuse_and_bad_requests_are_reported_not_panicked() {
    let spec = SUPPORTED_SPECS[0];
    let emitter = load(spec, json!({}), one_binding("deny"));
    let mut emission = emitter.emit("not json".into());
    let done = step(&mut emission);
    assert_eq!(
        done["record"]["verdict"]["reason"],
        "host_error:context_invalid"
    );

    let mut emission = emitter.emit(input(spec));
    let call = one_call(&mut emission, "interceptor");
    assert!(emission.answer(99, "returned", ALLOW.into()).is_err());
    assert!(emission.answer(0, "exploded", ALLOW.into()).is_err());
    answer(&emission, &call, "returned", ALLOW);
    assert!(emission.answer(0, "failed", String::new()).is_err());

    let document = json!({"spec": spec, "bindings": []}).to_string();
    let refused = |spec: &str, host: Value| {
        Emitter::load(spec, &document, &host.to_string())
            .err()
            .unwrap()
            .0
    };
    assert_eq!(refused("agent-hooks/0.1", host()), "marshal_error");
    assert_eq!(
        refused(SUPPORTED_SPECS[1], host()),
        "declaration_error:spec_unsupported"
    );
    let mut unknown = host();
    unknown["capabilities"] = json!(["telepathy"]);
    assert_eq!(refused(spec, unknown), "marshal_error");
}
