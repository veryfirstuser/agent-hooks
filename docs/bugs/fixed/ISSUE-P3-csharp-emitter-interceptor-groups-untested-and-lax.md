# ISSUE: The C# emitter's interceptor groups are untested, and it accepts interfaces Rust rejects

**Date:** 2026-12-21
**Analyzed at:** commit `4be0615`

## Status: Fixed
## Priority: P3 (proposed, not triaged)
## Component: C# emitter, Rust emitter error text
## Category: test gap and missing validation

## Summary

**What's wrong:** the C# emitter now supports several interceptor interfaces, but no test
covers it. It also accepts an empty or unrecognized interface, which the Rust emitter
rejects.

**Why it matters:** a regression would appear only when C# moves to a later spec version.
Bad schema input should stop generation in both emitters.

## Evidence

- **No test:** `sdk/csharp/scripts/generate.test.mjs` generates only from 0.8, which has one
  interceptor interface. With the old emitter sources restored, its 4 tests still passed,
  while generating from the draft failed.
- **Empty interface:** adding `interface EmptyInterceptor {}` makes C# generation succeed and
  write `public interface IEmptyInterceptor : ;`, which does not compile
  (`emitters/csharp/src/hook-authoring.tsx`, `PointHookInterfaces`).
- **Unrecognized interface:** for `interface Observer`, Rust fails with "unsupported
  interface" (`emitters/rust/src/inspect.ts:1026`). C# generates a public `IObserver`. C# did
  this before; the Rust check is new.
- **Unhelpful errors:** neither message says that the name must end in `Interceptor`.

## Proposed fix

- Extend the C# test to generate from the draft in its temporary checkout. Check that
  `IInterceptor` has eight bases and `ISkillInterceptor` has two.
- Fail on interceptor interfaces with no operations, and on unrecognized interfaces.
- State the naming rule in both emitters' errors.

## Done when

- [x] The C# test fails with the old emitter sources and passes with the current ones.
- [x] Both emitters reject both inputs, with a message that states the rule.
- [x] Generated 0.8 output is unchanged.

## Resolution

Fixed on 2026-12-21 (not yet committed).

- `sdk/csharp/scripts/generate.test.mjs` now generates from the draft. It checks the exact
  bases of `IInterceptor` (eight) and `ISkillInterceptor` (two), and that missing, duplicate,
  empty and unrecognized cases fail.
- Both emitters reject an empty interface and an unrecognized one. The second error states
  the naming rule.
- **Proof:** with the emitter sources from `79aa6d9`, the new C# test fails. New cases in
  `emitters/rust/src/inspect.test.ts` cover Rust. Generated 0.8 output is unchanged.
