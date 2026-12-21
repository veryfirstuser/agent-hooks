# ISSUE: No vector checks a replaced skill's content when a tool call loads it

**Date:** 2026-12-21
**Analyzed at:** commit `4be0615`

## Status: Open
## Priority: P3 (proposed, not triaged)
## Component: draft conformance vectors
## Category: test gap

## Summary

**What's wrong:** no vector covers a `transform` at `post_skill_load` when a tool call did
the load.

**Why it matters:** a host could return the original text in the tool result and ignore the
replacement. Redacted content would reach the model, and the host would pass all 13 skill
vectors.

## Evidence

§3.1 requires the tool result to carry only the content permitted at `post_skill_load`.

| Vector | Load made by | Verdict at `post_skill_load` |
| --- | --- | --- |
| `AH-CTK-194` | host | `transform` |
| `AH-CTK-197` | tool call | `allow` |
| `AH-CTK-198` | tool call | `deny` |

## Proposed fix

Add a draft vector based on `AH-CTK-197` with a `transform` at `post_skill_load`. Expect the
replacement in `tool_result.value`, and the original absent from `post_tool_call` and the
next `pre_model_call`. Add its id to the draft skip lists in the Rust, Python, TypeScript
and Go tests.

## Done when

- [ ] A host that returns the original content fails the new vector.
