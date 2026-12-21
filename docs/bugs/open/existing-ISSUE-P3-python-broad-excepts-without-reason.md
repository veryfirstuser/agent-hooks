# ISSUE: Five broad Python `except` blocks do not say why they are safe

**Date:** 2026-12-21
**Analyzed at:** commit `7d2dd48`

## Status: Open
## Priority: P3 (proposed, not triaged)
## Component: Python SDK
## Category: maintainability

## Summary

**What's wrong:** 5 of the 16 `except Exception` blocks silence the linter with
`# noqa: BLE001` but give no reason. The other 11 give one.

**Why it matters:** a broad catch can hide a real bug. The reason tells a reviewer it is
deliberate, usually to fail closed.

## Evidence

In `sdk/python/python/agent_hooks/`:

- `emitter.py:1462`, `emitter.py:1505`, `emitter.py:1522`
- `ctk/runner.py:707`, `ctk/runner.py:728`

## Proposed fix

Add the reason after the code, as in `# noqa: BLE001 (the raise failure of §6.3)`, or
narrow the exception type.

## Done when

- [ ] Every `noqa: BLE001` in the package has a reason.
