# ISSUE: The draft does not say what happens when one tool call loads several skills

**Date:** 2026-12-21
**Analyzed at:** commit `4be0615`

## Status: Open
## Priority: P3 (proposed, not triaged)
## Component: draft spec, conformance
## Category: ambiguous requirement

## Summary

**What's wrong:** the nesting rule assumes a tool call loads one skill. If it loads two and
only one is denied, the required tool result is unclear.

**Why it matters:** hosts will differ. One drops the permitted skill too; another returns it
and hides the denied one.

## Evidence

`spec/draft/AGENT-HOOKS-DRAFT.md:209-213` (§3.1): "If the load is blocked, the tool result
MUST be an error that does not carry the content." No vector covers several loads.

**Example:** a tool loads skill A (permitted) and skill B (denied). Host 1 returns an error
for the whole call. Host 2 returns A with `is_error: false`.

## Proposed fix

State that the tool result MUST NOT carry any blocked content and MUST report each blocked
load as an error, and say how `is_error` is set when only some are blocked.

## Done when

- [ ] §3.1 covers several loads in one tool call.
- [ ] A draft vector covers one permitted and one denied load.
