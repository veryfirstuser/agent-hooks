# ISSUE: The skill-load proposal overstates approvals, visibility and compatibility

**Date:** 2026-12-21
**Analyzed at:** commit `4be0615`

## Status: Fixed
## Priority: P3 (proposed, not triaged)
## Component: skill-load proposal
## Category: documentation

## Summary

**What's wrong:** three statements in the draft proposal are stronger than the design
supports.

**Why it matters:** maintainers will decide on the proposal using these statements.

## Evidence

All in `docs/proposals/skill-load-interception-points.md`:

| Lines | Says | Actually |
| --- | --- | --- |
| 75-76 | An approval binds to one skill and its content | At `pre_skill_load` it covers only the load's id, name and args. The content can change before the load. |
| 126, 138-139 | Missing support is visible, because an unbound point denies | A binding that omits `at` receives every point. An interceptor that allows points it does not recognize silently allows skills. |
| 160-173 | Covers hosts without skills and hosts that add the points | Leaves out hosts that already load skills. They stop conforming until they add the points. |

## Proposed fix

- Say that only an approval at `post_skill_load` also covers the content.
- Limit the visibility claim to bindings with an explicit `at`. List the other case as a
  cost of the chosen option and as a risk under Security.
- Add the missing host case, and name the change class (MAJOR) from `VERSIONING.md`.

## Done when

- [x] All three statements match the draft spec.

## Resolution

Fixed on 2026-12-21 by rewriting `docs/proposals/skill-load-interception-points.md` (not yet
committed). The line numbers under Evidence refer to the earlier text.

- **Approvals:** "Identity" and "Security and privacy" say that an approval at
  `pre_skill_load` covers only the id, name and arguments.
- **Visibility:** option E and "Security and privacy" limit the claim to bindings with an
  explicit `at` and list the silent-allow case as a cost and a risk.
- **Compatibility:** the "Backward compatibility" table adds hosts that already load skills
  and names the change class (MAJOR).

No test applies: this is a documentation change.
