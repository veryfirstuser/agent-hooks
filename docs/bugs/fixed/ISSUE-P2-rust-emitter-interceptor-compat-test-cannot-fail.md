# ISSUE: The test that protects the `Interceptor` interface cannot fail

**Date:** 2026-12-21
**Analyzed at:** commit `4be0615`

## Status: Fixed
## Priority: P2 (proposed, not triaged)
## Component: Rust emitter tests
## Category: test gap

## Summary

**What's wrong:** a test should prove that a type with only the original eight hooks
still satisfies `Interceptor`. Its test type also has the skill hooks, so it passes
either way.

**Why it matters:** `Interceptor` must not change when skill hooks are added. If a later
change breaks that, every type that implements it stops compiling, and CI stays green.
The code generated today is correct.

## Evidence

- `sdk/rust/scripts/generate.test.mjs:703-707`: `assert_interceptor(&Dummy)` comes before
  the two skill `impl_hook!` lines. In Rust, an impl applies whatever its position in the
  function, so `Dummy` already has all ten hooks.
- During the review, `emitters/rust/src/render.tsx` was changed in a scratch copy so that
  `Interceptor` also required both skill hooks. The draft generation test and all 18
  emitter tests still passed.

## Proposed fix

Add a second struct that implements only the eight original hooks, and assert
`Interceptor` on it.

## Done when

- [x] The test passes on the current emitter.
- [x] It fails when `Interceptor` is made to require a skill hook.

## Resolution

Fixed on 2026-12-21 (not yet committed).

- `sdk/rust/scripts/generate.test.mjs` has a second type, `EightHooks`, that implements only
  the original eight hooks. `Interceptor` is now asserted on that type.
- **Proof:** in a scratch copy, the Rust emitter was changed so that `Interceptor` also
  requires the skill hooks. The test failed: `EightHooks: Interceptor` is not satisfied.
