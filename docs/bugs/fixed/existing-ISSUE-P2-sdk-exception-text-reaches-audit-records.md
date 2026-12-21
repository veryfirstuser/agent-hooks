# ISSUE: Exception text from user code reaches audit records

**Date:** 2026-12-21
**Analyzed at:** commit `7d2dd48`

## Status: Fixed
## Priority: P2 (proposed, not triaged)
## Component: Python, TypeScript and Go SDKs
## Category: information leak, spec violation

## Summary

**What's wrong:** when user code raises while its verdict is being serialized, the SDK
copies the exception's message into the verdict and the audit record.

**Why it matters:** the message can contain payload data, and records are meant to be
payload-free. §6.3 says "an exception type name is acceptable, an exception string is not".

## Evidence

Reproduced under `agent-hooks/0.1`. The context held the input `SECRET-INPUT`, and the
encoder of a returned value raised an error quoting it. Resulting record message:

| SDK | Where user code raised | Record `message` |
| --- | --- | --- |
| TypeScript | `toJSON` on `evidence`, from an interceptor | `Error: cannot encode SECRET-INPUT` |
| Python | `dict` subclass in `evidence` or the transform value, from an interceptor | `cannot encode SECRET-INPUT` |
| Go | `MarshalJSON` on the transform value, from an approval resolver | `json: error calling MarshalJSON ... cannot encode SECRET-INPUT` |

An exception raised directly by an interceptor is handled correctly: only its type is
recorded. So is a Go interceptor whose verdict fails to marshal.

Code that produces these messages:

- Python: `sdk/python/python/agent_hooks/emitter.py:1109`
- TypeScript: `codeAndDetail` in `sdk/typescript/src/emitter.ts:1570`, which falls back to `String(e)`
- Go: `sdk/go/agenthooks/emitter.go:1456`

Same pattern, found by reading and not reproduced:

- Python `emitter.py:891`, `1161`, `1432`, `1523`
- TypeScript: the other callers of `codeAndDetail` (`emitter.ts:857`, `1089`, `1358`, `1429`, `1501`)
- Go `emitter.go:927`, `1277`, `1281`, `1352`, `1356`, `1588`

C# reports type names on the callback paths that were read. Rust was not tested.

## Proposed fix

Keep messages from the Rust core (`AgentHooksCoreError`, `CoreError`). For any other
exception, report the type name or a fixed sentence. In Go, `%T` on the outer error gives
`*json.MarshalerError`, which is enough.

## Done when

- [x] Each case in the table records no text from the exception, with a test per SDK.
- [x] The paths found by reading are fixed or shown to be safe.
- [x] Messages from the core are unchanged.

## Resolution

Fixed on 2026-12-21.

- Each SDK has one helper that decides what a verdict may say about a caught error:
  `_failure_detail` (Python), `codeAndDetail` with `errorTypeName` (TypeScript) and
  `failureDetail` (Go). Core messages are kept; any other error reports only its type name.
- Every path listed above goes through it.
- **Also found and fixed:** a custom identity provider's message leaked in Go, and in Python
  when it raised a `ValueError`. In TypeScript, a getter that throws in a returned verdict
  escaped the emitter; it now denies.
- **Proof:** new tests in `test_emitter_seams.py`, `emitter.test.mjs` and `emitter_test.go`.
  They fail with the source change reverted.
- Read and safe: the Rust default API records fixed sentences, and C# records type names or the
  detail of its own `HookException`, documented as payload-free.
