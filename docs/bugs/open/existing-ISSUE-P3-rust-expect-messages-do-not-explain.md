# ISSUE: Some Rust `expect` messages do not say why failure is impossible

**Date:** 2026-12-21
**Analyzed at:** commit `7d2dd48`

## Status: Open
## Priority: P3 (proposed, not triaged)
## Component: Rust core
## Category: maintainability

## Summary

**What's wrong:** 14 `expect` messages name the operation instead of the reason it cannot
fail.

**Why it matters:** a reviewer cannot tell whether the panic is really unreachable. No
reachable panic was found.

## Evidence

In `sdk/rust/core/src/`:

- `response.rs:129`, `134`, `143`
- `ffi_surface.rs:89`, `100`, `112`, `131`, `402`, `637`, `651`, `662`, `677`
- `composition.rs:277` (`"non-empty"`)
- `v08/emitter.rs:206` (`"literal"`)

A good example already in the code is `"step 4 validated binding.id"`.

## Proposed fix

New code must state the reason. Update these when the surrounding code changes; a separate
cleanup is not required.

## Done when

- [ ] Each message states why it cannot fail, or the call returns an error instead.
