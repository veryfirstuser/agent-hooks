# ISSUE: `AH-CTK-196` does not check that skill content is discarded

**Date:** 2026-12-21
**Analyzed at:** commit `4be0615`

## Status: Fixed
## Priority: P2 (proposed, not triaged)
## Component: draft conformance vectors, CTK grammar
## Category: test gap

## Summary

**What's wrong:** the vector's title says skill content is discarded when an interceptor
raises at `post_skill_load`. Nothing in it checks that.

**Why it matters:** a host that records the deny but still sends the content to the model
passes. That host fails open.

## Evidence

- `conformance/draft/vectors/AH-CTK-196-post-skill-interceptor-raises.json`: `expect` checks
  the two skill points, the load, the record and the run outcome. The scripted model
  answers "done" whatever it receives.
- `AH-CTK-192` checks the discard, but only for a deny that the interceptor returns.

## Proposed fix

Add an assertion to the vector grammar that a text appears in no `pre_model_call`, and use
it here. It must also hold when there is no `pre_model_call`: a host with the `terminate`
posture stops first, so an ordinary `pre_model_call` expectation would wrongly fail it.

Until then, the title and `spec_clause` (§6.1) claim more than the vector tests.

## Done when

- [x] A host that sends the content to the model fails the vector.
- [x] Correct `continue` and `terminate` hosts both pass.
- [x] `HARNESS.md` defines the new assertion.

## Resolution

Fixed on 2026-12-21 (not yet committed).

- New assertion `expect.model_input_must_not_contain`: a text appears in no
  `pre_model_call`. It holds when there is none, so both postures fit. It is defined in
  `vectors.tsp` and `HARNESS.md`, and implemented in the shared runner
  (`sdk/rust/core/src/ctk_engine.rs`) that the Rust, Python, TypeScript and Go kits use.
- `AH-CTK-196` uses it, and its title says what it checks.
- **Proof:** the unit test `model_input_must_not_contain_covers_every_model_call`. A scratch
  test also passed a leaking run and a clean run to the runner with this vector: only the
  leak failed the new assertion.
- **Not run:** a full host. No SDK supports skill loads yet, so every SDK skips the vector.
  The C# runner covers only 0.8, which has no such assertion.
