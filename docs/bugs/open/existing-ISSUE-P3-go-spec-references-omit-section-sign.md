# ISSUE: Go error messages write spec references differently

**Date:** 2026-12-21
**Analyzed at:** commit `7d2dd48`

## Status: Open
## Priority: P3 (proposed, not triaged)
## Component: Go SDK
## Category: inconsistency

## Summary

**What's wrong:** Go messages say `(see spec 10.1)`. Rust, C#, Python and TypeScript say
`(see spec §10.1)`.

**Why it matters:** the same error reads differently per SDK, and one search does not find
them all.

## Evidence

22 lines in `sdk/go/agenthooks/`: 11 in `emitter.go`, 6 in `declaration.go`, 5 in
`types.go`. None uses `§`.

## Proposed fix

Use `§` in new messages now. Change the existing ones together in one release and note it in
`CHANGELOG.md`, because callers may match the current text.

## Done when

- [ ] Go messages use `(see spec §X)`.
