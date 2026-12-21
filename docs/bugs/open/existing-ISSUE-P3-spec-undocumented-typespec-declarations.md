# ISSUE: 13 draft TypeSpec declarations have no doc comment

**Date:** 2026-12-21
**Analyzed at:** commit `7d2dd48`

## Status: Open
## Priority: P3 (proposed, not triaged)
## Component: draft TypeSpec
## Category: documentation

## Summary

**What's wrong:** 13 of 123 named declarations in `spec/draft/schema/src/` have no doc
comment.

**Why it matters:** the TypeSpec is the source for the generated schemas and reference, so
readers get no description of these types.

## Evidence

| File | Declarations |
| --- | --- |
| `host-declaration.tsp` | `BoundedTimeoutMs`, `ApprovalConfig`, `PostureConfig`, `TimeoutsConfig`, `RecordsConfig`, `FailureConfig`, `FirstDenySupport`, `RunAllSupport`, `StrictestSupport`, `UnanimousSupport`, `SurfaceBase` |
| `agent-context.tsp` | `HooksRequest` |
| `approval.tsp` | `ResolutionBase` |

## Proposed fix

Add a short doc comment to each, citing its spec section. Regenerate the schemas and
`REFERENCE.md` in the same change.

## Done when

- [ ] Every model, union, enum, scalar and interface has a doc comment.
- [ ] Generated files are up to date.
