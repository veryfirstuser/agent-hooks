# ISSUE: Five blocked-run vectors do not check why the run was blocked

**Date:** 2026-12-21
**Analyzed at:** commit `7d2dd48`

## Status: Open
## Priority: P3 (proposed, not triaged)
## Component: draft conformance vectors
## Category: test gap

## Summary

**What's wrong:** 5 of the 18 draft vectors that expect `run_outcome: blocked` do not
assert `verdict.reason`.

**Why it matters:** a host that blocks for the wrong reason, such as an internal error,
could still pass.

## Evidence

None of these has a `records` assertion:

| Vector | Reason it should check |
| --- | --- |
| `AH-CTK-011` | `ctk:input_blocked` |
| `AH-CTK-012` | `ctk:output_blocked` |
| `AH-CTK-022` | `host_error:verdict_invalid` |
| `AH-CTK-061` | `host_error:no_interceptor` |
| `AH-CTK-074` | `ctk:startup_blocked` |

For 022 and 061, the title names the reason but nothing checks it. This was found by
reading; no non-compliant host was run against them.

## Proposed fix

Add a `records` entry that asserts `verdict.decision` and `verdict.reason`, as
`AH-CTK-090` does. The released suites may have the same gap; they cannot be edited, so
check them and record the result.

## Done when

- [ ] All five vectors assert the decision and reason.
- [ ] A host that blocks with a different reason fails each one.
