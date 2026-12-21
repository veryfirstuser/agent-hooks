# ISSUE: The draft schema mirror check crashes outside GitHub Actions

**Date:** 2026-12-21
**Analyzed at:** commit `7c15873`

## Status: Fixed
## Priority: P3 (proposed, not triaged)
## Component: `sdk/python/scripts/check-draft-schema-mirror.py`
## Category: developer tooling

## Summary

**What's wrong:** the script stops with `KeyError: 'GITHUB_STEP_SUMMARY'` when a developer
runs it. Only GitHub Actions sets that variable.

**Why it matters:** the check is advisory and should exit 0 when the copies differ. Locally it
exits 1 with a traceback and never shows the difference.

## Evidence

- `python3 sdk/python/scripts/check-draft-schema-mirror.py` from the repository root:
  exit 1, `KeyError` at line 34.
- The same command with `GITHUB_STEP_SUMMARY` set to a file: exit 0, with the expected warning.
- The other two mirror scripts run locally without it.

The copies do differ from the draft today. That is expected (`CONTRIBUTING.md`) and is not
part of this bug.

## Proposed fix

When the variable is not set, print the summary to standard output.

## Done when

- [x] Without the variable, the script prints the difference and exits 0.
- [x] In GitHub Actions, the job summary is unchanged.

## Resolution

Fixed on 2026-12-21.

- **Script:** comparing the copies, writing the report and choosing where it goes are now
  separate. The report goes to the job summary when `GITHUB_STEP_SUMMARY` names a file, and to
  standard output when the variable is missing or empty. The local warning no longer points to a
  job summary.
- **Checked:** with the variable set, the output before and after the change differs only in
  temporary paths and timestamps.
- **Proof:** `scripts/test_check_draft_schema_mirror.py`, which CI runs. The tests for local use
  fail on the old script.
