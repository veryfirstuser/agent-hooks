# ISSUE: A bad resolver or identity provider result crashes the emission

**Date:** 2026-12-21
**Analyzed at:** commit `e167b8c`

## Status: Open
## Priority: P2 (proposed, not triaged)
## Component: Python, TypeScript and Go SDKs
## Category: spec violation, missing record

## Summary

**What's wrong:** some bad results from an approval resolver or a custom identity provider
escape the emitter as an exception. No verdict or record is produced.

**Why it matters:** every failure must end in a deny and a record (§6.3, §9, §10.1). A host
that catches the exception and carries on has allowed the action, and the audit trail does not
show it.

## Evidence

Reproduced under `agent-hooks/draft` with a liftable deny:

| SDK | Input | Result |
| --- | --- | --- |
| Python | resolver returns `None`, a string or `{}` | `AttributeError` escapes |
| Python | identity provider returns `5` | `AgentHooksCoreError` escapes |
| TypeScript | resolver returns `null` or `undefined` | `TypeError` escapes |
| Go | identity provider panics | the panic escapes |

In Python, an identity provider that returns `None` is not refused either: the emission runs
unbound. §10.1 says a provider that returns a non-string MUST fail as
`host_error:context_invalid`.

**Not tested:** Rust and C#, and the identity computed after a transform.

## Proposed fix

Check each result where it enters the emitter. A malformed resolution becomes
`host_error:approval_resolver_failed`, and a provider failure becomes
`host_error:context_invalid`.

## Done when

- [ ] Each case above ends in a deny with a record, with a test per SDK.
- [ ] Rust and C# are checked for the same cases.
