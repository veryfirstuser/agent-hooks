# ISSUE: The draft leaves it to the host to decide what counts as a skill load

**Date:** 2026-12-21
**Analyzed at:** commit `4be0615`

## Status: Fixed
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
- `docs/proposals/skill-load-interception-points.md` (Goals) promised control over "any skill load a
  host performs" and does not mention the exception.

**Example:** two hosts list skills to the model, which opens `SKILL.md` with `read_file`.
Host A emits the skill pair. Host B emits only the tool pair.

## Fix options

1. **Use an observable test (recommended).** It is a skill load when the host directs the
   model to that file as the way to load the skill.
2. **Keep the host's choice, but require disclosure.** The host lists its uncovered load
   paths in its conformance claim. Controls would still differ between hosts.

## Done when

- [x] §2 and §3.2 give one rule that two implementers would read the same way.
- [x] The proposal states the same rule.

## Resolution

Fixed on 2026-12-21 (not yet committed), with option 1.

- §3.2 defines a load path. A file that the host directs the model to read in order to load
  a skill is one, so each read of it is a skill load, even with a general-purpose tool. Any
  other file read is not. §2 refers to this rule.
- A host that cannot recognize loads on one of its load paths MUST NOT declare `skill_loads`.
- The proposal states the same rule and no longer lists it as an open question.

In the example above, both hosts must now emit the skill pair.

No test applies. The kit cannot see a load path that a host fails to report (§1.4).
