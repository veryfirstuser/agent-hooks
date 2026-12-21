# Concepts

Section numbers refer to [spec 0.8](../../spec/0.8/AGENT-HOOKS-0.8.md).

## Roles

- **Host**: the agent framework, runtime or gateway. Builds one emitter, emits a
  context at each point, and obeys the verdict.
- **Interceptor**: a control such as a policy engine, content filter or rate
  limiter. Receives the context and returns a verdict.
- **Approval resolver**: decides whether a liftable deny is lifted.
- **Identity provider**: computes the context identity that approvals and audit
  records bind to.

All four are fully trusted and share one process. The model, tools and external
inputs are untrusted. The contract does not promise complete mediation, and a
conformance claim is not a security certification (§1.4).

## Interception points (§3)

| Point | `transform` target |
| --- | --- |
| `agent_startup` | none |
| `input` | `input` |
| `pre_model_call` | `messages` |
| `post_model_call` | `response` |
| `pre_tool_call` | `tool_call.args` |
| `post_tool_call` | `tool_result.value` |
| `output` | `output` |
| `agent_shutdown` | none |

## Verdicts (§5)

There are exactly three: `allow`, `transform`, `deny`.

- A warning is not a verdict; `warnings[]` can ride on any of them.
- Escalation is not a verdict; it is a `deny` with an `approval` block, which
  stays a deny until a resolver lifts it.

Hosted transports may wrap the verdict in an envelope with `extensions`
([P-006](../proposals/P-006-interceptor-response-envelope.md)). Only the verdict
takes part in enforcement.

## Failure handling (§6.3, §11)

Everything fails closed. An invalid context, a raising interceptor, a timeout or
an invalid verdict becomes a deny with a `host_error:*` reason. So does having no
interceptors registered in `enforce` mode.

The one exception is `on_error: continue` (0.8 and draft only, §6.3.1). It covers
interceptor raise, timeout and invalid verdict. The host substitutes an allow
with `host_warning:control_failed`, records the cause in `substituted_for`, and
tells the principal.

`host_error:*` and `host_warning:*` are reserved for the host. A policy runtime
behind an interceptor reports its own failures as denies under its own namespace,
by convention `runtime_error:<code>`.

## Composition (§7)

The host, not the interceptor, picks a profile. It is stamped on every record.

- `sequential/first_deny` (default)
- `sequential/run_all`
- `parallel/strictest`
- `parallel/unanimous`

## Other seams

- **Host declaration** (§7.7): one JSON document with host configuration, surface
  and interceptor bindings. Anything the code cannot honour is refused at load
  with `declaration_error:*`; nothing is applied in part. An emitter built from
  one is sealed. A binding's `kind` is a key the host resolves in code.
- **Enforcement mode** (§8): `enforce`, or `evaluate_only` for records without effect.
- **Approval** (§9): a resolution must echo the context identity, so it binds to
  what the approver saw. With a redactor, the identity covers the redacted context.
- **Identity** (§10): `jcs-sha256` by default (RFC 8785 canonical JSON, then
  SHA-256), a named custom provider, or `null`. Integers beyond ±(2^53 − 1) are
  rejected, not rounded.
- **Record** (§10.3): one payload-free record per emission.

## Conformance (§13)

The Conformance Test Kit (CTK) is a set of JSON vectors (`AH-CTK-*`) run through a
`Harness` the host implements. A host declares its surface and must pass every
vector that applies to it. There are no levels or tiers. Claims name a released
version, never the draft, and are listed in
[CLAIMS.md](../../conformance/CLAIMS.md).

## What changed from 0.1 to 0.8

- Required context shrank to `spec`, `timestamp` and `interception_point`; session,
  agent, tenant, actor, budget and sequence members are gone, so identities differ
  ([P-270](../proposals/P-270-hooks-required-context.md)).
- `spec` alone selects the declaration format; there is no separate declaration
  version ([P-193](../proposals/P-193-host-declaration-spec-versioning.md)).
- Each point has its own request and response types
  ([P-183](../proposals/P-183-hook-specific-type-contracts.md)).
- Absent optional metadata is omitted rather than null
  ([P-213](../proposals/P-213-optional-metadata-without-null.md)).
- Objects and value sets are open unless they select a variant
  ([P-333](../proposals/P-333-schema-openness.md)).
- `on_error` was added ([P-008](../proposals/P-008-failure-posture.md)).
