# ISSUE: The 0.1 emitters still accept the draft and run an outdated snapshot of it

**Date:** 2026-12-21
**Analyzed at:** commit `4d0dec0`

## Status: Open
## Priority: P3 (proposed, not triaged)
## Component: Rust default API, `InterceptionEmitter` in Python, TypeScript and Go
## Category: SDKs lag the draft specification

## Summary

**What's wrong:** `InterceptionEmitter` accepts `agent-hooks/draft`, but implements an older
draft: bare transforms with a path, and declarations with a `declaration` member.

**Why it matters:** two APIs in one SDK claim the same wire string and disagree. A host that
picks the wrong one has valid draft responses denied as `host_error:verdict_invalid`. It fails
closed, so nothing is allowed by mistake.

**The current draft** runs on `HookEmitter`, or `agent_hooks::draft` in Rust.

## Evidence

- `SUPPORTED_SPEC_VERSIONS` lists `draft` in Rust, Python, TypeScript and Go.
- Running the draft vectors through `InterceptionEmitter` failed 86 of 117; see
  [the draft suites bug](../fixed/ISSUE-P2-sdk-draft-suites-fail-against-current-draft.md).
- Required tests use the draft there to test `on_error`, for example
  `sdk/python/tests/test_on_error.py`.

## Proposed fix

Decide between:

1. **Remove the draft from the 0.1 emitters.** One implementation per version. Breaking for
   hosts that use `on_error` with it; move those tests to `HookEmitter`.
2. **Deprecate it first**, with a warning that names `HookEmitter`, and remove it later.

## Done when

- [ ] Each SDK has one implementation of `agent-hooks/draft`, or the old one is deprecated.
- [ ] The `on_error` tests still run, against the implementation that stays.
- [ ] `CHANGELOG.md` records the change.
