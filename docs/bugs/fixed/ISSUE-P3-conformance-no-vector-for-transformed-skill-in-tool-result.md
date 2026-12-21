# ISSUE: No vector checks a replaced skill's content when a tool call loads it

**Date:** 2026-12-21
**Analyzed at:** commit `4be0615`

## Status: Fixed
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

- [x] A host that returns the original content fails the new vector.

## Resolution

Fixed on 2026-12-21 (not yet committed).

- Added `AH-CTK-203`. It expects the replacement in `tool_result.value`, and the original in
  neither `post_tool_call` nor any `pre_model_call`.
- The draft skip lists in the Rust, Python, TypeScript and Go tests include it.
- **Proof:** the vector validates against the grammar. A scratch test showed that the runner
  flags the original text in a model call. As with the other skill vectors, no host has run
  it yet.
