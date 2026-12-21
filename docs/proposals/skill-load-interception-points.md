# Proposal: Interception points for skill loads

- **Status:** Draft
- **Created:** 2026-12-21
- **Author(s):** Mehmet Demir
- **PR:** none yet. The proposal takes its number, `P-<PR>`, from the pull request that introduces it.

See the [proposal process](README.md) for scope, lifecycle, decision
authority, and review window.

This is the design document for
[the missing skill-load point](../bugs/open/ISSUE-P2-spec-no-skill-load-interception-point.md).
Readers new to the project should start with
[Background](#background-for-new-readers). Reviewers who know the contract can
skip to [The gap](#the-gap-motivation) and
[Questions for reviewers](#questions-for-reviewers).

## Abstract

Agents increasingly load skills: named packages of instructions that the host
brings into the agent's context when needed. The contract has no point at which a
control can see or stop this. This proposal adds two interception points,
`pre_skill_load` and `post_skill_load`, that follow the tool-call pattern: the
same request envelope, verdicts, pairing, blocking and failure rules. Hosts that
load skills declare the capability `skill_loads`. Other hosts omit both points.
The operations go in a separate logical interface, `SkillInterceptor`, so code
that implements today's `Interceptor` is not broken.

Five designs were considered. The pair is recommended because it reports a skill
load as a skill load, lets an operator bind controls to it, and reuses rules that
implementers already know. Its main costs are a breaking specification change and
two pairs of events when a tool call performs the load.

The draft spec text, schemas and 13 conformance vectors exist. No SDK runtime
implements the points yet, so no host has run the vectors.

## Background for new readers

### What Agent Hooks is

Agent Hooks is a contract between an **agent host** (the program that runs the
model loop and executes tools) and **interceptors** (controls that decide what
the agent may do). It is a specification plus five SDKs. It is not a policy
engine, a sandbox or a security boundary (§1.4).

| Term | Meaning |
| --- | --- |
| Interception point | A fixed moment in the agent loop where the host asks its interceptors for a decision. The released spec has eight. |
| Verdict | An interceptor's answer: `allow`, `deny`, or `transform` (replace part of the request). |
| Composition | How several interceptors' verdicts combine into one, under a declared profile (§7). |
| Record | A payload-free audit entry the host writes for every emission (§10.3). It names the point, the decision and the reason, never the content. |
| Identity | A hash of the fields a decision was made on (§10.2). An approval is bound to it. |
| Host declaration | A document that states which points a host emits (its surface), its capabilities, and which interceptor is bound to which points (§7.7). |
| CTK | The conformance test kit: JSON vectors that a host runs to support a conformance claim (§13). |

The eight points fall into three groups:

| Group | Points | Rule |
| --- | --- | --- |
| Session | `agent_startup`, `agent_shutdown` | Always emitted |
| Content | `input`, `output` | Always emitted |
| Actions | `pre_model_call`/`post_model_call`, `pre_tool_call`/`post_tool_call` | A pair per action; a host without the capability omits the pair (§3.2) |

Two properties of the contract drive this design:

- **The point set is closed.** A host MUST NOT emit a point the spec does not
  define, and [P-333](P-333-schema-openness.md) kept `interception_point` closed
  when it opened almost everything else. A host cannot add its own skill point.
- **Failure is closed.** A missing binding, a failing interceptor or a malformed
  verdict produces a `deny` with a reserved `host_error:*` reason and a record
  (§6.3). Nothing falls back to allow.

### How the repository is organized

| Path | Holds |
| --- | --- |
| `spec/draft/` | The editable spec: prose (`AGENT-HOOKS-DRAFT.md`) and TypeSpec sources (`schema/src/`) that generate the JSON Schemas |
| `spec/0.1/`, `spec/0.8/` | Released specs. Immutable |
| `conformance/draft/` | The vector grammar and the vectors |
| `emitters/` | Code generators that turn TypeSpec into typed C# and Rust contracts |
| `sdk/rust/core/` | The Rust core. Python, TypeScript and Go bind to it |
| `sdk/csharp/` | A fully managed C# SDK that reimplements the core |

"Supports the draft" and "supports 0.8" are different claims. The default Rust
API, Python, TypeScript and Go implement 0.1 and an experimental draft. The Rust
`v08` feature and C# implement 0.8 only. [CLAUDE.md](../../CLAUDE.md) and
[docs/knowledge/](../knowledge/README.md) have the details.

The interceptor interface differs by SDK, which matters in
[Where the operations go](#where-the-operations-go):

| SDK | Interceptor shape |
| --- | --- |
| Python, TypeScript, Go, Rust default API | One generic `intercept(context)` method |
| C#, Rust `v08` | A typed hook per point, generated from `interface Interceptor` in `operations.tsp`, plus a composite that requires all of them ([P-183](P-183-hook-specific-type-contracts.md)) |

## The gap (Motivation)

A skill changes what an agent does by adding instructions to its context. Those
instructions may come from a third party, so they are both a control concern and a
prompt-injection path. Operators want to approve which skills load, inspect their
content, and know when they are used.

What a control can see today depends on how the host loads the skill:

| How the skill loads | Visible today? |
| --- | --- |
| The model calls a dedicated skill tool | At the tool points, but only by knowing that host's tool name and argument shape |
| The model reads the skill file with a general file or shell tool | Only by guessing from a path or command |
| A user or the host triggers the load, with no tool call | No event. The text may appear in `messages` at `pre_model_call`, unmarked, and a `deny` there blocks the whole model call |

No case is portable across hosts, and the last has no signal at all.

## Goals and non-goals

Goals:

- A control can identify, deny, or transform a skill load on any host that
  declares `skill_loads`, without host-specific parsing.
- The new points behave like the existing `pre_*`/`post_*` pairs.
- Existing implementations of `Interceptor` keep compiling.
- A host without skills changes nothing.

Non-goals:

- Measuring whether a skill was *useful*. That needs outcomes, not load events, and
  §1.1 keeps this contract a control plane. A `post_skill_load` interceptor can feed
  such a measurement.
- Naming the skill in the interception record (§10.3), which names no tool either.
  Loads can be counted from records by `interception_point`. Counts per skill
  need an interceptor.
- Defining a skill format, or listing available skills at `agent_startup`.
- Complete mediation (§1.4): a host's undeclared paths stay outside the contract.

## Specification

The normative text is in `spec/draft/AGENT-HOOKS-DRAFT.md`. This section
summarizes it.

### Recommended normative semantics

| Point | Position | Request members | `transform` replaces |
| --- | --- | --- | --- |
| `pre_skill_load` | Immediately before each load | `skill_load.{id,name,args}` | `skill_load.args` |
| `post_skill_load` | After the load completes or fails, before the content enters the context | the same, plus `skill_result.{value,is_error}` | `skill_result.value` |

- **Skill load (§2):** the host reads a skill's content so that it enters the
  agent's context, whatever triggered it: the model, a user or the host. Listing
  a name or description is not a load. Files read later are ordinary tool calls.
- **Pairing (§3.1):** exactly one `post_skill_load` follows each `pre_skill_load`
  with the same `skill_load.id`, unless the load is blocked. The host creates the
  `id`, because a load by a user or the host has no model-supplied one.
- **Nesting (§3.1):** when a tool call performs the load, the skill pair falls inside
  the tool pair. The tool result carries only the content permitted at
  `post_skill_load`. If the load is blocked, the tool result is an error without
  the content.
- **Subsetting (§3.2, §7.7.4):** both points are present or neither is, and
  `skill_loads` is listed exactly when both are. A host that declares it emits the
  pair for every load it performs.
- **Blocking (§6):** a `deny` at `pre_skill_load` prevents the load and suppresses
  `post_skill_load`. A `deny` at `post_skill_load` discards the content. In both
  cases the loop continues as if the load had failed.
- **Identity (§10.2):** the projection includes `skill_load.{id,name,args}` and
  `skill_result.{value,is_error}`. An approval at `pre_skill_load` therefore
  covers the load's id, name and arguments only; the content can still change
  before the load. Only an approval at `post_skill_load` also covers the content.
- **Posture (§13.1):** `tool_seam_host_error` also covers a `host_error:*` deny at
  the skill points.
- **Concurrency (§12.2):** concurrent loads each have their own pair and a
  distinct `skill_load.id`.

Verdicts, composition, approval, `on_error`, reserved reasons and the record shape
are unchanged.

The two cases, as event sequences:

```text
Load triggered by a user or the host        Load performed by a tool call

host: pre_skill_load   -> allow             host: pre_tool_call    -> allow
host: (reads the skill)                     host: pre_skill_load   -> allow
host: post_skill_load  -> allow             host: (reads the skill)
host: (content enters the context)          host: post_skill_load  -> allow
                                            host: post_tool_call   -> allow
                                            host: (tool result enters the context)

deny at pre_skill_load:  no read, no post_skill_load, a load error is surfaced
deny at post_skill_load: content discarded, a load error is surfaced
```

### Schema and wire impact

- New roots: `PreSkillLoadRequest`, `PostSkillLoadRequest`, `PreSkillHookResponse`,
  `PostSkillHookResponse`.
- Changed: `InterceptionPoint` and `AgentContext` gain two variants, `Capability`
  gains `skill_loads`, and `surface.interception_points` allows 10 items.
- `operations.tsp` gains `interface SkillInterceptor`. `Interceptor` is unchanged.

Requests, with the common members (`spec`, `timestamp`) left out:

```jsonc
// pre_skill_load
{
  "interception_point": "pre_skill_load",
  "skill_load": { "id": "sl-1", "name": "pdf-forms", "args": {} }
}

// post_skill_load
{
  "interception_point": "post_skill_load",
  "skill_load": { "id": "sl-1", "name": "pdf-forms", "args": {} },
  "skill_result": { "value": "<skill content>", "is_error": false }
}
```

Responses use the existing envelope
([P-006](P-006-interceptor-response-envelope.md)). A `transform` replaces one
whole member:

```jsonc
{ "verdict": { "decision": "transform", "transform": { "args": {} } } }               // pre
{ "verdict": { "decision": "transform", "transform": { "value": "<redacted>" } } }    // post
```

Each part mirrors its tool-call counterpart:

| Part | Tool call | Skill load |
| --- | --- | --- |
| Points | `pre_tool_call`, `post_tool_call` | `pre_skill_load`, `post_skill_load` |
| Request members | `tool_call.{id,name,args}`, `tool_result.{value,is_error}` | `skill_load.{id,name,args}`, `skill_result.{value,is_error}` |
| Response types | `PreToolHookResponse`, `PostToolHookResponse` | `PreSkillHookResponse`, `PostSkillHookResponse` |
| Capability | `tool_calls` | `skill_loads` |
| Logical interface | `Interceptor` | `SkillInterceptor` |

## Rationale

### Options considered

Two questions were decided separately: which events the contract defines
(options A to E), and where the new operations live in the typed interfaces.

#### A. Keep the current contract

Document in `docs/INTEROP.md` how hosts can expose skill loads as tool calls.

| Advantages | Costs and risks |
| --- | --- |
| No contract change, no version bump. | Loads by a user or the host stay invisible. |
| Can ship at once, and as a stopgap under any other option. | Controls depend on each host's tool names and argument shapes. |
| | Nothing tells an operator whether a host covers skills. |

#### B. Optional skill metadata on existing requests

Add an optional member, for example `skill`, to the requests where skill
content first appears (`pre_model_call`, `post_tool_call`).

| Advantages | Costs and risks |
| --- | --- |
| Additive, so MINOR under `VERSIONING.md`. | No event of its own. A `deny` blocks the whole model call or tool result, not the skill. |
| No new point or interface. | No way to stop a load before the host does the work. |
| Older interceptors ignore the member (§4.5). | The member must join the identity projection, or approvals do not cover it. |
| | A binding cannot select skill loads. |

#### C. Treat every skill load as a tool call

Require hosts to send every load through the tool points, including loads by a
user or the host, marked with a new member such as `tool_call.kind: "skill"`.

| Advantages | Costs and risks |
| --- | --- |
| Existing tool interceptors see skill loads with no code change. | Reports tool calls that never happened. Tool counts and tool policies change meaning for every existing user. |
| One pair per load, even for a load made by a tool. | An interceptor that does not know `kind` ignores it (§4.5) and judges a skill as a tool, with no signal. An allow-by-default tool policy passes every skill. |
| No new interface. | Bindings cannot select skills, and records do not distinguish them. |
| | A host with skills but no tools must claim `tool_calls`. |
| | Still needs a proposal: it adds a host obligation and an identity field. |

#### D. One `skill_load` point

A single point before the content enters the context.

| Advantages | Costs and risks |
| --- | --- |
| Smallest new surface: one point, one request type. | Breaks the pattern that every host action has a `pre_*`/`post_*` pair. |
| Covers every load path. | One point cannot both stop a load before it happens and inspect its content. Placed before, it cannot see content; placed after, the host has already fetched possibly remote content. |
| | Breaking (MAJOR), like E, for less capability. |

#### E. A `pre_skill_load`/`post_skill_load` pair

| Advantages | Costs and risks |
| --- | --- |
| Reuses the tool-call rules and shapes, so there are no new semantics to learn or test. | Breaking (MAJOR): two points to add in every SDK. |
| Covers every load path, and can stop a load before any work, then check what was loaded. | A load made by a tool call emits two pairs. A control that counts loads must count `post_skill_load` only. |
| A binding with an explicit `at` selects skill loads. A skill point with no binding denies and is recorded (§7.7.5). | A binding that omits `at` receives every surface point. An interceptor there that allows points it does not recognize silently allows skills. |
| Records identify a skill load by `interception_point`. | A host that already loads skills stops conforming to the new version until it emits the points. |
| Skills are declared separately from tools. | |

#### Comparison

| Quality | A | B | C | D | E |
| --- | --- | --- | --- | --- | --- |
| Sees loads by a user or the host | No | Partly | Yes | Yes | Yes |
| Can deny one skill without blocking more | No | No | Yes | Yes | Yes |
| Can stop a load before it happens and inspect content after | No | No | Yes | No | Yes |
| Events mean what they say | Yes | Yes | No | Yes | Yes |
| A binding can select skill loads | No | No | No | Yes | Yes |
| Missing control support is visible | No | No | No | With explicit `at` | With explicit `at` |
| Version class | None | MINOR | MAJOR | MAJOR | MAJOR |

#### Where the operations go

C# and Rust `v08` generate a typed hook per point and a composite interface that
requires all of them. Three placements were considered:

| Placement | Advantages | Costs and risks |
| --- | --- | --- |
| Add both operations to `Interceptor` | One interface to learn. | Every type that implements the composite stops compiling when those SDKs adopt the version. |
| Add them with default methods that return `allow` | No compile break. | An interceptor that never considered skills silently approves every load. This is a fail-open default in a fail-closed contract. |
| A separate `SkillInterceptor` interface | `Interceptor` is unchanged. A hook opts in by implementing the skill hooks. Later groups of points can be added the same way. | Two composites instead of one. Both emitters must pair points with operations across several interfaces. |

The third is recommended. It required an emitter change: both emitters used to
read operations only from the interface named `Interceptor`. They now collect
every interface whose name ends in `Interceptor`, and still fail generation if a
point has no operation or two operations claim one point
(`emitters/csharp/src/point-metadata.tsx`, `emitters/rust/src/inspect.ts`).

The SDKs with one generic `intercept(context)` method need no interface change.

### Recommendation (for discussion)

Option E, with a separate `SkillInterceptor` interface.

- **It keeps the contract truthful.** Tool policies, tool counts and records keep
  meaning tools. C changes that meaning for every existing user.
- **It fails more visibly than the alternatives.** With explicit `at` lists, a
  control that lacks skill support shows up as a missing binding and a recorded
  deny. Under B and C there is never a signal.
- **It adds no new semantics.** Pairing, blocking, transform, identity and
  failure rules are the tool-call rules.
- **It solves the general problem.** Before this change, any new point would
  break the C# and Rust `v08` composites.

Where the alternatives are better: A costs nothing and can ship first. B avoids a
MAJOR version. C reaches existing tool interceptors with no code change and emits
one pair for a load made by a tool. None of these outweighs mislabeled events or
silent gaps in policy.

Remaining objections and risks are listed under
[Questions for reviewers](#questions-for-reviewers).

### Related decisions

- [P-183](P-183-hook-specific-type-contracts.md) defined hook-specific types, which
  this proposal extends.
- [P-333](P-333-schema-openness.md) kept `interception_point` closed and requires
  support for a new point to be established before dispatch. This proposal relies on
  that rule.
- [P-008](P-008-failure-posture.md) defined `on_error`. It applies unchanged at
  the skill points.

## Security and privacy

- **Prompt injection.** Skill content is third-party text that the agent treats
  as instructions. `post_skill_load` lets a control inspect or redact it before
  the model sees it. `pre_skill_load` alone shows only what was requested.
- **Approval scope.** An approval at `pre_skill_load` does not cover the content.
  An operator who needs the content approved must gate `post_skill_load`.
- **Silent allow.** A binding without `at` receives the new points. An
  interceptor that returns `allow` for points it does not recognize then allows
  every skill. Mitigation: list supported points in `at` before the host adds
  the skill points (§4.5). The residual risk is an operator who does not.
- **Content handling.** Skill content follows the rules for tool results: it is
  untrusted, falls under the §12.3 bounds, and never enters records or host
  messages.
- **Coverage is self-declared.** A host that lists `skill_loads` but misses a load
  path is non-conformant, and the CTK cannot detect it (§1.4).

## Backward compatibility

Adding a point is a breaking specification change: MAJOR under
[VERSIONING.md](../../VERSIONING.md).

| Who | Effect |
| --- | --- |
| Hosts without skills | None. They omit both points. |
| Hosts that already load skills | Not conformant to the new version until they emit the points for every load and declare `skill_loads`. |
| Hosts that add the points | Must bind them. An unbound point denies every load in `enforce` mode (`host_error:no_interceptor`). |
| Interceptors bound with explicit `at` | Unaffected until the operator adds the skill points. |
| Interceptors bound without `at` | Receive the new points as soon as the host adds them. |
| Code implementing `Interceptor` in C# or Rust `v08` | Compiles unchanged. It handles skills only by also implementing the skill hooks. |
| Released versions 0.1 and 0.8 | Unaffected. |

## Performance and operational impact

Not measured. Each load adds two emissions, each bounded by the existing
interceptor timeouts. Content at `post_skill_load` is hashed for identity, as
tool results are, so cost grows with content size within the §12.3 bounds. A
load made by a tool call is hashed at `post_skill_load` and again inside the
tool result.

## SDK surface and implementation impact

Implementation follows acceptance. This section records what exists and what
constrains the order of work.

| Area | State |
| --- | --- |
| Draft spec text, TypeSpec, schemas, examples, `REFERENCE.md` | Written |
| Both emitters accept several interceptor interfaces | Written. The generated C# and Rust 0.8 contracts are unchanged |
| Vectors `AH-CTK-190` to `AH-CTK-202` | Written. Every SDK skips them |
| Runtime support in any SDK | Not started |

Constraints on the runtime work:

- The Rust core has its own point list, identity projection (`canonical.rs`),
  enforcement and declaration checks. Python, TypeScript and Go add builders and
  surface checks on top. A point accepted by the core but missing from the
  identity projection would leave the skill out of the identity, so approvals
  would not bind to it.
- C# and Rust `v08` are pinned to 0.8. They gain the skill hooks only when they
  adopt a version that has them.
- The draft suites of the Rust, Python, TypeScript and Go SDKs already
  [fail against the current draft](../bugs/open/ISSUE-P2-sdk-draft-suites-fail-against-current-draft.md)
  for unrelated reasons. Until that is fixed, those SDKs cannot reliably verify
  new draft vectors.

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

Known gaps in this coverage:

- [`AH-CTK-196` does not check that content is discarded](../bugs/open/ISSUE-P2-conformance-ctk-196-does-not-check-discard.md)
  when an interceptor raises at `post_skill_load`. A host that fails open there
  passes.
- [No vector covers a `transform` at `post_skill_load` inside a tool call](../bugs/open/ISSUE-P3-conformance-no-vector-for-transformed-skill-in-tool-result.md).
- [The test that protects `Interceptor` cannot fail](../bugs/open/ISSUE-P2-rust-emitter-interceptor-compat-test-cannot-fail.md),
  and the
  [C# emitter change has no test](../bugs/open/ISSUE-P3-csharp-emitter-interceptor-groups-untested-and-lax.md).
- No vector has run against a host, so the vectors themselves are unproven.

## Questions for reviewers

Design questions:

1. **Is a MAJOR change acceptable now**, or should option A ship first as a
   stopgap?
2. **Do customers need to block or edit skills, or only observe them?** If only
   observe, §1.1 makes any new point a harder fit, and B becomes more attractive.
3. **Is counting loads enough**, or must the record name the skill? That would
   be a record-shape change and a separate proposal.
4. **Should `agent_startup` list available skills**, so that unused ones can be
   found?
5. **Is the silent-allow risk for bindings without `at` acceptable**, or should
   the spec require an explicit `at` for the skill points?

Unresolved spec text, each with a proposed answer in its bug file:

6. [What counts as a load through a general-purpose tool?](../bugs/open/ISSUE-P2-spec-skill-load-definition-ambiguous.md)
   The draft says "when the host treats it as one", which two hosts can read
   differently. Until this is settled, the first goal holds only for the load
   paths a host chooses to treat as loads.
7. [What is the tool result when one tool call loads several skills and only some are denied?](../bugs/open/ISSUE-P3-spec-tool-call-with-several-skill-loads.md)
8. [Is `post_tool_call` emitted when a host error denies a nested load on a `terminate` host?](../bugs/open/ISSUE-P3-spec-nested-skill-load-terminate-unclear.md)

Before a pull request: the work must be
[rebuilt as signed-off, single-topic commits](../bugs/open/ISSUE-P3-process-skill-change-not-ready-for-upstream.md),
and a few draft texts still
[describe eight points](../bugs/open/ISSUE-P3-docs-stale-point-counts-after-skill-load.md).
