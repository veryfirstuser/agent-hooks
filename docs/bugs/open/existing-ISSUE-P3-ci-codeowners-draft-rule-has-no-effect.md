# ISSUE: The `CODEOWNERS` rule for the draft spec has no effect

**Date:** 2026-12-21
**Analyzed at:** commit `7d2dd48`

## Status: Open
## Priority: P3 (proposed, not triaged)
## Component: `.github/CODEOWNERS`
## Category: configuration

## Summary

**What's wrong:** `CODEOWNERS` names three owners for `/spec/draft`, but its last rules
override that with six owners.

**Why it matters:** any of the six can approve a change to the draft contract, although the
file appears to limit it to three.

## Evidence

GitHub uses the last matching pattern. The catch-all `*` comes after `/spec/draft`, matches
every path and lists all six owners. The rule for `/scripts/` comes after it and does apply.

This comes from reading the file and GitHub's documented rule. It was not tested with a PR.

## Proposed fix

Move `*` to the top of the file, with specific paths below it. Confirm with the maintainers
that three owners for the draft is intended; if not, remove the `/spec/draft` line.

## Done when

- [ ] A PR that changes only `spec/draft/` requests the intended owners.
