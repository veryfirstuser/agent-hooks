# ISSUE: The documentation drift page misses three mismatches

**Date:** 2026-12-21
**Analyzed at:** commit `7d2dd48`

## Status: Open
## Priority: P3 (proposed, not triaged)
## Component: `docs/knowledge`, governance and conformance docs
## Category: documentation

## Summary

**What's wrong:** `docs/knowledge/known-doc-drift.md` lists where documents and code disagree.
It misses three cases, and `docs/knowledge/README.md` repeats two of them as fact.

**Why it matters:** readers use these pages to decide who must review a change and what CI
enforces.

## Evidence

| Document says | Actually |
| --- | --- |
| `GOVERNANCE.md:10`: `CODEOWNERS` names two owners for every path. The knowledge README also describes one maintainer and a second code owner. | `CODEOWNERS` lists six owners on most paths |
| `conformance/HARNESS.md:90` and `RUNNER.md`: a failing .NET draft suite fails `draft-tests` | That job has no .NET step. C# runs its pinned 0.8 suite in other jobs (`ci.yml:355-363`) |
| `docs/proposals/README.md:75-77`: no minimum review window while the repository is private. The knowledge README says "Once the repository is public". | The upstream repository is public, so the 7-day window applies now |

## Proposed fix

Correct the source documents and the knowledge README. Until then, add the three rows to the
drift page.

## Done when

- [ ] Each document matches the code, or the drift page lists it.
