# ISSUE: Some draft text still describes eight points or six payloads

**Date:** 2026-12-21
**Analyzed at:** commit `4be0615`

## Status: Open
## Priority: P3 (proposed, not triaged)
## Component: draft spec, conformance docs, knowledge pages
## Category: documentation

## Summary

**What's wrong:** the skill-load change added two points, but five places still describe the
draft as it was.

**Why it matters:** the `HARNESS.md` one misleads implementers. A harness that declares
`skill_loads` and follows it gets a surface without the skill points, which §7.7.4 forbids.

## Evidence

| Place | Says | Should say |
| --- | --- | --- |
| `conformance/HARNESS.md:373-376` | The default surface adds the model and tool points | Also the skill points, under the draft, if `skill_loads` is declared |
| `spec/draft/AGENT-HOOKS-DRAFT.md:796` | "only the six whole-member payloads" | Eight |
| `conformance/draft/vectors/AH-CTK-001-basic-loop.json:3` | "All eight interception points fire" | Every lifecycle, model and tool point fires |
| `conformance/draft/vectors/AH-CTK-161-*.json:3` | "at every interception point" | The same: it does not cover the skill points |
| `docs/knowledge/versions-and-releases.md:17-18` | The draft matches 0.8 apart from header, wire string and paths | The draft also adds the two skill points |

Older and related: `conformance/HARNESS.md:223` says `host_declaration` gates "forty
vectors"; the review counted 45. Prefer wording without a count.

Text about the released 0.8 spec correctly says eight and must not change.

## Done when

- [ ] Each place above is corrected, in the draft copies only.
