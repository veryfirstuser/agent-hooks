// Copyright (c) Microsoft. All rights reserved.

//! The vectors through the stepping interface, as a language binding runs them.
#![cfg(feature = "hosted")]

use agent_hooks::hosted::{ctk::VectorRun, Emitter};
use agent_hooks::{draft, v08};
use serde_json::{json, Value};
use std::{collections::HashMap, fs, path::Path};

const CAPABILITIES: &[&str] = &[
    "host_declaration",
    "model_calls",
    "tool_calls",
    "int64_json",
    "bigint_json",
];
const INCREMENTAL_OUTPUT: &[&str] = &["AH-CTK-110", "AH-CTK-111", "AH-CTK-112", "AH-CTK-113"];

/// The kind factory (§7.7.6 step 11), which is the binding's to run: binding id to script.
fn instantiate(run: &VectorRun, declaration: &str) -> Result<HashMap<String, usize>, String> {
    let declaration: Value = serde_json::from_str(declaration).unwrap();
    declaration["bindings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|binding| {
            let script = binding["config"]["script"]
                .as_u64()
                .map(|n| n as usize)
                .filter(|n| *n < run.script_count())
                .ok_or("declaration_error:binding_rejected")?;
            Ok((binding["id"].as_str().unwrap().to_owned(), script))
        })
        .collect()
}

/// What a binding does with one call. Returns the outcome and its value.
fn call(
    run: &mut VectorRun,
    scripts: &HashMap<String, usize>,
    call: &Value,
    messages: &mut Vec<Value>,
) -> (String, String) {
    let scripted = match call["kind"].as_str().unwrap() {
        "interceptor" => {
            let script = scripts[call["binding"].as_str().unwrap()];
            run.intercept(script, &call["request"].to_string()).unwrap()
        }
        "approval" => run.resolve(&call["request"].to_string()).unwrap(),
        "redact" => {
            return (
                "returned".into(),
                run.redact(&call["context"].to_string()).unwrap(),
            )
        }
        // The only custom provider is ctk-fault.
        "identity" => return ("failed".into(), String::new()),
        "notify" => {
            messages.push(call["message"].clone());
            return ("returned".into(), "null".into());
        }
        other => panic!("unknown call {other}"),
    };
    let scripted: Value = serde_json::from_str(&scripted).unwrap();
    let outcome = match scripted["fault"].as_str() {
        None => return ("returned".into(), scripted["return"].to_string()),
        Some("raise") => "failed",
        Some("hang") => "timed_out",
        Some("cancel") => "cancelled",
        // The request is a copy, so mutating it changes nothing here.
        Some("mutate") => {
            let allow = json!({"verdict": {"decision": "allow", "reason": "ctk:mutated"}});
            return ("returned".into(), allow.to_string());
        }
        Some(other) => panic!("unknown fault {other}"),
    };
    (outcome.into(), String::new())
}

fn run(spec: &str, vector: &str, capabilities: &[&str]) -> Result<Option<String>, String> {
    let mut run = VectorRun::new(spec, vector).map_err(|e| e.1)?;
    if let Some(reason) = run.skip_reason(capabilities) {
        return Ok(Some(reason));
    }
    let host = json!({
        "capabilities": capabilities,
        "kinds": ["ctk.scripted", "ctk.managed"],
        "identity_providers": ["ctk-fault"],
        "approval_resolvers": ["ctk-scripted"],
        "approval_redactors": ["ctk-redact"],
        "control_failure_notifier": true,
        "conformance": true,
    });
    let document = run.document().to_owned();
    let mut messages = Vec::new();
    let mut records = Vec::new();
    let loaded = Emitter::load(spec, &document, &host.to_string())
        .map_err(|(code, _)| code)
        .and_then(|emitter| {
            let scripts = instantiate(&run, emitter.declaration_json())?;
            Ok((emitter, scripts))
        });
    let refused = match loaded {
        Err(code) => Some(code),
        Ok((emitter, scripts)) => {
            let mut result = None;
            while let Some(request) = run.next(result.as_deref()).map_err(|e| e.1)? {
                let mut emission = emitter.emit(request);
                let done = loop {
                    let step: Value = serde_json::from_str(&emission.step().unwrap()).unwrap();
                    if step["done"] == true {
                        break step;
                    }
                    for c in step["calls"].as_array().unwrap() {
                        let (outcome, value) = call(&mut run, &scripts, c, &mut messages);
                        emission
                            .answer(c["id"].as_u64().unwrap(), &outcome, value)
                            .unwrap();
                    }
                };
                records.push(done["record"].clone());
                let next = json!({
                    "proceeds": done["proceeds"],
                    "request": done["request"],
                    "reason": done["verdict"]["reason"],
                });
                result = Some(next.to_string());
            }
            None
        }
    };
    let checked = run
        .check(
            &Value::from(records).to_string(),
            &Value::from(messages).to_string(),
            refused.as_deref(),
            true, // This driver has one way to load a document: its text.
        )
        .map_err(|e| e.1)?;
    let checked: Value = serde_json::from_str(&checked).unwrap();
    match checked["status"].as_str() {
        Some("pass") => Ok(None),
        _ => Err(checked["failures"].to_string()),
    }
}

fn run_all(spec: &str, bundle: &str, capabilities: &[&str]) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../conformance")
        .join(bundle)
        .join("vectors");
    let mut files: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    assert!(!files.is_empty());
    let mut skipped = Vec::new();
    let mut failures = Vec::new();
    for file in files {
        let id = file.file_name().unwrap().to_str().unwrap()[..10].to_owned();
        match run(spec, &fs::read_to_string(&file).unwrap(), capabilities) {
            Ok(None) => {}
            Ok(Some(_)) => skipped.push(id),
            Err(failure) => failures.push(format!("{id}: {failure}")),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert_eq!(skipped, INCREMENTAL_OUTPUT);
}

#[test]
fn numbered_vectors_pass_through_the_hosted_runtime() {
    run_all(v08::SPEC_VERSION, "0.8", CAPABILITIES);
}

#[test]
fn draft_vectors_pass_through_the_hosted_runtime() {
    let capabilities: Vec<_> = CAPABILITIES
        .iter()
        .copied()
        .chain(["skill_loads"])
        .collect();
    run_all(draft::SPEC_VERSION, "draft", &capabilities);
}
