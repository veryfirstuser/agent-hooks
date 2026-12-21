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

**Why it matters:** installing from source with a current Xcode gives a package that cannot
be imported. The published macOS arm64 wheels load today, but only because they were built
with an older macOS SDK. The release workflow uses `macos-latest`, so a runner update could
break the next release without any code change.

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

**Published packages**, tested from PyPI on the same Mac without the workaround:

| Package | Built with macOS SDK | `import agent_hooks` |
| --- | --- | --- |
| arm64 wheels `0.1.0a4`, `a5`, `b1`, `b2`, `b3` | 26.5 | works |
| `0.1.0b3` installed from source | 27.3 | `ImportError`, "mis-aligned LINKEDIT string pool" |

**Cause:** stripping leaves the library's string table misaligned (its offset is not a
multiple of 8). The published wheels have the same flaw. macOS rejects it only when the file
says it was built with a newer SDK. Changing only that recorded version, on copies, confirmed
it: the `b3` wheel marked 27.0 stops loading, and the source build marked 15.0 loads. The
exact version where this starts, between 26.5 and 27.0, was not tested.

**Not tested:** loading the Intel wheel (its string table is misaligned too), and the
TypeScript and Go native libraries, which are also Rust release builds.

## Proposed fix

1. Put the strip setting in the Cargo release profile of the affected packages, so every
   build gets it, including installs from source. Then remove it from `mise.toml`.
2. Import each macOS wheel in the release workflow before publishing. The runner's macOS must
   be recent enough to enforce the check; otherwise also check the string table's alignment.

## Done when

- [ ] A default release build and a source install both import on macOS 27 without mise.
- [ ] The TypeScript and Go libraries are checked too.
- [ ] The release workflow fails if a macOS wheel cannot be imported.
