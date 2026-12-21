# ISSUE: The skill-load commits cannot go upstream as they are

**Date:** 2026-12-21
**Analyzed at:** commit `7d2dd48`

## Status: Open
## Priority: P3 (proposed, not triaged)
## Component: contribution process
## Category: process

## Summary

**What's wrong:** the skill-load work is on the `main` branch of a fork, in commits that do
not meet the contribution rules and have not run in CI.

**Why it matters:** upstream is unaffected so far. A PR from this branch would need its
commits rebuilt first, and mixed content makes review harder.

## Evidence

| Rule | `4be0615` | `7d2dd48` |
| --- | --- | --- |
| Signed off (`CONTRIBUTING.md`, DCO) | No | No |
| Factual, imperative subject (`CLAUDE.md`) | No | No |
| One topic per PR (`CLAUDE.md`) | Skill change, `CLAUDE.md`, `mise.toml`, knowledge pages and a bug file | Bug files only |
| CI checks | No runs | No runs |

- The fork's `main` is not protected, and its Actions list shows no runs. Upstream `main` is
  protected and still at `79aa6d9`.
- Nothing in `.github/` or `scripts/` checks sign-off, and a recent upstream PR shows no DCO
  check. A missing sign-off is therefore easy to miss.

## Proposed fix

1. Create a branch from upstream `main` with separate, signed-off commits: skill-load change,
   `mise.toml`, and documentation. This leaves the fork's history alone.
2. Open the skill-load PR, then rename `docs/proposals/skill-load-interception-points.md` to `P-<PR>-skill-load-interception-points.md` and update
   the links in `CHANGELOG.md` and the bug files.
3. Suggest a DCO check to the upstream maintainers.

## Done when

- [ ] Each PR has one topic, signed-off commits and passing required checks.
- [ ] The proposal file and every link to it carry the PR number.
