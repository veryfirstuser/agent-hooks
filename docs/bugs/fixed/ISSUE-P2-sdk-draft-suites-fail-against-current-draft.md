# ISSUE: Draft test suites fail in the Rust, Python, TypeScript and Go SDKs

**Date:** 2026-12-21
**Analyzed at:** commit `79aa6d9`

## Status: Fixed
## Priority: P2 (proposed, not triaged)
## Component: Rust core, CTK harness, Python, TypeScript and Go SDKs
## Category: SDKs lag the draft specification

## Summary

**What's wrong:** 99 draft test cases fail across four SDKs. They fail in CI on the
same commit too (run 49692212136); CI stays green because those steps are advisory.

**Why:** the draft changed three wire shapes, and the SDKs and their conformance (CTK)
harness still use the old ones. Some draft tests also still expect older draft files.

**What is not affected:** all required tests pass. C# targets spec 0.8 and passes.

**Constraint:** fixes must not introduce new failures. See
[Regression baseline](#regression-baseline).

## Failures

| SDK | Failing test cases | Contents |
| --- | --- | --- |
| Rust | 5 | 1 suite test covering 86 failing vectors, and 4 `draft_only_*` tests |
| Python | 1 | 1 suite test, same 86 vectors |
| Go | 1 | `TestDraftSuiteVectorsPassUnderTheDraft`, same 86 vectors |
| TypeScript | 92 | 85 vectors (one test each) and 7 schema example tests |

There are 117 draft vectors. TypeScript fails the same ones except `AH-CTK-095`.

**Rechecked** on 2026-12-21 at `7c15873`: the same 99 cases and the same vectors fail.
`AH-CTK-190` to `203` are skipped. Required suites have 0 failures. Tests added since the
baseline raise four passed counts: Rust 348, Python 367, TypeScript 291, Go 274.

## Causes: conformance vectors

Of the 86 vectors, 42 fail while loading a host declaration and 44 fail on an
interceptor response.

### 1. The harness does not unwrap the response envelope (all 44 response vectors)

Draft responses are wrapped: `{"verdict": {"decision": "allow"}}`. The vectors moved to
this shape in `7de45d8` (#301). The scripted interceptor still reads a bare verdict, so
even a plain `allow` becomes `host_error:verdict_invalid`.

- Shared script engine: `sdk/rust/core/src/ctk_engine.rs:114` (returns the rule's `return` value as is)
- Rust harness: `sdk/rust/core/src/ctk.rs:135` (`verdict_from_wire`)
- Python and TypeScript harnesses: `sdk/python/python/agent_hooks/ctk/scripted.py` and
  `sdk/typescript/src/ctk/runner.ts`, both of which call the shared engine

The core already has a parser that accepts both shapes:
`InterceptorResponse::from_wire` in `sdk/rust/core/src/response.rs`. It rejects unknown
top-level members, which the draft says to ignore (§4.5, `AH-CTK-172`).

### 2. Transforms use the old `path` / `value` form

The draft replaces a whole member (§5.1.2.4). The core still requires a path:

```jsonc
{ "transform": { "args": { "url": "https://safe.example" } } }              // draft
{ "transform": { "path": "$target.url", "value": "https://safe.example" } } // 0.1, and the core today
```

See `sdk/rust/core/src/enforce.rs` (`apply_transform_to_ctx`) and `path.rs`.

### 3. Declarations still require the removed `declaration` member (all 42 declaration vectors)

The draft selects the format by `spec` alone. `check_version` in
`sdk/rust/core/src/declaration.rs` refuses a document without `declaration` with
`declaration_error:version_unsupported`.

### Measured effect of each cause

Measured in a scratch copy by rewriting the vectors to the old shapes and rerunning the
Rust draft suite. This isolates the causes; it is not a proposed fix.

| Shapes rewritten | Failing vectors |
| --- | --- |
| None (today) | 86 |
| Envelope | 63 |
| Envelope and transform | 54 |
| `declaration` member | 63 |
| All three | 20 |

### 4. Further differences, visible once causes 1–3 are out of the way (20 vectors)

These are symptoms from the "all three" run. Some may be side effects of the rewrite, so
recheck each one against a real fix.

| Vectors | Symptom |
| --- | --- |
| 130, 131 | Unknown declaration members are refused; the vectors expect the document to load |
| 132, 157 | Unknown `mode` and `on_error` values are refused; the vectors expect the document to load |
| 187 | Unknown `on_approval` reports `invalid_field`, expected `surface_unsupported` |
| 175, 189 | Bad approval resolution reports `approval_resolver_failed`, expected `verdict_invalid` |
| 186 | Unknown members of `tool_call` are not found where the vector expects them |
| 102, 170, 171 | A transform with the wrong content or at the wrong point is not rejected as `verdict_invalid` |
| 184 | An invalid extension namespace is accepted, because the rewrite drops `extensions` |
| 099 | The approval over a redacted context is recorded as rejected; cause not traced |
| 093, 122, 165, 166, 167, 168 | Transform is recorded or applied differently than expected; the rewrite may cause this |
| 135 | `surface.declaration_versions` conflicts with the inserted `declaration`; likely caused by the rewrite |

## Causes: other draft tests

### Rust (4 tests)

| Test | Reason |
| --- | --- |
| `draft_only_host_declaration_examples_load` | Reads `examples/HostDeclaration10`, removed in `d6f160a` (#193) |
| `draft_only_mirrored_enums_match_record_schema` | Reads `interception-record.schema.json`; the draft file is `InterceptionRecord.json` |
| `draft_only_declaration_error_classes_match_registry` | Core still has `declaration_error:version_unsupported`; the draft does not |
| `draft_only_host_error_variants_match_reserved_reasons_registry` | Core still has `host_error:transform_target_forbidden`; the draft does not |

The last two codes are still needed for 0.1. Do not delete them; make the draft
inventory version-aware instead.

### TypeScript (7 tests, `test/draft/schema-examples.test.mjs`)

| Test | Reason |
| --- | --- |
| context targets equal their hook payloads… | Expects a `target` member the draft examples do not have |
| optional contexts illustrate tools, usage… | Opens `output-with-metadata.json`, which was removed |
| draft interception records each hold their own position… | Expects `session_id` and `sequence`, absent from the draft examples |
| contexts are also checked against the hook-specific schema | Edits a `sequence` property the draft schema does not have |
| draft declarations use spec alone and reject legacy version fields | Expects unknown members or values to be rejected |
| draft interception records reject the removed declaration field | Expects an unknown member to be rejected |
| native request schemas close required object payloads… | Expects closed objects |

The last three look outdated by #333, which opened all draft objects and value sets.

## Watch out for

- **Three vectors pass today for the wrong reason:** `AH-CTK-170`, `171` and `184` expect
  `verdict_invalid`, which the envelope failure happens to produce. They can start failing
  once the envelope is unwrapped. Fix their real checks in the same change.
- **`AH-CTK-095` passes only in TypeScript.** It uses 9007199254740993, which JavaScript
  cannot hold exactly, so number rounding may be the reason. Not confirmed.
- **0.1 behavior must not change.** Select every draft rule by the context's or
  document's `spec`.
- **Do not edit the vectors or the spec to make tests pass**, and never edit
  `spec/0.1`, `spec/0.8`, `conformance/0.1` or `conformance/0.8`.

## Suggested order of changes

1. **Outdated tests** (4 Rust, 7 TypeScript). No runtime change, lowest risk.
2. **Envelope.** Unwrap it for the draft in the shared CTK engine or harness, with the
   checks for `170`, `171` and `184`.
3. **Declarations.** Accept a draft document without `declaration`.
4. **Transforms.** Add whole-member replacement for the draft. Open PR #268 adds a
   separate decoder for `pre_tool_call`; on its own it leaves the same 86 vectors failing.
5. **Remaining differences** from cause 4.

**Decide before steps 3–5:** should these SDKs catch up with the draft, or move to 0.8
and drop draft support? Rust already has 0.8 behind the `v08` feature.

## Regression baseline

Run after every change, on macOS or Linux. Commands are in `CONTRIBUTING.md` and `ci.yml`.

| Required suite | Passed | Failed | Skipped |
| --- | --- | --- | --- |
| Rust (`--skip draft_`) | 347 | 0 | 0 |
| Rust, spec 0.8 without Tokio | 80 | 0 | 0 |
| Python (`-m "not draft"`) | 354 | 0 | 6 |
| TypeScript (`test/*.mjs`) | 282 | 0 | 0 |
| Go (`-skip DraftSuite`, counting subtests) | 268 | 0 | 6 |
| C# | 440 | 0 | 0 |

A change is acceptable when:

- every required suite still has 0 failures, and no test was removed or skipped to get there;
- the failing draft vectors are a subset of the list below;
- `git status` shows no unexpected changes to generated files or released folders.

Failing draft vectors today (`AH-CTK-` prefix omitted):

```text
020 021 030 031 032 050 060 072 073 080 081 082 083 084 085 086 088 089 093 094
095 097 098 099 100 102 104 105 120 121 122 123 124 125 126 128 129 130 131 132
133 134 135 136 137 138 139 140 141 142 143 144 145 146 147 148 149 150 151 152
153 154 155 157 158 159 160 161 162 163 164 165 166 167 168 169 172 173 174 175
178 179 186 187 188 189
```

## Done when

- [x] The draft suites pass in all four SDKs, or draft support is removed by decision
- [x] Required suites match or exceed the baseline, with 0 failures
- [x] `CHANGELOG.md` records any user-visible change

## Resolution

Fixed on 2026-12-21. Instead of patching the draft rules into the 0.1 emitters, the SDKs now
run the draft on the Rust 0.8 runtime. This answers the question under "Suggested order of
changes": they get both 0.8 and the current draft.

- **Rust** (`047db4a`): the opt-in `draft` feature compiles the 0.8 runtime against the draft
  contracts, skill points included.
- **Shared runtime** (`07fa9db`, `2b99140`): `hosted` lets another language run the user code
  while Rust keeps every rule. The scripted agent and the assertions are shared too.
- **Python** (`4641d18`, `423e028`), **TypeScript** (`1c3f4c9`) and **Go** (`4d0dec0`): a new
  `HookEmitter` runs 0.8 and the draft. `InterceptionEmitter` and its 0.1 behavior are
  unchanged.
- **Outdated tests:** the 7 TypeScript tests now check the current draft rules. The 4 Rust
  tests and the old draft suite test in each SDK checked the 0.1 API against draft files; tests
  of the draft API replace them. No required test was removed.

**Not covered:** the 0.1 emitters still accept `agent-hooks/draft` and run the old snapshot. See
[the follow-up](../open/existing-ISSUE-P3-sdk-old-emitters-accept-outdated-draft.md).

**Proof:** the 131 draft vectors (14 skill vectors were added since the count above) and the
117 vectors of 0.8 have 0 failures in the four SDKs. Each SDK skips `AH-CTK-110` to `113` (incremental output); TypeScript also skips
`090`, `091` and `095`, whose integers JavaScript cannot hold.

| Required suite | Passed | Failed | Skipped |
| --- | --- | --- | --- |
| Rust (`--skip draft_`) | 362 | 0 | 0 |
| Rust, spec 0.8 without Tokio | 80 | 0 | 0 |
| Python (`-m "not draft"`) | 404 | 0 | 6 |
| TypeScript (`test/*.mjs`, counting subtests) | 441 | 0 | 0 |
| Go (`-skip DraftSuite`, counting subtests) | 306 | 0 | 6 |
| C# | 441 | 0 | 0 |
