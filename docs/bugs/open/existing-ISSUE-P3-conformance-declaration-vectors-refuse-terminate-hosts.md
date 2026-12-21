# ISSUE: Some declaration vectors cannot pass on a host with the `terminate` posture

**Date:** 2026-12-21
**Analyzed at:** commit `4be0615`

## Status: Open
## Priority: P3 (proposed, not triaged)
## Component: draft conformance vectors
## Category: wrong expectation

## Summary

**What's wrong:** 11 draft vectors expect an outcome for hosts that stop the run on a
host error (`terminate`). Their declarations do not set that posture, so such a host must
refuse to load them.

**Why it matters:** a correct `terminate` host fails these vectors.

## Evidence

- Affected: `AH-CTK-144`, `AH-CTK-148`, `AH-CTK-149`, `AH-CTK-150`, `AH-CTK-151`, `AH-CTK-153`, `AH-CTK-155`, `AH-CTK-157`, `AH-CTK-159`, `AH-CTK-189`, `AH-CTK-201`. Each has `run_outcome_by_posture` and an accepted declaration without
  `configuration.posture`.
- `AH-CTK-201` is new. The other 10 were there before the skill-load change.
- §7.7.4: `posture.tool_seam_host_error` defaults to `continue` and MUST equal the posture the
  code implements. The Rust loader enforces it in `sdk/rust/core/src/declaration.rs:2659`.

This was found by reading the spec and code. No in-tree harness was run with `terminate`.

## Proposed fix

Let the runner set the declared posture to the harness's posture before loading, and
document that in `HARNESS.md`. Setting a fixed posture in each vector would only move the
problem to `continue` hosts.

The released 0.8 suite may have the same flaw. It cannot be edited, so check it and record
the result.

## Done when

- [ ] Correct `continue` and `terminate` hosts both pass every affected vector.
