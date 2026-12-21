# ISSUE: The draft-suites bug file misreports two test results

**Date:** 2026-12-21
**Analyzed at:** commit `4be0615`

## Status: Open
## Priority: P3 (proposed, not triaged)
## Component: `docs/bugs/open`
## Category: documentation

## Summary

**What's wrong:** [the draft-suites bug](../fixed/ISSUE-P2-sdk-draft-suites-fail-against-current-draft.md)
makes two claims that the code and the CI log do not support.

**Why it matters:** someone fixing it could look for a number-rounding bug that does not
exist, or expect CI to show failures it does not.

## Evidence

| Lines | Says | Actually |
| --- | --- | --- |
| 136-137 | `AH-CTK-095` passes only in TypeScript, perhaps because of rounding | TypeScript skips it. The vector needs `int64_json`, which that harness does not declare (`sdk/typescript/src/ctk/reference.ts:59-63`). An expected skip shows as a pass in the log. |
| 13-14 | The 99 cases fail in CI too | CI run 49692212136 shows 2 of the 5 Rust failures. `cargo test` stops at the first failing test program, so the other 3 never ran. |

## Proposed fix

Correct both statements. Line 33 is accurate but should say that TypeScript skips the vector.

## Done when

- [ ] Both statements match the code and the CI log.
