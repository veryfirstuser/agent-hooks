# Versions and releases

Rules: [VERSIONING.md](../../VERSIONING.md). Procedures:
[RELEASING.md](../../RELEASING.md); follow it step by step for a real release.

## Specification versions

| Version | Status | Wire string |
| --- | --- | --- |
| 0.8 | Released 2026-12-10, latest | `agent-hooks/0.8` |
| 0.1 | Superseded, still the gating suite for the coordinated SDKs | `agent-hooks/0.1` |
| draft | Working text, never claimed | `agent-hooks/draft` |

- Versions are `MAJOR.MINOR` with no patch or pre-release part. Additive changes
  bump MINOR; breaking changes bump MAJOR.
- Released folders are frozen. Even a wording fix waits for the next version.
- As of 2026-12-21 the draft text matches 0.8 apart from its header, wire string
  and paths.

## Release tracks

The spec and three SDK tracks version independently.

| Track | Tag | Version source | Publishes to |
| --- | --- | --- | --- |
| Specification | `spec/X.Y` | the folder | nothing; merging publishes the docs |
| Coordinated ("legacy"): Python, TypeScript, Go | `vX.Y.Z[-pre.N]` | `sdk/python/pyproject.toml`, `sdk/typescript/package.json` | PyPI, npm |
| Rust | `v-rust-X.Y.Z[-pre.N]` | `sdk/rust/Cargo.toml` | crates.io |
| C# | `v-csharp-X.Y.Z[-pre.N]` | `sdk/csharp/Directory.Build.props` | NuGet |

State in the repository at commit `79aa6d9`:

- Coordinated manifests say `0.1.0-beta.4`; the newest local tag is
  `v0.1.0-beta.3`, so beta.4 is not tagged.
- Rust and C# are both `0.8.0-beta.1`, and both tags exist. A tag does not prove
  that the package was published.

## Things that catch people out

- The host declaration has its own version under 0.1 and in the coordinated SDKs
  (`agent-hooks-declaration/1.0`, and `1.1` under the draft). In 0.8 it has none.
- The SDKs require `spec` in a declaration even under 0.1, although the 0.1 text
  makes it optional. This is deliberate.
- Changing `SUPPORTED_SPEC_VERSIONS` means changing the Rust, Python, TypeScript
  and Go cores together, plus the table in VERSIONING.md.
- Go has no published module tag; consumers pin a commit. Do not push an
  `sdk/go/v*` tag: that decision is open, and the module proxy caches tags for good.
- Publishing uses OIDC from the release workflow. There are no registry tokens.
- On a failed Rust or C# publish, check the registry before retrying.
- Rust's minimum version is 1.88; the build toolchain is pinned to 1.95.0 in both
  `mise.toml` and `sdk/rust/rust-toolchain.toml`. Change both pins together.
