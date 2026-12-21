# ISSUE: The C# emitter's interceptor groups are untested, and it accepts interfaces Rust rejects

**Date:** 2026-12-21
**Analyzed at:** commit `4be0615`

## Status: Open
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

- [ ] The C# test fails with the old emitter sources and passes with the current ones.
- [ ] Both emitters reject both inputs, with a message that states the rule.
- [ ] Generated 0.8 output is unchanged.
