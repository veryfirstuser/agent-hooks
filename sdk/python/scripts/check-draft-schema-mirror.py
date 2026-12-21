# Copyright (c) Microsoft. All rights reserved.

"""Report experimental Python draft schema mirror drift as an advisory.

Run from the repository root; comparison errors still fail. The report goes to the
job summary in GitHub Actions and to standard output anywhere else.
"""

import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

SOURCE = Path("spec/draft/schema/generated")
MIRROR = Path("sdk/python/python/agent_hooks/schema/draft")
DRIFT = "experimental SDK draft schema copies differ from the latest draft"


class ComparisonError(Exception):
    """The folders could not be compared."""

    def __init__(self, output: str, code: int) -> None:
        super().__init__("could not compare the draft schema mirror")
        self.output = output
        self.code = code


def compare() -> str:
    """The difference between the mirror and the draft schemas; empty if there is none."""
    with tempfile.TemporaryDirectory() as temporary:
        draft = Path(temporary) / "draft"
        shutil.copytree(SOURCE, draft)
        if not list(draft.rglob("*.json")):
            raise FileNotFoundError(f"no schema files in {SOURCE}")
        result = subprocess.run(
            ["diff", "-ru", str(MIRROR), str(draft)], stdout=subprocess.PIPE, text=True
        )
    if result.returncode not in (0, 1):
        raise ComparisonError(result.stdout, max(result.returncode, 1))
    return result.stdout


def report(difference: str) -> str:
    """The report in Markdown."""
    title = "## Experimental draft schema mirror\n"
    if not difference:
        return title + "The SDK draft copies match the current draft schemas.\n"
    return (
        title + "The SDK draft copies differ from the current specification draft.\n"
        "Advisory only: update these copies alongside matching SDK "
        "implementation changes.\n"
        f"```diff\n{difference}```\n"
    )


def main() -> int:
    try:
        difference = compare()
    except ComparisonError as error:
        print(error.output, end="")
        print(f"::error::{error}")
        return error.code
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if not summary:
        print(report(difference), end="")
        if difference:
            print(f"warning: {DRIFT}; see the report above")
        return 0
    with Path(summary).open("a", encoding="utf-8") as file:
        file.write(report(difference))
    if difference:
        print(f"::warning::{DRIFT}; see the job summary")
    return 0


if __name__ == "__main__":
    sys.exit(main())
