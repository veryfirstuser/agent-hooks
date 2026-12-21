# ISSUE: The unreleased Python SDK breaks Microsoft Agent Framework

**Date:** 2026-12-21
**Analyzed at:** commit `7c15873`

## Status: Fixed
## Priority: P2 (proposed, not triaged)
## Component: Python SDK, `conformance/claims/maf`
## Category: compatibility, failing conformance suite

## Summary

**What's wrong:** every test in the Agent Framework conformance suite errors against the
Python SDK in this repository (`0.1.0b4`, not on PyPI yet). The SDK now requires `spec`.
Neither our harness nor Agent Framework passes it.

**Why it matters:** publishing `0.1.0b4` as it is would break Agent Framework users who
upgrade. CI does not run this suite, so nothing warns us.

**What is not affected:** the published `0.1.0b1`, `b2` and `b3`.

## Evidence

Reproduced with Python 3.12 on macOS, using `conformance/claims/maf` and the vectors in
each SDK package:

| SDK | Agent Framework | Result |
| --- | --- | --- |
| `0.1.0b1`, `b2`, `b3` from PyPI | 1.29.0 (latest) | 47 passed, the rest skipped |
| `0.1.0b4`, built from this repository | 1.29.0, and the claimed commit `4b1afd9052` | 77 errors |

There are two separate causes:

1. **Our harness.** `AgentFrameworkHarness` in `conformance/claims/maf/harness.py` has no
   `spec` attribute, so the runner refuses it. It also builds `InterceptionEmitter` and
   `AgentContextBuilder` without `spec` (lines 241 and 263).
2. **Agent Framework.** `agent_framework/_agent_hooks.py` (1.29.0, lines 1075 and 1095)
   builds both without `spec`. With the attribute added to a copy of our harness, 47 tests
   still fail: 44 with a `TypeError` inside the run, 3 from the harness emitter.

The break is deliberate: `CHANGELOG.md` lists it as "Breaking SDK API change". The effect on
Agent Framework is not recorded. The claimed commit accepts `agent-hooks-sdk>=0.1.0a4,<0.2`,
a range that includes `0.1.0b4`. Release 1.29.0 declares no `agent-hooks` extra, so it sets no limit.

## Progress

On 2026-12-21, in this repository:

- **Our harness is fixed.** It passes `spec` in all three places.
- **The release is gated.** `scripts/check-agent-framework.py` runs the suite with the pinned
  Agent Framework release. The release workflow runs it on the built wheel and publishes no
  Python or TypeScript package if it fails. `RELEASING.md` has the same step.
- **The rest is Agent Framework's change.** Against 1.29.0 the suite still has 44 errors. With
  `spec="agent-hooks/0.1"` added to the two calls in a scratch copy of 1.29.0, 47 vectors pass
  and none fail.

## Proposed fix

1. Before publishing, agree with Agent Framework on a release that passes
   `spec="agent-hooks/0.1"`, or on an upper version limit.
2. Add `spec` to our harness in all three places.
3. Run this suite before each Python release.

## Done when

- [x] The suite passes with the SDK in this repository and a named Agent Framework release.
- [x] `REPORT.md` and `conformance/CLAIMS.md` name the versions that were tested.
- [x] The Python release steps include this suite.

## Resolution

Fixed on 2026-12-21. The Python SDK has a deprecation period, so Agent Framework 1.29.0 works
without a change on its side.

- **A missing version means 0.1**, with a `DeprecationWarning`; a later release will require
  one. This covers everything that took no version in `0.1.0b3`: `AgentContextBuilder`,
  `InterceptionEmitter`, `DeclarationBuilder`, `HostDeclaration.builder`,
  `InterceptorResponse.parse`, the `SPEC_VERSION` constant, conformance harnesses and `1.0`
  declaration documents. A wrong version, `None` included, is still refused.
- **The release is gated** by `scripts/check-agent-framework.py`, as described under Progress.
- **Proof:** the suite passes with the published 1.29.0 (47 passed, 30 skipped, 0 failed), and
  `sdk/python/tests/test_missing_spec.py` covers each entry point.

**Not covered:** `DECLARATION_VERSION` is now `1.1`. Code that writes that constant into a
document without `spec` is still refused, because 0.1 does not define `1.1`.

**Before the deprecation period ends,** Agent Framework must pass `spec` when the installed SDK
accepts it. `0.1.0b3` does not.
