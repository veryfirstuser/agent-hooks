#!/usr/bin/env python3
# Copyright (c) Microsoft. All rights reserved.

"""Mechanical checks on the staged changes. Read-only for the repository.

Everything is judged on the index, so partly staged files are handled
correctly. The repository's own checks run on a temporary export of the
index, never in the working tree.

Exit status: 0 no errors, 1 errors found, 2 could not run.
"""

from __future__ import annotations

import json
import re
import subprocess
import sys
import tempfile
import types
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

GUARD = "scripts/check-released-specs-immutable.py"
LOCKS = [f"sdk/{sdk}/Cargo.lock" for sdk in ("rust", "python", "typescript")]
# (outputs, sources that can change them, how to regenerate)
GENERATED = [
    (
        ("spec/draft/schema/generated/",),
        ("spec/draft/schema/src/", "spec/draft/main.tsp", "spec/draft/tspconfig.yaml"),
        "pnpm generate",
    ),
    (
        ("conformance/draft/schema/generated/",),
        ("conformance/draft/schema/src/", "conformance/draft/main.tsp", "spec/draft/schema/src/"),
        "pnpm generate",
    ),
    (
        ("sdk/csharp/src/AgentHooks/Generated/",),
        ("emitters/csharp/", "sdk/csharp/Directory.Build.props", "sdk/csharp/scripts/"),
        "pnpm generate",
    ),
    (
        ("sdk/rust/core/src/v08/generated/",),
        ("emitters/rust/", "sdk/rust/Cargo.toml", "sdk/rust/scripts/"),
        "pnpm generate",
    ),
    (
        ("spec/draft/REFERENCE.md",),
        ("spec/draft/schema/src/", "spec/scripts/reference.tsp", "emitters/reference-docs/"),
        "pnpm run generate:reference",
    ),
    (
        ("sdk/typescript/binding.js", "sdk/typescript/binding.d.ts"),
        ("sdk/typescript/src/native.rs", "sdk/typescript/package.json", "pnpm-lock.yaml", "sdk/typescript/Cargo"),
        "pnpm run build:native in sdk/typescript",
    ),
]
RUNTIMES = {
    "Rust default": r"sdk/rust/core/src/(?!v08/)",
    "Rust v08": r"sdk/rust/core/src/v08/(?!generated/)",
    "C#": r"sdk/csharp/src/AgentHooks/(?!Generated/)",
    "Python": r"sdk/python/(python/agent_hooks/[^/]+\.py$|src/)",
    "TypeScript": r"sdk/typescript/src/",
    "Go": r"sdk/go/agenthooks/(?!.*_test\.go$)",
}
SETTLED = ("Accepted", "Final", "Decided", "Superseded", "Rejected")

counts = {"ERROR": 0, "WARN": 0, "NOTE": 0}


def say(level: str, message: str) -> None:
    counts[level] += 1
    print(f"{level}: {message}")


def git(*args: str, check: bool = True) -> str:
    done = subprocess.run(["git", *args], capture_output=True, check=False)
    if check and done.returncode:
        raise RuntimeError(f"git {args[0]}: {done.stderr.decode(errors='replace').strip()}")
    return done.stdout.decode("utf-8", errors="replace")


def staged() -> list[tuple[str, str, str]]:
    """(status, index mode, path); renames show as a delete and an add."""
    fields = git("diff", "--cached", "--raw", "-z", "--no-renames").split("\0")
    out = []
    for i in range(0, len(fields) - 1, 2):
        _, mode, _, _, status = fields[i].lstrip(":").split(" ")
        out.append((status, mode, fields[i + 1]))
    return out


def base_revision() -> str:
    for ref in ("upstream/main", "origin/main", "main", "HEAD"):
        if git("rev-parse", "--verify", "--quiet", f"{ref}^{{commit}}", check=False).strip():
            return ref
    raise RuntimeError("the repository has no commits")


def check_immutable(changes: list[tuple[str, str, str]]) -> None:
    # The committed guard decides, so a staged edit cannot relax it.
    guard = types.ModuleType("guard")
    exec(compile(git("show", f"HEAD:{GUARD}"), GUARD, "exec"), guard.__dict__)
    released = guard.released_folders(base_revision())
    for status, mode, path in changes:
        reason = guard.violation(status, mode, path, released)
        if reason:
            say("ERROR", f"{path}: {reason}")


def check_whitespace() -> None:
    for line in git("diff", "--cached", "--check", check=False).splitlines():
        if re.match(r"^[^+\-\s].*:\d+: ", line):
            say("ERROR" if "conflict marker" in line else "WARN", line)


def run_repo_checks(changes: list[tuple[str, str, str]]) -> None:
    with tempfile.TemporaryDirectory(prefix="agent-hooks-review-") as tmp:
        git("checkout-index", "--all", f"--prefix={tmp}/")
        root = Path(tmp)
        files = [str(root / p) for s, m, p in changes if s != "D" and m.startswith("100")]
        jobs = {"check-version-consistency.py": [], "check-spec-versions.py": []}
        if files:
            jobs["check-file-headers.py"] = files

        def run(job: tuple[str, list[str]]):
            name, args = job
            return name, subprocess.run(
                [sys.executable, str(root / "scripts" / name), *args],
                cwd=root,
                capture_output=True,
                text=True,
                check=False,
            )

        with ThreadPoolExecutor() as pool:
            for name, done in pool.map(run, jobs.items()):
                if done.returncode:
                    detail = (done.stderr + done.stdout).replace(f"{tmp}/", "").strip()
                    say("ERROR", f"{name} fails on the staged tree:\n    " + detail.replace("\n", "\n    "))


def check_generated(paths: list[str]) -> None:
    for outputs, sources, command in GENERATED:
        out = [p for p in paths if p.startswith(outputs)]
        src = [p for p in paths if p.startswith(sources) and not p.endswith(".md")]
        if out and not src:
            say("WARN", f"{out[0]} ({len(out)} file(s)): generated output staged without a source change; hand edit?")
        elif src and not out:
            say("NOTE", f"{src[0]} staged but {outputs[0]} is not; confirm `{command}` produces no change")


def check_proposals(changes: list[tuple[str, str, str]]) -> None:
    for status, _, path in changes:
        if status != "M" or not re.match(r"docs/proposals/P-\d+.*\.md$", path):
            continue
        found = re.search(r"\*\*Status:\*\*\W*(\w+)", git("show", f"HEAD:{path}"))
        if not found or found[1] not in SETTLED:
            continue
        diff = git("diff", "--cached", "-U0", "--", path).splitlines()
        hunk = next((i for i, line in enumerate(diff) if line.startswith("@@")), len(diff))
        body = [d for d in diff[hunk:] if d[:1] in "+-" and d[1:].strip() and "**Status:**" not in d]
        if body:
            say("WARN", f"{path}: proposal is {found[1]}, but {len(body)} line(s) besides Status changed")


def check_vectors(changes: list[tuple[str, str, str]]) -> None:
    for status, _, path in changes:
        if status == "D" or not re.match(r"conformance/draft/vectors/[^/]+\.json$", path):
            continue
        try:
            vector = json.loads(git("show", f":{path}"))
        except ValueError as error:
            say("ERROR", f"{path}: not valid JSON ({error})")
            continue
        if vector.get("introduced_in") != "draft":
            say("ERROR", f'{path}: introduced_in must be "draft"')
        text = json.dumps(vector.get("expect", {}))
        if '"blocked"' in text and "verdict.reason" not in text:
            say("WARN", f"{path}: expects a block but asserts no verdict.reason; could it pass for the wrong reason?")


def added_lines() -> list[tuple[str, int, str]]:
    """(path, staged line number, text) for every added line."""
    diff = git("-c", "core.quotePath=false", "diff", "--cached", "-U0", "--no-color",
               "--no-ext-diff", "--no-renames", "--src-prefix=a/", "--dst-prefix=b/")  # fmt: skip
    out, path, number, in_hunk = [], "", 0, False
    for line in diff.split("\n"):
        if line.startswith("diff --git "):
            in_hunk = False
        elif line.startswith("@@"):
            number, in_hunk = int(re.search(r"\+(\d+)", line)[1]), True
        elif not in_hunk and line.startswith("+++ b/"):
            path = line[6:].rstrip("\t")
        elif in_hunk and line.startswith("+"):
            out.append((path, number, line[1:]))
            number += 1
    return out


def check_patterns() -> None:
    """Conventions the committed code follows, checked on added lines only."""
    test_starts: dict[str, int] = {}
    for path, number, text in added_lines():
        code = text.strip()
        problem = None
        if re.match(r"sdk/rust/core/src/(?!.*ctk).*\.rs$", path) and ".unwrap()" in code and code[:2] != "//":
            if path not in test_starts:
                lines = git("show", f":{path}").splitlines()
                test_starts[path] = next((i for i, x in enumerate(lines, 1) if x.startswith("#[cfg(test)]")), 1 << 30)
            if number < test_starts[path]:
                problem = "`.unwrap()` in core code; return an error, or use `expect` with the reason it cannot fail"
        elif re.match(r"sdk/csharp/src/AgentHooks/(?!Generated/).*\.cs$", path):
            if re.search(r"[!=]= null\b", code) and code[:2] != "//":
                problem = "use `is null` or `is not null`"
        elif re.match(r"sdk/python/python/agent_hooks/.*\.py$", path):
            if re.match(r"@dataclass\b", code) and not (code.endswith("(") or "slots=True" in code):
                problem = "dataclass without `slots=True`"
            elif re.search(r"noqa: BLE001\W*$", code):
                problem = "say why this broad `except` is safe after `noqa: BLE001`"
        if problem:
            say("WARN", f"{path}:{number}: {problem}")


def check_bugs(changes: list[tuple[str, str, str]]) -> None:
    for status, _, path in changes:
        match = re.match(r"docs/bugs/(open|fixed)/(?!README).+\.md$", path)
        if status == "D" or not match:
            continue
        found = re.search(r"^## Status:\s*(\w+)", git("show", f":{path}"), re.MULTILINE)
        if not found or found[1].lower() != match[1]:
            say("ERROR", f"{path}: Status is {found[1] if found else 'missing'}, but the folder is {match[1]}/")


def check_leads(changes: list[tuple[str, str, str]]) -> None:
    paths = [p for _, _, p in changes]
    locks = [p for p in LOCKS if p in paths]
    if locks and len(locks) < len(LOCKS):
        say("NOTE", f"only {', '.join(locks)} staged; the three Cargo lockfiles share the core crate")
    for status, _, path in changes:
        if status == "A" and (path.endswith(".mts") or re.match(r"(spec/scripts|emitters)/.*\.py$", path)):
            say("WARN", f"{path}: new spec and emitter tooling should be .ts")
    touched = [name for name, pattern in RUNTIMES.items() if any(re.match(pattern, p) for p in paths)]
    if touched:
        rest = [name for name in RUNTIMES if name not in touched]
        advice = f"; compare behavior in {', '.join(rest)}" if rest else ""
        say("NOTE", f"runtime code changed in {', '.join(touched)}{advice}")
    if (touched or any(p.startswith("spec/draft/") for p in paths)) and "CHANGELOG.md" not in paths:
        say("NOTE", "CHANGELOG.md is not staged; is any of this user-visible?")
    unstaged = set(git("diff", "--name-only", "-z").split("\0"))
    for path in paths:
        if path in unstaged:
            say("NOTE", f"{path}: also has unstaged changes; read it with `git show :{path}`")


def main() -> int:
    try:
        top = git("rev-parse", "--show-toplevel").strip()
        if Path(top).resolve() != Path.cwd().resolve():
            print(f"Run this from the repository root: {top}", file=sys.stderr)
            return 2
        if git("ls-files", "--unmerged").strip():
            print("The index has unresolved merge conflicts.", file=sys.stderr)
            return 2
        changes = staged()
        if not changes:
            print("Nothing is staged.")
            return 0
        print(f"{len(changes)} staged file(s), compared with HEAD\n")
        check_immutable(changes)
        check_whitespace()
        run_repo_checks(changes)
        check_generated([p for _, _, p in changes])
        check_proposals(changes)
        check_vectors(changes)
        check_patterns()
        check_bugs(changes)
        check_leads(changes)
    except (RuntimeError, OSError) as error:
        print(f"precheck could not run: {error}", file=sys.stderr)
        return 2
    print(f"\n{counts['ERROR']} error(s), {counts['WARN']} warning(s), {counts['NOTE']} note(s)")
    return 1 if counts["ERROR"] else 0


if __name__ == "__main__":
    sys.exit(main())
