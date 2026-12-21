# P-XXX: Interception points for skill loads

- **Status:** Draft
- **Created:** 2026-12-21
- **Author(s):** Mehmet Demir
- **PR:** (to be added when the pull request exists; its number replaces XXX)

See the [proposal process](README.md) for scope, lifecycle, decision
authority, and review window.

## Abstract

Agents increasingly load skills: named packages of instructions that the host
brings into the agent's context when needed. The contract has no point at which a
control can see or stop this. This proposal adds two interception points,
`pre_skill_load` and `post_skill_load`, that follow the tool-call pattern: the
same request envelope, verdicts, pairing, blocking and failure rules. Hosts that
load skills declare the capability `skill_loads`. Other hosts omit both points.
The operations go in a separate logical interface, `SkillInterceptor`, so code
that implements today's `Interceptor` is not broken.

## The gap (Motivation)

A skill changes what an agent does by adding instructions to its context. Those
instructions may come from a third party, so they are both a control concern and a
prompt-injection path. Operators want to approve which skills load, inspect their
content, and know when they are used.

Today a control sees a skill load only when a tool call performs it, and then only
by recognizing that host's tool name and arguments. When a user or the host triggers
the load, no point marks it. The text may appear in `messages` at
`pre_model_call`, but nothing identifies it as a skill, and a `deny` there blocks
the whole model call. The set of points is closed (§3), so a host cannot add its own.

## Goals and non-goals

Goals:

- A control can identify, deny, or transform any skill load a host performs.
- The new points behave like the existing `pre_*`/`post_*` pairs.
- Existing implementations of `Interceptor` keep compiling.

Non-goals:

- Measuring whether a skill was *useful*. That needs outcomes, not load events, and
  §1.1 keeps this contract a control plane. A `post_skill_load` interceptor can feed
  such a measurement.
- Naming the skill in the interception record (§10.3), which names no tool either.
- Defining a skill format, or listing available skills at `agent_startup`.
- Complete mediation (§1.4): a host's undeclared paths stay outside the contract.

## Specification

### Recommended normative semantics

| Point | Position | Request members | `transform` replaces |
| --- | --- | --- | --- |
| `pre_skill_load` | Immediately before each load | `skill_load.{id,name,args}` | `skill_load.args` |
| `post_skill_load` | After the load completes or fails, before the content enters the context | the same, plus `skill_result.{value,is_error}` | `skill_result.value` |

- **Skill load (§2):** the host reads a skill's content so that it enters the
  agent's context, whatever triggered it. Listing a name or description is not a
  load. Files read later are ordinary tool calls.
- **Pairing (§3.1):** exactly one `post_skill_load` follows each `pre_skill_load`
  with the same `skill_load.id`, unless the load is blocked. The host creates the
  `id`.
- **Nesting (§3.1):** when a tool call performs the load, the skill pair falls inside
  the tool pair. The tool result carries only permitted content.
- **Subsetting (§3.2, §7.7.4):** both points are present or neither is, and
  `skill_loads` is listed exactly when both are. A host that declares it emits the
  pair for every load it performs.
- **Blocking (§6):** a `deny` at `pre_skill_load` prevents the load and suppresses
  `post_skill_load`. A `deny` at `post_skill_load` discards the content. The loop
  continues as if the load had failed.
- **Identity (§10.2):** the projection includes `skill_load.{id,name,args}` and
  `skill_result.{value,is_error}`, so an approval binds to one skill and its content.
- **Posture (§13.1):** `tool_seam_host_error` also covers a `host_error:*` deny at
  the skill points.

Verdicts, composition, approval, `on_error`, reserved reasons and the record shape
are unchanged.

### Schema and wire impact

- New roots: `PreSkillLoadRequest`, `PostSkillLoadRequest`, `PreSkillHookResponse`,
  `PostSkillHookResponse`.
- Changed: `InterceptionPoint` and `AgentContext` gain two variants, `Capability`
  gains `skill_loads`, and `surface.interception_points` allows 10 items.
- `operations.tsp` gains `interface SkillInterceptor`. `Interceptor` is unchanged.

## Rationale

### Options considered

#### A. Keep the current contract

Document how hosts can expose skills as tools.

| Advantages | Costs and risks |
| --- | --- |
| No contract change. | Loads by a user or the host stay invisible. Controls depend on each host's tool names. |

#### B. Treat every skill load as a tool call

Require hosts to send every load through the tool points, marked with a new member
such as `tool_call.kind: "skill"`.

| Advantages | Costs and risks |
| --- | --- |
| Existing tool interceptors see skill loads. | Reports tool calls that never happened. |
| One pair per load, even for a load made by a tool. | An interceptor that does not know `kind` ignores it (§4.5) and judges a skill as a tool, with no signal. |
| | Bindings cannot select skills, and records do not distinguish them. |

#### C. One `skill_load` point

| Advantages | Costs and risks |
| --- | --- |
| Smallest addition. | Breaks the pattern that every host action has a `pre_*`/`post_*` pair. |
| | One point cannot both stop a load before it happens and inspect its content. |

#### D. A `pre_skill_load`/`post_skill_load` pair

| Advantages | Costs and risks |
| --- | --- |
| Reuses the tool-call rules and shapes. | Two points in every SDK. |
| Missing support is visible: an unbound point denies and is recorded. | A load made by a tool call emits two pairs. |

#### Where the operations go

Adding them to `Interceptor` would break every type that implements the whole
interface in C# and Rust, because the generated composite would require two more
hooks. Default methods that return `allow` would avoid the compile error by silently
approving skills. A separate interface does neither, and gives later points the same
path.

### Recommendation (for discussion)

Option D, with a separate `SkillInterceptor` interface. It keeps tool events and
records truthful, fails visibly when a control lacks support, and adds no new
semantics to learn. The main cost is two pairs of events for a load made by a tool;
a consumer that counts loads should count `post_skill_load` only.

### Related decisions

- [P-183](P-183-hook-specific-type-contracts.md) defined hook-specific types, which
  this proposal extends.
- [P-333](P-333-schema-openness.md) kept `interception_point` closed and requires
  support for a new point to be established before dispatch. This proposal relies on
  that rule.

## Security and privacy

- `post_skill_load` lets a control inspect third-party instructions before the model
  sees them. `pre_skill_load` alone shows only what was requested.
- Skill content follows the rules for tool results: it is untrusted, falls under the
  §12.3 bounds, and never enters records or host messages.
- A host that lists `skill_loads` but misses a load path is non-conformant, and the
  CTK cannot detect it (§1.4).

## Backward compatibility

Adding a point is a breaking specification change
([VERSIONING.md](../../VERSIONING.md)).

- **Hosts without skills** change nothing: they omit both points.
- **Hosts that add the points** must bind them. An unbound point denies every load in
  `enforce` mode.
- **Existing interceptors** receive the new points if their binding omits `at`,
  because the default is every surface point. An operator lists the supported points
  in `at` before the host adds the new ones (§4.5).
- **Existing code** that implements `Interceptor` compiles unchanged. It handles
  skills only by also implementing the skill hooks.
- **Released versions** 0.1 and 0.8 are unaffected.

## SDK surface and implementation impact

Implementation follows acceptance. The generated C# and Rust contracts gain separate
per-point hooks and a `SkillInterceptor` composite when those SDKs adopt a version
with these points. The other SDKs have one generic interceptor method, whose signature
does not change.

## Conformance and tests

The draft suite gains `AH-CTK-190` to `AH-CTK-202`, gated on `skill_loads`.

| Case | Expected result |
| --- | --- |
| Allowed load | Pair emitted in order, before the model sees the content |
| `deny` at `pre_skill_load` | No load, no `post_skill_load`, recorded reason |
| `deny` at `post_skill_load` | Content absent from the next model call |
| `transform` at each point | Loader receives the new args; only the new content enters the context; identity changes |
| Interceptor raises at each point | `host_error:interceptor_failed` |
| Load made by a tool call | Skill pair nested in the tool pair; denied content absent from the tool result |
| Approval of a liftable `deny` | The skill loads |
| Load error | `post_skill_load` with `is_error: true` |
| Skill point with no binding | `host_error:no_interceptor`, no load |
| Surface with one skill point | Refused as `declaration_error:inconsistent` |
