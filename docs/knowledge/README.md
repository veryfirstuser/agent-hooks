# Knowledge base

Orientation for people and coding agents new to this repository. These pages
summarize and link; the spec and the root documents stay authoritative.
Compiled 2026-12-21 at commit `79aa6d9` from the root Markdown files and
checked against the code.

| Page | Read it when |
| --- | --- |
| [concepts.md](concepts.md) | You need the contract's vocabulary and rules |
| [codebase.md](codebase.md) | You are finding or changing code, schemas or vectors |
| [versions-and-releases.md](versions-and-releases.md) | You touch versions, spec folders or release files |
| [known-doc-drift.md](known-doc-drift.md) | A document and the code disagree |

## Where the authoritative answer lives

| Question | Source |
| --- | --- |
| What must a host or interceptor do? | [Spec 0.8](../../spec/0.8/AGENT-HOOKS-0.8.md), [draft](../../spec/draft/AGENT-HOOKS-DRAFT.md) |
| How do I integrate a host? | [IMPLEMENTING.md](../IMPLEMENTING.md), [HARNESS.md](../../conformance/HARNESS.md) |
| How do I run it in production? | [PRODUCTION.md](../PRODUCTION.md), [OPERATIONS.md](../OPERATIONS.md) |
| What is trusted, what is a threat? | [SECURITY.md](../../SECURITY.md), [THREAT-MODEL.md](../THREAT-MODEL.md) |
| How do I contribute? | [CONTRIBUTING.md](../../CONTRIBUTING.md) |
| Does my change need a proposal? | [proposals/README.md](../proposals/README.md) |
| Who decides? | [GOVERNANCE.md](../../GOVERNANCE.md), `.github/CODEOWNERS` |
| How are versions numbered and released? | [VERSIONING.md](../../VERSIONING.md), [RELEASING.md](../../RELEASING.md) |
| Why is the design this way? | [Proposals](../proposals/), [CHANGELOG.md](../../CHANGELOG.md) |

## Governance in brief

- One maintainer holds decision authority; a second code owner reviews. Names are
  in [GOVERNANCE.md](../../GOVERNANCE.md).
- `main` requires a PR, passing required checks and one code-owner approval. The
  maintainer can bypass review but not the checks.
- Contract-level changes need a written proposal numbered by its PR (`P-<PR>`).
  Once the repository is public, these stay open at least 7 days, except security
  fixes.
- Vulnerabilities go through private GitHub security advisories, never issues.
