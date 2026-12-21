# Review checklist

Built from review comments on `responsibleai/agent-hooks` pull requests and from
patterns in the committed code, as of 2026-12-21. PR numbers show where a lesson came
from. **Pattern** marks a convention the code already follows; hold new code to it.
Known gaps are filed in `docs/bugs/open/`, so do not report them as new.

Contents: [Every change](#every-change) · [Runtime code](#runtime-code) ·
[Rust](#rust) · [C#](#c) · [Python, TypeScript, Go](#python-typescript-go) ·
[Spec and schemas](#spec-and-schemas) · [Vectors and tests](#vectors-and-tests) ·
[Generators and scripts](#generators-and-scripts) · [CI and releases](#ci-and-releases) ·
[Docs and proposals](#docs-and-proposals) · [Do not report](#do-not-report)

## Every change

- Does it do what it appears to intend, and only that? Unrelated cleanup belongs elsewhere.
- Which spec version does this code implement? Default Rust, Python, TypeScript and
  Go: 0.1 and draft. Rust `v08` and C#: 0.8. Judge it by that text.
- Is user-visible behavior in `CHANGELOG.md`, under the right release? (#347)
- Do comments and docs describe what the code now does? (#258)

## Runtime code

**Failure paths (#252, #369).** For every callback (interceptor, resolver, redactor,
identity provider, sink, notifier, kind factory), ask what happens when it:

- throws or panics, synchronously or after awaiting;
- returns null, or an already-completed result after cancellation;
- never returns, or finishes just as the timer fires (#161).

Each must reach the outcome the spec assigns and still produce a record. A null from
a configured redactor or identity provider is a failure, never "not configured".
Cancellation never becomes an allow or a liftable deny. `on_error: continue` covers
only interceptor raise, timeout and invalid verdict; approval failures always deny (#333).

**Reserved reasons.** The reason must match the cause: `verdict_invalid`,
`interceptor_failed`, `interceptor_timeout`, `context_invalid`, `transform_invalid` and
the `approval_*` reasons are not interchangeable (#265, #312).

**Untrusted input (#133, #233, #329).** Check depth and size before cloning, hashing,
recursing or serializing. Depth guards must be iterative, like `check_depth` in
`sdk/rust/core/src/canonical.rs`. Look for quadratic parsing of long numbers or strings.

**Leaks (#133, #267, #333, #369).** Error details and records must not carry request
keys or values. §6.3: "an exception type name is acceptable, an exception string is
not." For any exception user code can raise, including while its value is being
serialized, use the type name or a fixed sentence citing the spec, such as
`"the response root is not a JSON object (see spec §5)"`. Messages from the Rust core
(`AgentHooksCoreError`, `CoreError`) are allowed. This includes errors a
binding factory raises at load time.
Build records from defined
fields, never by cloning a verdict and removing fields. Validate identifier-like
strings, such as trace ids, before recording them.

**Values (#232, #252, #308, #329).** Test property presence separately from null: a
transform to `null` is valid. Keep original timestamp text, number precision and
unknown members when re-serializing. Reject lone surrogates, duplicate members and
out-of-range integers wherever the spec requires it; do not repair them.

**Identity (#233, #369, #375).** With no transform, `enforced_identity` reuses
`input_identity`; do not call the provider twice. Two different inputs must not hash
alike through rounding or replacement characters. Keep the input identity when a
later step fails.

**Composition.** A lone `allow` keeps its reason and evidence (#369, #374). Warnings
deduplicate on `reason` and `message` only (#333). Unknown members never change
enforcement (#369).

**Isolation (Pattern).** Each interceptor gets its own deep copy of the context, and
parallel interceptors share one starting snapshot, never each other's changes. See
`structuredClone` in `sdk/typescript/src/emitter.ts` and `DeepClone` in
`HookEmitter.Dispatch.cs`.

**Record sinks (Pattern).** A sink that throws never changes the verdict.

**Spec references (Pattern).** Code that implements a rule cites its section. New error
messages use `(see spec §10.1)`, with the `§`, in every language including Go.

**Limits (Pattern).** Every limit is a named constant used by both the check and its
message, like `EVIDENCE_MAX_BYTES` in `sdk/rust/core/src/types.rs`.

**Parity.** Compare the same path in Rust default, Rust `v08`, C#, Python, TypeScript
and Go. If the bug or behavior exists there too, report which ones are left.

## Rust

- User callbacks run inside `catch_unwind`; no lock is held across one (#369).
- Pattern: no `.unwrap()` in non-test core code. In new code, an `expect` message says
  why it cannot fail (`"step 4 validated binding.id"`), not what it was doing
  (`"ctx serialize"`). Neither is used on unvalidated input.
- Pattern: FFI entry points run core calls inside `guarded`, and each unsafe function
  has a `# Safety` section.
- Replaced sinks and other captured resources are released, not kept by a clone (#369).
- `v08` works without `tokio-timeout`; CI tests that build.
- An FFI change needs its Python, TypeScript and Go callers and `agent_hooks.h`.

## C#

- Public signature changes are binary changes: add an overload, never an optional
  parameter to an existing method (#140, #267).
- Return copies or immutable types; a caller must not be able to change a sealed
  emitter's state (#267, #292). Use `ImmutableArray` for fixed lists (#239).
- Pattern: classes and records are `sealed`, `static` or `abstract`; null checks use
  `ArgumentNullException.ThrowIfNull`, `is null` and `is not null`; string prefix,
  suffix and index checks pass `StringComparison.Ordinal`.
- Prefer `Task` to `ValueTask` without a measured reason (#202).
- Follow .NET naming, and avoid names that collide with common namespaces such as
  `Host` or `Trace` (#233, #334).
- Validate every argument before the first use, and before running any factory, so a
  refusal leaves nothing half-built (#258, #267).
- `WireValidator`'s hand-written record rules match `interception-record.tsp` (#329).
- No new runtime package dependencies; the SDK advertises zero.

## Python, TypeScript, Go

- Primitives go through the Rust core; flag a local reimplementation.
- Python: new dataclass fields go last, since callers may use positions (#138).
  Handle `asyncio.CancelledError` separately; `except Exception` does not catch it.
- Python pattern: dataclasses use `slots=True`, plus `frozen=True` for values. A broad
  `except` carries `# noqa: BLE001` and the reason it is safe.
- TypeScript pattern: `unknown` rather than `any`, and named exports only.
- TypeScript: `binding.js` and `binding.d.ts` change only through the native build.
- Go: every callback has a deferred `recover` that reports the panic with `%T`, never
  its value (Pattern); check integer narrowing (#119).

## Spec and schemas

- Text, TypeSpec, examples, vectors and proposal agree, including section
  references, listed counts and field names (#183, #333).
- Normative words are uppercase `MUST`, `SHOULD`, `MAY`. Terms are defined in §2 (#108, #183).
- Opening or relaxing a type keeps each rule it used to enforce; forbid a single
  member with `not`/`required` where needed (#333).
- Use native TypeSpec: named models, unions with `string` for open sets, `safeint`,
  `utcDateTime`, `Record<unknown>`; avoid raw `$ref` extensions (#270, #284, #298).
- Pattern: every model, union, enum, scalar and interface has a doc comment.
- Optional members are omitted, not nullable, unless null has its own meaning (#213).
- Examples validate, use the right wire string and are meaningful on their own (#179, #183).

## Vectors and tests

- Would a wrong host fail? Typical holes: the scripted model says "done" whatever the
  host did; only `run_outcome` is checked; an append passes as a replace (#302, #312).
- Assert `verdict.decision` and `verdict.reason` on the relevant record. AH-CTK-180
  in `conformance/draft/vectors/` is a good model.
- Do not over-constrain hosts: avoid exact message text or layout (#69, #312).
- The title and file name match what is asserted (#333).
- Draft vectors have `introduced_in: draft`. Draft-only tests carry the marker CI
  filters on. Tests of pinned 0.8 behavior stay in the required set (#267).
- A bug fix has a regression test that fails without it. Behavior shared by SDKs has a
  vector, or the PR says why not.

## Generators and scripts

- Output is cleared before generating, a missing-file error is the only one ignored,
  and files without the generated header are never overwritten (#227, #355).
- Every constraint the emitter cannot express fails generation, including on array
  items, base scalars and closed models (#329).
- Match on types or scalars, not property names (#308).
- Drift checks notice untracked files (#232, #327).
- Workspace dependencies still give the right build order from a clean install (#348, #364).
- Regexes use `[0-9]`, not `\d`, for ASCII versions in Python. Symlinks are rejected
  where folders are trusted (#169).
- New spec and emitter tooling is `.ts` (#305, #316).

## CI and releases

- File names and other data in workflow commands are escaped (#169, #170).
- Actions are pinned to a commit; permissions stay minimal; untrusted code never runs
  with secrets or a writable cache (#311).
- No condition repeats what the job already guarantees, and logic shared with local
  runs lives in one script (#349, #367).
- A version bump covers every surface in RELEASING.md for that track, and only that track.
- All three Cargo lockfiles agree on the shared core's dependencies (#1).

## Docs and proposals

- Leads with why, short, no repetition, terms defined (#167, #181).
- Points readers to the latest release, not the draft (#181, #269).
- Commands and API names exist in the staged code.
- A changed proposal that is already accepted or final has only its Status line edited (#181).
- A proposal states compatibility and security impact, and does not claim "no risk"
  without support (#183). It does not list SDK implementation work (#183).
- No vendor names in shared fixtures or normative text (#133).

## Do not report

Maintainers have declined these before:

- Hardening against malformed in-memory objects that only trusted host code could
  build, and that no wire input can produce (#252).
- Sanitizing binding names, diagnostic text or other values the host itself supplies (#252).
- Tests that snapshot static configuration or package metadata (#276).
- Conflicts with, or overlap with, unmerged pull requests (#183).
- Listing every normative or SDK change inside a proposal, or demanding alternatives
  when there is only one workable option (#183).
- `ConfigureAwait(false)` in the C# SDK. It is used nowhere today, and the choice for
  the whole SDK is an open question in `docs/bugs/open/`.
- Existing API simplifications in the managed C# runtime, unless this change makes
  them worse (#252).
- Formatting that the pinned formatters handle.

These are defaults, not immunity: report one if you can show untrusted input reaches
it and causes a fail-open, a leak or a crash.
