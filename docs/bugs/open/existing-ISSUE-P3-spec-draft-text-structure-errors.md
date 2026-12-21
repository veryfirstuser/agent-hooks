# ISSUE: The draft spec has three editing errors

**Date:** 2026-12-21
**Analyzed at:** commit `7d2dd48`

## Status: Open
## Priority: P3 (proposed, not triaged)
## Component: draft spec
## Category: documentation

## Summary

**What's wrong:** the draft has a leftover sentence fragment, a skipped section number and a
paragraph that splits a table.

**Why it matters:** the `null` identity row does not render as part of its table, and readers
may look for a missing §7.7.2. Released 0.8 has the same errors and is frozen, so the draft is
the place to fix them.

## Evidence

In `spec/draft/AGENT-HOOKS-DRAFT.md`:

| Section | Error |
| --- | --- |
| §12.2, item 2 | "within a session." is left over after a complete sentence |
| §7.7 | Numbering goes from 7.7.1 to 7.7.3 |
| §10.1 | A paragraph ("Content-derived identities are unsalted…") sits before the last row of the `identity_provider` table |

## Proposed fix

Remove the fragment and move the paragraph below the table. For §7.7, renumbering would break
many references, so mark 7.7.2 as intentionally unused instead.

## Done when

- [ ] The table renders with all three rows.
- [ ] The fragment is gone and the numbering gap is explained.
