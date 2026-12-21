# ISSUE: C# repeats two size limits as bare numbers

**Date:** 2026-12-21
**Analyzed at:** commit `7d2dd48`

## Status: Open
## Priority: P3 (proposed, not triaged)
## Component: C# SDK
## Category: maintainability

## Summary

**What's wrong:** the evidence limit (10240 bytes) and the extensions limit (65536 bytes)
are typed as numbers in each check and again in each message.

**Why it matters:** changing one copy and missing another would make the checks disagree
with each other or with their messages. Behavior is correct today.

## Evidence

| Limit | C# | Rust |
| --- | --- | --- |
| 10240 | `HookEmitter.Dispatch.cs:307-308`, `Verdicts.cs:69-70` | `EVIDENCE_MAX_BYTES` in `types.rs:441` |
| 65536 | `Verdicts.cs:71-72` | `RESPONSE_METADATA_MAX_BYTES` in `response.rs:13` |

C# files are in `sdk/csharp/src/AgentHooks/`, Rust files in `sdk/rust/core/src/`.

## Proposed fix

Add one named constant per limit and use it in the check and the message.

## Done when

- [ ] Each number appears once in the hand-written C# source.
- [ ] Error messages are unchanged.
