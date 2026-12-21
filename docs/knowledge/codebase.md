# Codebase

See [ARCHITECTURE.md](../../ARCHITECTURE.md) for the design and latency budget.

## Layout

| Path | Contents |
| --- | --- |
| `spec/<version>/` | Normative text, TypeSpec source, generated JSON Schemas, examples |
| `spec/scripts/` | Spec cutter, example checker, schema equivalence tool |
| `conformance/<version>/` | CTK vectors and their grammar |
| `conformance/golden/` | Shared canonical JSON, identity and declaration fixtures |
| `emitters/` | TypeSpec emitters: `csharp`, `rust`, `reference-docs` |
| `sdk/rust/core/` | `agent-hooks-sdk` crate, the shared core |
| `sdk/rust/core/src/v08/` | Opt-in spec 0.8 API (`v08` feature) |
| `sdk/rust/core/src/draft/` | Opt-in, experimental draft API (`draft` feature); compiles the `v08/` runtime files against the draft contracts |
| `sdk/rust/conformance/` | Conformance suites for the Rust `v08` and `draft` APIs |
| `sdk/rust/ffi/` | C ABI, used by Go |
| `sdk/{python,typescript,go,csharp}/` | The other SDKs |
| `docs-site/` | Astro site; reads spec pages and schemas directly from `spec/` and `conformance/` |
| `scripts/` | CI and release checks, with their tests |

## How the SDKs relate

| SDK | Primitives | Binding |
| --- | --- | --- |
| Rust | the core itself | none |
| Python | Rust core | PyO3 (`agent_hooks._core`) |
| TypeScript | Rust core | napi-rs |
| Go | Rust core | cgo over `sdk/rust/ffi` |
| C# | its own managed implementation | none |

Primitives are canonical JSON and identity, verdict validation, transforms,
aggregation and record assembly. Dispatch loops, timeouts and approval handling
call user code, so each SDK implements them separately and they **can drift**.
Conformance vectors and golden fixtures are what hold them together.

Consequences:

- A core change needs the Python and TypeScript bindings and the FFI library
  rebuilt before their tests mean anything.
- A primitive fix must also be made in C# (`JsonCanonicalizer`, `Verdicts`,
  `WireValidator`, `HookEmitter.Dispatch`, `Declarations`).
- Inside Rust, the default API and `v08/` are separate implementations of many of
  the same concerns. Check whether a fix belongs in both.
- `core/src/hosted.rs` (feature `hosted`) exposes that runtime to other languages as JSON
  steps: the runtime says which user code to run, the binding runs it and reports back. The
  binding owns scheduling and deadlines, the runtime owns every rule.
- `v08/` and `draft/` share every runtime file, so a fix in `v08/*.rs` reaches both. Only
  `edition.rs` and `generated/` differ.
- Python reaches it through `agent_hooks.hooks`, TypeScript through `src/hooks.ts` and Go
  through `hooks.go` (`ah_hook_*` in the FFI). Their older emitters run 0.1; the draft
  support in those is an outdated snapshot.

## Generated files

`pnpm generate` rebuilds everything here except the last three rows.

| Output | Source |
| --- | --- |
| `spec/draft/schema/generated/` | `spec/draft/schema/src/*.tsp` |
| `conformance/draft/schema/generated/` | `conformance/draft/main.tsp` and `schema/` |
| `sdk/csharp/src/AgentHooks/Generated/` | bundle pinned by `AgentHooksSpecVersion` |
| `sdk/rust/core/src/v08/generated/` | bundle pinned by `workspace.metadata.agent-hooks.spec_version` |
| `sdk/rust/core/src/draft/generated/` | `spec/draft` |
| `spec/draft/REFERENCE.md` | `pnpm run generate:reference` |
| `sdk/typescript/binding.{js,d.ts}` | `pnpm run build:native` in `sdk/typescript` |
| `conformance/golden/identity.json` | `scripts/gen-golden-identity.py` |

Because the C# and Rust `v08` contracts are pinned to `0.8`, editing the draft
TypeSpec does not change them. An emitter change can. The Rust `draft` contracts do follow
the draft: run `pnpm generate` and commit them with the TypeSpec change. A new interception
point also needs a row in `sdk/rust/core/src/draft/edition.rs`.

The Python package also carries copies of the schemas and CTK vectors. Drift in
released copies fails CI; drift in the draft schema copy is only a warning.

`InterceptionRecord`'s cross-member `allOf` rules are hand-written in the C#
`WireValidator`; keep them in sync with the TypeSpec.

## Changing a wire shape

1. Decide whether it needs a [proposal](../proposals/README.md).
2. Edit the text and TypeSpec together in `spec/draft/`. TypeSpec conventions are
   in [CONTRIBUTING.md](../../CONTRIBUTING.md#schema-source).
3. Give any new declaration a category in `spec/scripts/reference.tsp`.
4. Run `pnpm generate` and `pnpm run generate:reference`.
5. Add or update vectors in `conformance/draft/vectors/`, marked
   `introduced_in: draft`.
6. Update SDK draft support separately, when its implementation is ready.
7. Add a line under "Unreleased specification" in the changelog.

## CI

- `ci.yml`: schema lint, one job per SDK, and repo lint. `draft-tests` is mostly
  advisory, but does enforce draft vector schema validation and the Rust draft
  contract codecs. The macOS and Windows jobs were advisory when written.
- `schema-drift.yml`: `drift` aggregates the generated-file and mirror checks.
- `change-class.yml`: blocks edits to released spec and conformance folders.
- `release.yml`: publishes; routed by tag. `pages.yml`: docs site. `codeql.yml`: CodeQL.
