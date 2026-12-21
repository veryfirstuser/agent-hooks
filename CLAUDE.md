# CLAUDE.md

Agent Hooks is a specification plus five SDKs (Rust, Python, TypeScript, Go,
C#) for the interception contract between an agent host and the controls that
govern it. It is a contract, not a policy engine, sandbox or security boundary.

Background lives in [docs/knowledge/](docs/knowledge/README.md). Read the
relevant page before non-trivial work:

- [concepts.md](docs/knowledge/concepts.md): points, verdicts, composition, seams, trust model
- [codebase.md](docs/knowledge/codebase.md): where things live, how the SDKs relate, what is generated
- [versions-and-releases.md](docs/knowledge/versions-and-releases.md): spec versions, SDK tracks, tags
- [known-doc-drift.md](docs/knowledge/known-doc-drift.md): root docs that disagree with the code

## Which spec version applies

This is the easiest thing to get wrong. "Supports the draft" and "supports 0.8"
are different claims.

| Code | Spec version |
| --- | --- |
| Rust default API; `InterceptionEmitter` in Python, TypeScript and Go | `0.1`, and an outdated snapshot of `draft` |
| `HookEmitter` in Python (`agent_hooks.hooks`), TypeScript (`hooks`) and Go | `0.8` and `draft` (experimental, passes the draft vectors) |
| Rust `v08` feature (`sdk/rust/core/src/v08/`) | `0.8` |
| Rust `draft` feature (`sdk/rust/core/src/draft/`) | `draft` (experimental, passes the draft vectors) |
| C# | `0.8` only, pinned in `sdk/csharp/Directory.Build.props` |

There is no default version: hosts always name one. The one exception is Python's 0.1
API, where a missing version means `0.1` with a `DeprecationWarning`, because releases up
to `0.1.0b3` took none.

## Hard rules

- **Never modify released folders**: `spec/0.1`, `spec/0.8`, `conformance/0.1`,
  `conformance/0.8`. Edit `spec/draft/` and `conformance/draft/`. The only
  exception is adding a new example JSON under `spec/<X.Y>/schema/examples/<Type>/`.
- **Never hand-edit generated files**: any `generated/` or `Generated/` folder,
  `spec/draft/REFERENCE.md`, `sdk/typescript/binding.{js,d.ts}`. Change the
  source, regenerate, and commit both together.
- **Write a proposal** (`docs/proposals/`) for changes to required context fields,
  interception points, verdict shape, composition, failure semantics, identity or
  record shape, conformance claims, or the trust model. Put the proposal, spec text
  and schema in one PR. Leave SDK implementation plans out of it.
- **Do not rewrite accepted proposals.** They are point-in-time records; only the
  Status line changes.
- **Fail closed, never normalize.** Reject bad values with an actionable message.
- **Keep SDKs in agreement.** Put cross-SDK semantics in conformance vectors, not
  only per-SDK tests. C# reimplements the primitives, so a Rust core fix does not
  reach it.
- Do not refresh the Python draft schema mirror (`agent_hooks/schema/draft/`)
  unless the matching implementation changes too.
- Do not push tags. `v*` tags start publishing; published versions are permanent.

## Runtime code

- **Trace a bug across every implementation.** Check the Rust default API, Rust
  `v08`, C#, Python, TypeScript and Go for the same bug. Fix it, or name what is
  left in the PR.
- **Every failure path ends in the specified outcome and a record**: a deny, unless
  `on_error: continue` applies. Null returns, throwing callbacks, cancellation and
  malformed input must not escape as exceptions or become an accidental allow.
  Test each one.
- **Bound work on untrusted input.** Check depth and size before cloning, hashing
  or recursing. Avoid super-linear parsing.
- **Never copy untrusted content into errors or records.** Build records from
  defined fields only. Do not echo unknown keys or values in error details.
- **Report user-code failures by type name.** Never put an exception's message in a
  verdict or record (§6.3). Messages from the Rust core are fine.
- **Isolate interceptors.** Each gets its own deep copy of the context; parallel ones
  share a starting snapshot, never each other's changes.
- **A failing record sink never changes the verdict.**
- **Name every limit** as a constant used by both the check and its message.
- **Preserve values exactly.** Distinguish absent from explicit null. Keep original
  timestamps, numbers and unknown members when re-serializing a payload.
- **Preserve identity semantics.** With no transform, reuse `input_identity` as
  `enforced_identity`. Distinct inputs must never share a hash because of rounding
  or replacement characters.
- **Treat public API changes as binary changes.** In C#, add an overload, not an
  optional parameter. In Python, append new dataclass fields at the end.

## Spec, schemas and vectors

- **Keep spec text, TypeSpec, examples, vectors and proposal consistent.** After a
  normative change, search for every reference to the changed section, field or count.
- **Opening a schema must not drop a rule.** When relaxing a type, re-check each
  MUST and MUST NOT it enforced.
- **A vector must fail when the host is wrong.** Assert the record's `decision` and
  `reason`, not just that the run was blocked. Confirm a non-compliant host would
  fail it.

## Generators, tooling and CI

- **Generation clears stale output first**, and refuses to overwrite a file that
  lacks the generated header. `git diff` misses untracked files, so check drift
  with `pnpm check-for-changed-files`.
- **Unsupported constraints fail generation.** An emitter must never silently skip
  a TypeSpec constraint.
- **Update all three Cargo lockfiles together**: `sdk/rust`, `sdk/python` and
  `sdk/typescript` share the core crate, and CI uses `--locked`.
- **Do not duplicate CI logic.** Put checks in a script that CI and developers both
  run, and do not repeat conditions a job already guarantees.
- **Write new spec and emitter tooling in TypeScript** (`.ts`, not `.mts` or Python).
- **Use the pinned formatters**: Ruff from `sdk/python/requirements-dev.lock` and
  rustfmt from `rust-toolchain.toml`, not global installs.

## Commands

Toolchain: `mise trust && mise install && pnpm install`. Activate mise or prefix
commands with `mise exec --`.

```bash
pnpm build                    # everything, in dependency order
pnpm generate                 # schemas, SDK contracts, conformance grammar
pnpm run generate:reference   # spec/draft/REFERENCE.md
pnpm check-for-changed-files  # fails on ANY uncommitted change; run on a committed tree
```

Required test sets, as CI runs them (from the repo root):

```bash
# Rust
(cd sdk/rust && cargo fmt --all --check \
  && cargo clippy --locked --workspace --all-features -- -D warnings \
  && cargo test --locked --workspace --all-features -- --skip draft_)
# Python (once: uv pip install -r sdk/python/requirements-dev.lock, in a venv)
(cd sdk/python && maturin develop --release)     # again after any Rust core change
ruff format --check sdk/python scripts && ruff check sdk/python scripts
pytest sdk/python/tests -p no:agent_hooks_ctk -m "not draft"
# TypeScript (rebuilds the native binding)
pnpm --dir sdk/typescript test
# C#
(cd sdk/csharp && dotnet format --verify-no-changes && dotnet build -warnaserror \
  && dotnet test test/AgentHooks.Tests/ --filter "Category!=draft")
# Go (needs the FFI library first; mise sets the link path)
(cd sdk/rust && cargo build --locked -p agent-hooks-ffi --release)
(cd sdk/go && gofmt -l . && go vet ./... && go test ./... -skip DraftSuite)
```

Single test:

```bash
cargo test -p agent-hooks-sdk --features v08 --test v08_runtime <name>   # in sdk/rust
pytest sdk/python/tests/test_emitter_seams.py -k <name>
node --test --test-name-pattern "<name>" test/emitter.test.mjs           # in sdk/typescript, after a build
dotnet test test/AgentHooks.Tests/ --filter "FullyQualifiedName~<name>"  # in sdk/csharp
go test ./agenthooks -run <name>                                         # in sdk/go
```

Fast repo checks that need only Python 3:

```bash
python3 scripts/check-file-headers.py
python3 scripts/check-version-consistency.py
python3 scripts/check-spec-versions.py
python3 scripts/check-released-specs-immutable.py <base> HEAD   # commits only, not the working tree
```

## Conventions

- Sign off every commit (`git commit -s`, DCO). Imperative, factual subject;
  recent history mostly uses `type(scope): subject`.
- Everything lands by PR on a linear history (rebase merges).
- Keep PRs scoped. Split large changes and defer unrelated cleanup. A related fix
  may follow in another PR if this one names the gap.
- When reviewing, do not raise conflicts with unmerged PRs as blockers.
- Write short, plain docs: lead with why, cut repetition, define terms. Point
  readers to the latest release, not the draft.
- Every source file starts with `Copyright (c) Microsoft. All rights reserved.`
  in a line comment, then a blank line. A shebang stays first.
- Cite the spec section in code that implements a rule and in new error messages
  (`see spec §7.4`). Section numbers differ between 0.1
  and 0.8 (value domain is §4.4 in 0.1, §4.3 in 0.8), so check the right text.
- Name draft-only tests so the required jobs skip them: a `draft_` prefix in Rust,
  the `draft` pytest marker, `sdk/typescript/test/draft/`,
  `[Trait("Category", "draft")]` in C#, a `TestDraftSuite` prefix in Go.
- File bugs as `docs/bugs/open/ISSUE-<priority>-<area>-<slug>.md`, following
  [docs/bugs/README.md](docs/bugs/README.md). Move a bug to `docs/bugs/fixed/` in the
  change that completes its fix.
- Record user-visible changes in `CHANGELOG.md` under the matching unreleased section.
