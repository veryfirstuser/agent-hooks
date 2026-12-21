# ISSUE: The Go formatting check in `CLAUDE.md` cannot fail

**Date:** 2026-12-21
**Analyzed at:** commit `4be0615`

## Status: Open
## Priority: P3 (proposed, not triaged)
## Component: `CLAUDE.md`
## Category: documentation

## Summary

**What's wrong:** `CLAUDE.md` lists `gofmt -l . && go vet ./...` as what CI runs. `gofmt -l`
exits 0 even when it finds badly formatted files, so the command carries on.

**Why it matters:** a developer or agent can pass locally and then fail the required Go job.

## Evidence

- `CLAUDE.md:126` has the command.
- Running the pinned `gofmt -l` on a badly formatted file listed it and exited 0.
- `.github/workflows/ci.yml:312` uses `test -z "$(gofmt -l .)"`, which does fail.

## Proposed fix

```bash
(cd sdk/go && test -z "$(gofmt -l .)" && go vet ./... && go test ./... -skip DraftSuite)
```

## Done when

- [ ] The documented command fails on a badly formatted Go file.
