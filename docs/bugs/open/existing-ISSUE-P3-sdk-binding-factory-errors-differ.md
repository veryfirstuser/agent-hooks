# ISSUE: SDKs disagree on showing a binding factory's error message

**Date:** 2026-12-21
**Analyzed at:** commit `7d2dd48`

## Status: Open
## Priority: P3 (proposed, not triaged)
## Component: Rust default API, Python, TypeScript and Go SDKs
## Category: inconsistency

## Summary

**What's wrong:** when a binding factory (kind resolver) refuses its config, some SDKs put
its message in the load error and others do not.

**Why it matters:** load errors are logged and config may hold secrets
(`docs/IMPLEMENTING.md`, "What a kind is"). Four implementations rely on each factory author
not to echo the config.

This is not an audit record leak: a refused document produces no verdict or record (§7.7.6).

## Evidence

| Implementation | Includes the message? | Where |
| --- | --- | --- |
| Rust default API | Yes | `sdk/rust/core/src/emitter.rs:658` |
| Python | Yes | `sdk/python/python/agent_hooks/emitter.py:574` |
| TypeScript | Yes | `sdk/typescript/src/emitter.ts:559` |
| Go | Yes | `sdk/go/agenthooks/declaration.go:1444` |
| Rust `v08` | No, a fixed sentence | `sdk/rust/core/src/v08/declaration.rs:1564` |
| C# | No, the exception type only | `sdk/csharp/src/AgentHooks/Declarations.cs:555`, `595` |

Including it looks deliberate: Python documents that "the message MUST NOT echo the config".

## Proposed fix

Report the type name, matching the project rule for user-code exceptions.

**Trade-off:** users lose the factory's explanation of what was wrong with the config. If
that is too costly, add an explicit way for a factory to return a safe message, in every SDK.

## Done when

- [ ] All implementations follow one documented rule, with a test in each.
