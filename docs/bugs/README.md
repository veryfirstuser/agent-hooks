# Bugs

One file per bug. The folder shows its state:

| Folder | Holds |
| --- | --- |
| `open/` | Bugs that are not fully fixed |
| `fixed/` | Bugs whose fix is complete |

Report security vulnerabilities privately, as [SECURITY.md](../../SECURITY.md) describes,
not here.

## File a bug

1. Search `open/` and `fixed/` for an existing report.
2. Create `open/ISSUE-<priority>-<area>-<slug>.md`, for example
   `ISSUE-P3-csharp-hardcoded-size-limits.md`. Add the prefix `existing-` if the bug was
   there before the change that led you to it.
3. Include the date, the commit analyzed, `## Status: Open`, priority, component, category,
   summary, evidence, proposed fix and a "Done when" checklist.
4. Say what you reproduced and what you only read.

## Close a bug

In the same change as the fix:

1. Check every "Done when" item is met. If some are not, leave the bug in `open/`.
2. Set `## Status: Fixed` and add a `## Resolution` section: what changed, the commit or PR,
   and the test that proves it.
3. Move it with `git mv docs/bugs/open/<file> docs/bugs/fixed/`, keeping its name. Update
   links to it.
