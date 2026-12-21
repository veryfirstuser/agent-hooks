# ISSUE: No interception point when a skill is loaded

**Date:** 2026-12-21
**Analyzed at:** commit `79aa6d9`

## Status: Open
## Priority: P2 (proposed, not triaged)
## Component: spec, conformance, all SDKs
## Category: missing capability (contract change, needs a proposal)

## Summary

**What's wrong:** Agent Hooks has no interception point for skills. A control
cannot reliably tell that a host loaded a skill, which one, or when.

**Why it matters:** Customers want to know whether their skills are useful.
Knowing that a skill was loaded is the first signal they need.

**Recommended fix:** [Fix 1](#fix-options). Write a proposal for a new, capability-gated pair of
points, `pre_skill_load` and `post_skill_load` (working names), that follows the
same interface pattern as `pre_tool_call` and `post_tool_call`. This alone does not measure usefulness; see
[Loaded is not useful](#loaded-is-not-useful).

## Progress

Fix 1, contract stage, is written but not merged. The analysis below describes the
code before it.

- [x] Proposal draft: [Interception points for skill loads](../../proposals/skill-load-interception-points.md). It needs its PR
      number and maintainer acceptance.
- [x] Draft spec, TypeSpec, schemas, examples and reference
- [x] Separate `SkillInterceptor` interface; both emitters support it. Generated C# and
      Rust 0.8 contracts are unchanged
- [x] Conformance vectors `AH-CTK-190` to `AH-CTK-203`
- [ ] SDK runtime support, after the proposal is accepted. Every SDK skips the new
      vectors until then, so no host has run them yet

## Original request

> skill help the harness aid in common work. Harness knows the skills and
> leverages them. Customers want a hook to detect skills are useful. We want a
> hook to check when skill is loaded. Our agent-hooks is missing that hook point

Added requirement:

> We have existing hooks and new hook should follow a similar interface pattern.

> Hooks should probably have a common interface. This skill hook should not break
> that hook interface

## Initial analysis

### The gap is confirmed

- The word "skill" appears in no tracked file: spec, schemas, vectors, SDKs or docs.
- Draft §3 defines eight points and says the set is closed. A host MUST NOT emit
  any other `interception_point`, so a host cannot add its own skill point.
- §4.5 opens most value sets but deliberately keeps this one closed. The Rust core
  rejects an unknown point as `host_error:context_invalid`
  (`sdk/rust/core/src/canonical.rs`, `interception_point_str`).
- `agent_startup` carries `agent_init.tools_registered` but no list of skills, so
  a control also cannot see which skills were available and never loaded.

### What a control can see today

How a skill loads depends on the harness. These are common patterns, not a survey:

| How the skill loads | Visible today? |
| --- | --- |
| The model calls a dedicated skill tool | Yes, at `pre_tool_call` / `post_tool_call`, but only by knowing that host's tool name and argument shape |
| The model reads the skill file with a general file or shell tool | Only by guessing from a path or command |
| The user invokes it, or the host injects it, with no tool call | No distinct event. The text may appear in `messages` at `pre_model_call`, with nothing marking it as a skill |

No option is portable, and the last case has no signal at all.

### Loaded is not useful

The request combines two needs:

1. **Detect a load.** New interception points solve this.
2. **Judge usefulness.** This needs the load tied to what followed: task outcome,
   errors, cost, user feedback. A load count shows use, not value.

Three parts of the contract affect the second need:

- §1.1 says the spec is a control plane and defines no passive observation or
  metrics interface. The proposal should justify the points as a control (allow or
  deny a skill, inspect or redact its content) and treat usage data as a benefit.
- The §10.3 record has no field naming the tool, and would have none naming the
  skill. Counting loads per skill therefore needs an interceptor that reads the
  request, or a change to the record shape.
- The draft request has no session identifier. The only shared correlation field
  is the optional `trace`, so linking a load to a later outcome depends on the host
  populating it or on state kept outside the contract.

### Options

| Option | For | Against |
| --- | --- | --- |
| **A. Document a mapping** onto the tool points in `docs/INTEROP.md` | No contract change; quick | Misses loads with no tool call; still host-specific |
| **B. Optional `skill` metadata** on existing requests | Additive (MINOR); no new point | No event of its own; `deny` would block the whole model call or turn, not the skill |
| **C. One `skill_load` point** before content enters the context | Covers every load path; smallest new surface | Breaking (MAJOR) under `VERSIONING.md`; does not follow the existing pattern for actions |
| **D. A `pre_skill_load` / `post_skill_load` pair** | Covers every load path; follows the model and tool pattern; can block a load before any work, then check what was loaded | Breaking (MAJOR); two points to add across every SDK instead of one |

**Recommendation: D.** The new hook must follow the existing interface pattern. In
that pattern, an action the host performs (a model call, a tool call) has a `pre_*`
and a `post_*` point. Single points are used only for session start and end, and for
content entering or leaving the agent. Loading a skill is an action. A can ship
first as a stopgap.

### Proposed interface (for the proposal, not decided)

Each part mirrors its tool-call counterpart:

| Part | Existing | New |
| --- | --- | --- |
| Points | `pre_tool_call`, `post_tool_call` | `pre_skill_load`, `post_skill_load` |
| Request types | `PreToolCallRequest`, `PostToolCallRequest` | `PreSkillLoadRequest`, `PostSkillLoadRequest` |
| Response types | `PreToolHookResponse`, `PostToolHookResponse` | `PreSkillHookResponse`, `PostSkillHookResponse` |
| Request members | `tool_call.{id,name,args}`, `tool_result.{value,is_error}` | `skill_load.{id,name,args}`, `skill_result.{value,is_error}` |
| `transform` replaces | `args`, then `value` | `args`, then `value` |
| Interceptor operations | `preToolCall`, `postToolCall` | `preSkillLoad`, `postSkillLoad` |
| Capability | `tool_calls` | `skill_loads` |
| C# | `OnPreToolCall`, `IPreToolCallHook` | `OnPreSkillLoad`, `IPreSkillLoadHook` |
| Rust `v08` | `on_pre_tool_call`, `PreToolCallHook` | `on_pre_skill_load`, `PreSkillLoadHook` |
| Python builder | `builder.pre_tool_call(...)` | `builder.pre_skill_load(...)` |
| TypeScript, Go builders | `preToolCall`, `PreToolCall` | `preSkillLoad`, `PreSkillLoad` |

The C# and Rust `v08` rows also have `post` forms. Request members at each point,
with the common fields (`spec`, `timestamp`) left out:

```jsonc
// pre_skill_load: before the host loads the skill
{
  "interception_point": "pre_skill_load",
  "skill_load": { "id": "sl-1", "name": "pdf-forms", "args": {} }
}

// post_skill_load: after loading, before the content enters the agent's context
{
  "interception_point": "post_skill_load",
  "skill_load": { "id": "sl-1", "name": "pdf-forms", "args": {} },
  "skill_result": { "value": "<skill content>", "is_error": false }
}
```

Behavior also follows the existing rules:

- **Pairing:** each `pre_skill_load` is followed by exactly one `post_skill_load`
  with the same `skill_load.id`, unless the load is blocked (§3.1). The host creates
  the `id`, because a user- or host-triggered load may not have one.
- **`deny` at `pre_skill_load`:** the skill is not loaded, `post_skill_load` is not
  emitted, and the loop continues as if the load had failed (§6.2).
- **`deny` at `post_skill_load`:** the content is discarded and never enters the
  context (§6.1).
- **Capability:** a host without skills omits both points, as §3.2 allows for model
  and tool points.
- **Arguments:** `args` is `{}` when a skill takes none.
- **Loads made by a tool call:** both pairs fire, nested: `pre_tool_call` →
  `pre_skill_load` → `post_skill_load` → `post_tool_call`.

To detect a load, a control reads `post_skill_load` with `is_error: false`.
`pre_skill_load` shows only that a load was attempted. Optional members, such as who
triggered the load or the skill's source and version, can be added if customers need
them.

### Common interface: must not break

A common interface already exists, and the skill hooks must use it unchanged:

- **Request:** the shared `HooksRequest` fields (`spec`, `interception_point`,
  `timestamp`, optional `trace` and `extensions`) plus the point's own members.
- **Response:** the shared `HookResponse<TVerdict>` envelope with the same `allow`,
  `transform` and `deny` verdicts. No new decision or skill-only response field.
- **Dispatch:** the same emitter, composition, approval, `on_error`, identity and
  record rules.

The effect on existing interceptor code differs by SDK:

| SDK | Common interface | Effect of adding two points |
| --- | --- | --- |
| Python, TypeScript, Go, Rust default API | One generic `intercept(context)` method | Signature unchanged; existing interceptors still compile or load |
| C# | Generated `IInterceptor`, which inherits all eight per-point interfaces | **Breaks** implementers if the skill interfaces are added to it |
| Rust `v08` | Generated `Interceptor` trait, which requires all eight per-point traits | **Breaks** implementers in the same way |

The C# and Rust `v08` types are generated from `interface Interceptor` in
`spec/draft/schema/src/operations.tsp`. Adding the skill operations there, the obvious
edit, would cause the break once those SDKs adopt the new spec version.

**Suggested approach:** generate separate per-point interfaces (`IPreSkillLoadHook`,
`IPostSkillLoadHook` and the Rust equivalents) and leave the eight-point composite as
it is. A hook opts in by also implementing the new interfaces.

**The emitters did not support this at `79aa6d9`.** Both paired points with operations only
through the interface named `Interceptor`, and failed generation if a point had no
operation there (`resolvePointMetadata` in `emitters/csharp/src/point-metadata.tsx`,
`inspectContracts` in `emitters/rust/src/inspect.ts`). Fix 1 changes that.

Do not avoid the break with default methods that return `allow`. An interceptor that
never considered skills would then silently approve every skill load.

### Risks

- **New denies on upgrade.** In `enforce` mode, a surface point with no binding is
  denied with `host_error:no_interceptor` (§7.7.5). A host that adds the
  skill points to its surface without a binding would block every skill.
- **Older interceptors receive the points.** An omitted `at` means every surface
  point (§4.5), so support must be established before dispatch.
- **Identity.** The core's `conditional_for` returns an empty projection for a point
  it does not list. Adding the points to the accepted list but not there would leave
  the skill out of `context_identity`, so approvals would not bind to it.
- **Sensitive or large content.** Skill text is untrusted input and may be large. It
  needs size bounds and must stay out of records and errors.

### Affected areas

| Area | Where |
| --- | --- |
| Proposal (required: changes the point set) | `docs/proposals/` |
| Spec text | `spec/draft/AGENT-HOOKS-DRAFT.md`: §1.4, §2, §3, §4, §5.2, §6, §7.7.4 ("4 to 8" points, which becomes 10), §10.2, §13.1 |
| Schema source | `spec/draft/schema/src/`: `interception-point`, `agent-context`, `hook-responses`, `operations`, `host-declaration` (`@maxItems(8)` becomes 10); `spec/scripts/reference.tsp` |
| Conformance | `conformance/draft/schema/src/vectors.tsp` (rules, capabilities, a mock skill), new vectors, `HARNESS.md` |
| Rust default API, FFI | `types.rs`, `enforce.rs`, `canonical.rs`, `declaration.rs`, `builder.rs` |
| Python, TypeScript, Go | Own point lists, builders and surface checks, plus a rebuild on the core |
| Rust `v08`, C# | Pinned to 0.8, so unchanged until a new spec version is adopted. Both hard-code the points (`v08/builder.rs`; `HookEmitterBuilder*.cs`, `Declarations.cs`); see [Common interface](#common-interface-must-not-break) |
| Docs | "Eight points" in `README.md`, `SECURITY.md`, `docs/` and `docs-site/` describes the released spec and stays correct until a version with these points is cut |

Released folders (`spec/0.1`, `spec/0.8` and their conformance suites) must not change.

## Fix options

Two fixes, compared on engineering quality only. Cost and effort were not used to choose.

### Fix 1 (recommended): dedicated skill points with an opt-in interface

This is option D plus the interface protection above.

1. Add `pre_skill_load` and `post_skill_load`, with their own request and response types,
   behind a `skill_loads` capability.
2. Declare their operations in a second TypeSpec interface, for example
   `SkillInterceptor`. Leave `Interceptor` with its eight operations.
3. Change both emitters to pair points across all interceptor interfaces, still failing
   if any point has no operation. Later points can then be added the same way.
4. Add `skill_load.{id,name,args}` and `skill_result.{value,is_error}` to the identity
   projection, so approvals bind to the skill.
5. Add vectors that fail a host which skips either point.

### Fix 2: treat every skill load as a tool call

Keep the eight points. Require hosts to send every skill load, including user- and
host-triggered ones, through `pre_tool_call` and `post_tool_call`, marked with a new
member such as `tool_call.kind: "skill"`. This is a stricter form of option B and
extends the advice `docs/INTEROP.md` already gives for MCP resource reads.

This also needs a proposal: it adds a host obligation and a conditional field, and
`kind` must join the identity projection or approvals would not cover it.

### Comparison

| Quality | Fix 1: dedicated points | Fix 2: marked tool calls |
| --- | --- | --- |
| Common interface | Unchanged; new interfaces are opt-in | Unchanged; no new interfaces |
| Accuracy | A skill load is reported as a skill load | User- and host-triggered loads are reported as tool calls that never happened |
| Existing tool policies | Unaffected | Start receiving skill loads. An allowlist may block them; an allow-by-default policy passes them without knowing they are skills |
| Older interceptors | Do not get the points if `at` is set to those they support | Get the event and ignore the unknown `kind` (§4.5) |
| Choosing what to handle | Bind to the skill points | No binding by kind; every tool hook must check `kind` |
| Missing support | A surface point with no binding is denied and recorded | No signal that a control does not understand skills |
| Audit | The record's `interception_point` identifies a skill load | The record looks like any tool call |
| Host capabilities | Skills declared separately from tools | A host with skills but no tools must claim `tool_calls` |
| Load through a real tool | Two nested pairs, one for the tool and one for the skill | One pair |

### Why Fix 1 is the better long-term solution

- **It fails safely.** A control that does not support skills is visible as a missing
  binding. In Fix 2 it silently treats a skill as an ordinary tool.
- **It keeps the contract truthful.** Tool policies, tool counts and audit records keep
  meaning tools. Fix 2 changes that meaning for every existing user.
- **It answers the customer's question.** Skill loads can be counted from records alone
  by `interception_point`. Counts *per skill* still need an interceptor or a record
  change, under either fix.
- **It solves the general problem.** Today any new point breaks the C# and Rust `v08`
  composite interfaces. Step 3 removes that problem for later points too.

**Where Fix 2 is better:** it reaches existing tool interceptors with no code change and
emits one pair for a load made by a tool. Neither outweighs mislabeled events and
silent gaps in policy.

**Remaining trade-off in Fix 1:** controls that see both pairs must not count one load
twice. Counting only at `post_skill_load` avoids this.

## Open questions

1. Does "loaded" mean the full skill content entering the context, or also the
   name and description being listed to the model? This analysis assumes the former.
2. Do customers need to block or edit skills, or only observe them? If only observe,
   §1.1 makes this a harder fit.
3. What would customers accept as evidence that a skill was useful?
4. Which target hosts have skills, and can each one intercept every load path?
5. Should `agent_startup` list available skills, so unused ones can be found?
6. Are files a skill pulls in later part of the load, or ordinary tool calls?

## Next steps

1. Answer questions 1 to 3 with the requesting customers.
2. Check the load paths of two or three target hosts.
3. Open a proposal for Fix 1 from `docs/proposals/TEMPLATE.md`, with Fix 2 as the
   alternative considered. Do not start SDK work before it is accepted.
4. Before adding draft support in the Rust default API, Python, TypeScript or Go, resolve
   [the failing draft suites](../fixed/ISSUE-P2-sdk-draft-suites-fail-against-current-draft.md).
   Until then those SDKs cannot reliably verify new draft vectors.

## Done when

- A control can detect each skill load, with the skill's name, without
  host-specific parsing.
- A `deny` keeps the skill content out of the context and produces a record.
- Hosts without skills stay conformant with no changes.
- Vectors cover allow, deny, transform and interceptor failure at both points, and
  fail against a host that skips either one.
- Names, types and behavior match the tool-call hooks in every SDK.
- The common request, response and interceptor interfaces are unchanged, and existing
  interceptors in every SDK still compile without edits.
