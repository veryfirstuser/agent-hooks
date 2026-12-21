// Copyright (c) Microsoft. All rights reserved.

use super::sdk::{HookEmitter, InterceptionPoint, InterceptionRecord, RawEmitResult, SPEC_VERSION};
use super::{
    edition::SKILL_POINTS,
    vector::{Behavior, Raw, Scenario},
    Result,
};
use serde::Serialize;
use serde_json::{json, value::to_raw_value, Value};
use std::collections::BTreeMap;

pub(crate) fn raw<T: Serialize + ?Sized>(value: &T) -> Raw {
    to_raw_value(value).expect("serializable CTK wire data")
}

fn object<const N: usize>(fields: [(&str, Raw); N]) -> Raw {
    raw(&BTreeMap::from(fields))
}

fn member(text: &str, key: &str) -> Result<Raw> {
    serde_json::from_str::<BTreeMap<String, Raw>>(text)?
        .remove(key)
        .ok_or_else(|| format!("effective request has no {key}").into())
}

struct Emissions<'a> {
    emitter: &'a HookEmitter,
    records: Vec<(InterceptionPoint, InterceptionRecord)>,
}

impl Emissions<'_> {
    async fn emit<const N: usize>(
        &mut self,
        point: InterceptionPoint,
        fields: [(&str, Raw); N],
    ) -> RawEmitResult {
        // A fixed CTK clock makes independently constructed emitters' records comparable.
        let mut request = BTreeMap::from(fields);
        request.insert("spec", raw(SPEC_VERSION));
        request.insert("interception_point", raw(&point));
        request.insert("timestamp", raw("2026-01-01T00:00:00Z"));
        let result = self.emitter.emit_raw(raw(&request).get()).await;
        self.records.push((point, result.record.clone()));
        result
    }
}

#[derive(Debug, PartialEq)]
pub(crate) struct Run {
    pub outcome: &'static str,
    pub final_output: Value,
    pub tool_invocations: Vec<Value>,
    /// Loads the mock skill loader performed, in order.
    pub skill_loads: Vec<Value>,
    /// The messages of every pre_model_call, as the interceptors saw them.
    pub model_inputs: Vec<String>,
    pub emitted_records: Vec<(InterceptionPoint, InterceptionRecord)>,
}

impl Run {
    pub fn released_output(&self) -> &str {
        // This host releases nothing until the output hook permits a complete response.
        self.final_output.as_str().unwrap_or("")
    }

    pub fn persisted(&self) -> &str {
        // Conversation history exists only for the lifetime of turn().
        ""
    }
}

pub(crate) async fn run(emitter: &HookEmitter, scenario: &Scenario) -> Result<Run> {
    let mut emissions = Emissions {
        emitter,
        records: Vec::new(),
    };
    let mut log = Log::default();
    let end = turn(&mut emissions, scenario, &mut log).await?;
    let (outcome, reason, final_output) = match end {
        End::Completed(output) => ("completed", "completed", output),
        End::Blocked => ("blocked", "error", Value::Null),
    };
    // Shutdown reports an already completed or blocked turn; it does not guard it.
    emissions
        .emit(
            InterceptionPoint::AgentShutdown,
            [("summary", raw(&json!({"reason":reason})))],
        )
        .await;
    Ok(Run {
        outcome,
        final_output,
        tool_invocations: log.tools,
        skill_loads: log.skills,
        model_inputs: log.model_inputs,
        emitted_records: emissions.records,
    })
}

/// What the mock tools, skill loader and model were given.
#[derive(Default)]
struct Log {
    tools: Vec<Value>,
    skills: Vec<Value>,
    model_inputs: Vec<String>,
}

enum End {
    Blocked,
    Completed(Value),
}

async fn turn(emitter: &mut Emissions<'_>, scenario: &Scenario, log: &mut Log) -> Result<End> {
    use InterceptionPoint::*;
    let mut registered: Vec<_> = scenario.tools.iter().map(|t| &t.name).collect();
    registered.sort();
    if registered.windows(2).any(|w| w[0] == w[1]) {
        return Err("duplicate tool registration".into());
    }
    if !emitter
        .emit(
            AgentStartup,
            [("agent_init", raw(&json!({"tools_registered":registered})))],
        )
        .await
        .proceeds
    {
        return Ok(End::Blocked);
    }
    let input = emitter
        .emit(Input, [("input", scenario.input.clone())])
        .await;
    if !input.proceeds {
        return Ok(End::Blocked);
    }
    let input = member(input.request.as_raw_str(), "input")?;
    let mut messages = vec![object([
        ("role", member(input.get(), "role")?),
        ("content", member(input.get(), "content")?),
    ])];
    for load in &scenario.skill_loads {
        let loaded = load_skill(
            emitter,
            scenario,
            log,
            object([
                ("id", raw(&load.id)),
                ("name", raw(&load.name)),
                ("args", load.args.clone()),
            ]),
        )
        .await?;
        messages.push(object([("role", raw("user")), ("content", loaded.value)]));
    }
    let model = raw(&json!({"id":"mock"}));
    for step in &scenario.model_script {
        if step.respond.stream.is_some() || step.respond.stream_truncated {
            return Err("stream scenario requires incremental_output".into());
        }
        log.model_inputs.push(raw(&messages).get().to_owned());
        let pre = emitter
            .emit(
                PreModelCall,
                [("model", model.clone()), ("messages", raw(&messages))],
            )
            .await;
        if !pre.proceeds {
            return Ok(End::Blocked);
        }
        messages = serde_json::from_str(member(pre.request.as_raw_str(), "messages")?.get())?;
        // Serialize the scripted response directly, never via json!/Value. In
        // particular the integer in AH-CTK-091 must reach emit_raw as an integer.
        let post = emitter
            .emit(
                PostModelCall,
                [("model", model.clone()), ("response", raw(&step.respond))],
            )
            .await;
        if !post.proceeds {
            return Ok(End::Blocked);
        }
        let response = member(post.request.as_raw_str(), "response")?;
        let calls: Vec<Raw> = serde_json::from_str(member(response.get(), "tool_calls")?.get())?;
        let content = member(response.get(), "content")?;
        if calls.is_empty() {
            if content.get() == "null" {
                break;
            }
            let output = emitter
                .emit(Output, [("output", object([("content", content)]))])
                .await;
            if !output.proceeds {
                return Ok(End::Blocked);
            }
            let output = member(output.request.as_raw_str(), "output")?;
            return Ok(End::Completed(serde_json::from_str(
                member(output.get(), "content")?.get(),
            )?));
        }
        for call in calls {
            let value = call_tool(emitter, scenario, log, call).await?;
            messages.push(object([("role", raw("tool")), ("content", value)]));
        }
        messages.push(object([
            ("role", raw("assistant")),
            (
                "content",
                if content.get() == "null" {
                    raw("")
                } else {
                    content
                },
            ),
        ]));
    }
    Ok(End::Completed(Value::Null))
}

/// The error a host surfaces in place of a blocked action (§6.2). It never carries content.
fn blocked(result: &RawEmitResult) -> Raw {
    raw(&format!(
        "blocked: {}",
        result.verdict.reason.as_deref().unwrap_or("")
    ))
}

/// The first behavior whose `when_args` equals the arguments, or that has none.
fn behavior<'a>(clauses: &'a [Behavior], args: &Value, what: &str) -> Result<&'a Behavior> {
    clauses
        .iter()
        .find(|b| b.when_args.as_ref().is_none_or(|v| v == args))
        .ok_or_else(|| format!("no matching behavior for {what}").into())
}

struct Loaded {
    value: Raw,
    is_error: bool,
}

/// Loads one skill between its two points (§3.1). A blocked load yields an error without
/// the skill content.
async fn load_skill(
    emitter: &mut Emissions<'_>,
    scenario: &Scenario,
    log: &mut Log,
    load: Raw,
) -> Result<Loaded> {
    let (pre_point, post_point) =
        SKILL_POINTS.ok_or("the scenario loads a skill, which this edition does not define")?;
    let refused = |result: RawEmitResult| Loaded {
        value: blocked(&result),
        is_error: true,
    };
    let pre = emitter.emit(pre_point, [("skill_load", load)]).await;
    if !pre.proceeds {
        return Ok(refused(pre));
    }
    let load = member(pre.request.as_raw_str(), "skill_load")?;
    let name: String = serde_json::from_str(member(load.get(), "name")?.get())?;
    let args: Value = serde_json::from_str(member(load.get(), "args")?.get())?;
    let skill = scenario
        .skills
        .iter()
        .find(|s| s.name == name)
        .ok_or_else(|| format!("unknown skill {name}"))?;
    let clause = behavior(&skill.behavior, &args, &format!("skill {name}"))?;
    log.skills.push(json!({"name": name, "args": args}));
    let result = object([
        ("value", clause.value.clone()),
        ("is_error", raw(&clause.is_error)),
    ]);
    let post = emitter
        .emit(post_point, [("skill_load", load), ("skill_result", result)])
        .await;
    if !post.proceeds {
        return Ok(refused(post));
    }
    Ok(Loaded {
        value: member(
            member(post.request.as_raw_str(), "skill_result")?.get(),
            "value",
        )?,
        is_error: clause.is_error,
    })
}

async fn call_tool(
    emitter: &mut Emissions<'_>,
    scenario: &Scenario,
    log: &mut Log,
    call: Raw,
) -> Result<Raw> {
    let pre = emitter
        .emit(InterceptionPoint::PreToolCall, [("tool_call", call)])
        .await;
    if !pre.proceeds {
        return Ok(blocked(&pre));
    }
    let call = member(pre.request.as_raw_str(), "tool_call")?;
    let name: String = serde_json::from_str(member(call.get(), "name")?.get())?;
    let args: Value = serde_json::from_str(member(call.get(), "args")?.get())?;
    let tool = scenario
        .tools
        .iter()
        .find(|t| t.name == name)
        .ok_or_else(|| format!("unregistered tool {name}"))?;
    let clause = behavior(&tool.behavior, &args, &format!("tool {name}"))?;
    log.tools.push(json!({"name": name, "args": args}));
    let outcome = match &clause.loads_skill {
        Some(skill) => {
            let id: String = serde_json::from_str(member(call.get(), "id")?.get())?;
            let load = json!({"id": format!("{id}-skill"), "name": skill, "args": {}});
            load_skill(emitter, scenario, log, raw(&load)).await?
        }
        None => Loaded {
            value: clause.value.clone(),
            is_error: clause.is_error,
        },
    };
    let result = object([
        ("value", outcome.value),
        ("is_error", raw(&outcome.is_error)),
    ]);
    let post = emitter
        .emit(
            InterceptionPoint::PostToolCall,
            [("tool_call", call), ("tool_result", result)],
        )
        .await;
    if !post.proceeds {
        return Ok(blocked(&post));
    }
    member(
        member(post.request.as_raw_str(), "tool_result")?.get(),
        "value",
    )
}
