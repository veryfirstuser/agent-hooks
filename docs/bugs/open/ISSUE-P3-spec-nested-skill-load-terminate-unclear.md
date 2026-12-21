# ISSUE: The draft does not say how to close a tool call when a nested skill load ends the turn

**Date:** 2026-12-21
**Analyzed at:** commit `7d2dd48`

## Status: Open
## Priority: P3 (proposed, not triaged)
## Component: draft spec, conformance
## Category: ambiguous requirement

## Summary

**What's wrong:** a tool call can load a skill. If a host error denies that load and the host
uses the `terminate` posture, the draft does not say whether `post_tool_call` is still
emitted.

**Why it matters:** hosts will differ, and an audit trail may show a tool call that never
finished.

## Evidence

In `spec/draft/AGENT-HOOKS-DRAFT.md`:

- §3.1 rule 5: `pre_tool_call` is followed by exactly one `post_tool_call` unless the *tool
  call* is blocked. Here only the skill load is blocked, so the rule requires it.
- §3.1 on nesting: the tool result MUST be an error, which also suggests it is emitted.
- §6.2 and §13.1: a `terminate` host ends the turn on the denied load. Neither says what
  happens to the tool call around it.

No vector covers this. `AH-CTK-198` nests a denied load, but its deny is not a host error, so
the posture does not apply.

## Proposed fix

State that the host emits `post_tool_call` with `is_error: true` before it ends the turn, so
the pairing rule has no exception.

## Done when

- [ ] §3.1 or §6.2 states the rule.
- [ ] A draft vector covers it for both postures.
