# ISSUE: The C# SDK has no decision on `ConfigureAwait(false)`

**Date:** 2026-12-21
**Analyzed at:** commit `7d2dd48`

## Status: Open
## Priority: P3 (proposed, not triaged)
## Component: C# SDK
## Category: open question

## Summary

**What's wrong:** no `await` in the C# SDK uses `ConfigureAwait(false)`, and nothing says
whether that is deliberate.

**Why it matters:** in an app with a synchronization context, such as WPF or WinForms, code
that blocks on an SDK task (`.Result`, `.Wait()`) can deadlock. ASP.NET Core and console
apps have no such context and are not affected.

## Evidence

- 26 lines in `sdk/csharp/src/AgentHooks/*.cs` contain `await`; `ConfigureAwait` appears nowhere in
  `sdk/csharp`.
- The analyzer rule for this, CA2007, is not configured.

No deadlock has been reproduced or reported.

## Decision needed

- **Adopt it:** add it to every `await` and enable CA2007 so it stays that way. Check first
  whether interceptors or approval callbacks rely on resuming in the caller's context.
- **Do not adopt it:** document that callers must not block on SDK tasks.

## Done when

- [ ] The C# maintainers choose one and it is written down.
- [ ] If adopted, CI enforces it.
