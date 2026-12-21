// Copyright (c) Microsoft. All rights reserved.

//! Runs the shared scripted agent against this edition's emitter.

use super::sdk::{HookEmitter, InterceptionPoint, InterceptionRecord, SPEC_VERSION};
use super::{vector::Raw, Result};
use agent_hooks::hosted::ctk::Agent;
use serde::{Deserialize, Serialize};
use serde_json::{value::to_raw_value, Value};

pub(crate) fn raw<T: Serialize + ?Sized>(value: &T) -> Raw {
    to_raw_value(value).expect("serializable CTK wire data")
}

#[derive(Debug, PartialEq)]
pub(crate) struct Run {
    pub outcome: &'static str,
    pub final_output: Value,
    pub tool_invocations: Vec<Value>,
    pub skill_loads: Vec<Value>,
    pub emitted_records: Vec<(InterceptionPoint, InterceptionRecord)>,
}

impl Run {
    pub fn released_output(&self) -> &str {
        // This host releases nothing until the output hook permits a complete response.
        self.final_output.as_str().unwrap_or("")
    }

    pub fn persisted(&self) -> &str {
        // Conversation history exists only for the lifetime of the session.
        ""
    }
}

#[derive(Deserialize)]
struct Envelope {
    interception_point: InterceptionPoint,
}

pub(crate) async fn run(emitter: &HookEmitter, scenario: &Raw) -> Result<Run> {
    let mut agent = Agent::new(SPEC_VERSION, serde_json::from_str(scenario.get())?);
    let mut emitted_records = Vec::new();
    let mut result: Option<String> = None;
    while let Some(request) = agent.next(result.as_deref())? {
        let point = serde_json::from_str::<Envelope>(&request)?.interception_point;
        let emitted = emitter.emit_raw(&request).await;
        result = Some(format!(
            r#"{{"proceeds":{},"request":{},"reason":{}}}"#,
            emitted.proceeds,
            emitted.request.as_raw_str(),
            serde_json::to_string(&emitted.verdict.reason)?,
        ));
        emitted_records.push((point, emitted.record));
    }
    let run = agent.run().expect("the session is over").clone();
    Ok(Run {
        outcome: run.outcome,
        final_output: run.final_output,
        tool_invocations: run.tool_invocations,
        skill_loads: run.skill_loads,
        emitted_records,
    })
}
