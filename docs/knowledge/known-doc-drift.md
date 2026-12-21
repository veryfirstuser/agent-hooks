# Known documentation drift

Places where a document disagreed with the code at commit `79aa6d9`
(2026-12-21). The code column was checked. Remove a row once the document is fixed.

| Document says | Code says |
| --- | --- |
| README, SECURITY, CONTRIBUTING: every SDK supports 0.1 and the draft, .NET included (`Spec.V01`, `Spec.SupportedVersions`) | C# is pinned to 0.8 only; the changelog records that the `Spec` API was removed |
| ARCHITECTURE: the C# SDK is "draft-only" | It compiles against `spec/0.8` |
| ARCHITECTURE: every SDK requires a compiled native artefact | C# is fully managed |
| ARCHITECTURE: the C# golden fixtures are asserted in `JcsTests` | The file is `JsonCanonicalizerTests.cs` |
| SECURITY: one root tag releases every SDK, and `v0.1.0-beta.3` is the latest tag | Rust and C# have their own tracks, with `0.8.0-beta.1` tags |
| CHANGELOG: Rust `0.8.0-beta.1` is an unreleased candidate | The tag `v-rust-0.8.0-beta.1` exists |
| CONTRIBUTING: skip Go draft tests with `-skip DraftOnly` | The Go draft test is `TestDraftSuite...`; CI uses `-skip DraftSuite` |
| CONTRIBUTING: skip Rust draft tests with `--skip draft_only` | There are also `draft_suite` and other `draft_*` tests; CI uses `--skip draft_` |
| proposals/README: statuses are Draft, Accepted, Rejected, Final, Superseded | P-003, P-004 and P-006 still say "Decided" |

Also: `sdk/typescript/responsibleai-agent-hooks-0.1.0-alpha.3.tgz` is a tracked
npm package archive for an old version. It looks accidental; confirm before removing it.
