# ISSUE: The Python extension does not load on recent macOS when built with default settings

**Date:** 2026-12-21
**Analyzed at:** commit `7d2dd48`

## Status: Open
## Priority: P2 (proposed, not triaged)
## Component: Python SDK packaging, release workflow
## Category: build defect

## Summary

**What's wrong:** a release build of the Python extension fails to import on macOS 27.3.
`mise.toml` works around it for local builds only.

**Why it matters:** the release workflow builds the macOS wheels without the workaround, so
published wheels may fail in the same way.

## Evidence

Reproduced on macOS 27.3, arm64, with `maturin build --release --locked`, installing each
wheel into a clean environment:

| `CARGO_PROFILE_RELEASE_STRIP` | `import agent_hooks` |
| --- | --- |
| not set | `ImportError: dlopen(...)`, "mis-aligned" |
| `none` | works |

- `mise.toml:17-19` sets the variable (added in `4be0615`).
- `.github/workflows/release.yml:198-199` and the "Build macOS or Windows wheel" step do not.
  Nothing in `.github/` uses mise.

**Not tested:** the published wheels, wheels built on GitHub's `macos-latest`, and the
TypeScript and Go native libraries, which are also Rust release builds.

## Proposed fix

1. Install a published macOS wheel on macOS 27 and import it, to learn who is affected.
2. Put the strip setting in the Cargo release profile of the affected packages, so every
   build gets it, and remove it from `mise.toml`.
3. Import each macOS wheel in the release workflow before publishing.

## Done when

- [ ] A default release build imports on macOS 27 without mise.
- [ ] The TypeScript and Go libraries are checked too.
- [ ] The release workflow fails if a macOS wheel cannot be imported.
