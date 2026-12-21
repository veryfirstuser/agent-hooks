# ISSUE: The draft leaves it to the host to decide what counts as a skill load

**Date:** 2026-12-21
**Analyzed at:** commit `4be0615`

## Status: Open
## Priority: P2 (proposed, not triaged)
## Component: draft spec, skill-load proposal
## Category: ambiguous requirement

## Summary

**What's wrong:** the draft says a host MUST emit the skill points for every skill load.
It then says that reading a skill's files with a general-purpose tool counts only "when
the host treats it as one". "Treats" is not defined.

**Why it matters:** two hosts can behave differently and both claim conformance. A control
that denies a skill at `pre_skill_load` works on one and does nothing on the other, and
nothing discloses the difference.

## Evidence

- `spec/draft/AGENT-HOOKS-DRAFT.md:229-233` (§3.2) has both statements. The §2 definition
  of a skill load covers any trigger, with no exception.
- `docs/proposals/P-XXX-skill-load-points.md:39` promises control over "any skill load a
  host performs" and does not mention the exception.

**Example:** two hosts list skills to the model, which opens `SKILL.md` with `read_file`.
Host A emits the skill pair. Host B emits only the tool pair.

## Fix options

1. **Use an observable test (recommended).** It is a skill load when the host directs the
   model to that file as the way to load the skill.
2. **Keep the host's choice, but require disclosure.** The host lists its uncovered load
   paths in its conformance claim. Controls would still differ between hosts.

## Done when

- [ ] §2 and §3.2 give one rule that two implementers would read the same way.
- [ ] The proposal states the same rule.
