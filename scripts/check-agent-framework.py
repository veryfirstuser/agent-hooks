#!/usr/bin/env python3
# Copyright (c) Microsoft. All rights reserved.

"""Check that Microsoft Agent Framework works with the Python SDK.

Runs the suite in conformance/claims/maf with the Agent Framework release pinned in its
requirements.txt and an SDK that is not published yet, in a temporary environment. The
release workflow runs it before anything is published. Needs uv.

Usage: python3 scripts/check-agent-framework.py [SDK]

SDK is a wheel or a source folder, by default sdk/python.
"""

import argparse
import os
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SUITE = ROOT / "conformance/claims/maf"
#: Vectors of 0.1 that apply to the claimed surface (REPORT.md). A lower number means that
#: vectors were skipped, which pytest does not report as a failure.
EXPECTED_PASSES = 47


def verdict(report: Path) -> str | None:
    """What is wrong with a finished run, or None. Reads a JUnit XML report."""
    suites = list(ET.parse(report).getroot().iter("testsuite"))
    total, failures, errors, skipped = (
        sum(int(suite.get(name, "0")) for suite in suites)
        for name in ("tests", "failures", "errors", "skipped")
    )
    passed = total - failures - errors - skipped
    if failures or errors:
        return f"{failures + errors} of {total} vectors failed"
    if passed != EXPECTED_PASSES:
        return (
            f"{passed} vectors passed, expected {EXPECTED_PASSES} ({skipped} skipped)"
        )
    return None


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("sdk", nargs="?", type=Path, default=ROOT / "sdk/python")
    sdk = parser.parse_args().sdk.resolve()
    if not sdk.exists():
        parser.error(f"{sdk} does not exist")
    with tempfile.TemporaryDirectory() as temporary:
        venv = Path(temporary) / "venv"
        report = Path(temporary) / "report.xml"
        python = venv / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
        # Not whichever Python uv finds first: the result must not depend on that.
        subprocess.run(
            ["uv", "venv", "--quiet", "--python", sys.executable, str(venv)], check=True
        )
        subprocess.run(
            ["uv", "pip", "install", "--quiet", "--python", str(python)]
            + ["-r", str(SUITE / "requirements.txt"), str(sdk)],
            check=True,
        )
        run = subprocess.run(
            [
                str(python),
                "-m",
                "pytest",
                "test_conformance.py",
                "-q",
                "-p",
                "no:cacheprovider",
            ]
            + [
                "--agent-hooks-harness=harness:AgentFrameworkHarness",
                f"--junitxml={report}",
            ],
            cwd=SUITE,
        )
        if not report.exists():
            problem: str | None = (
                f"the suite did not run (pytest exit {run.returncode})"
            )
        else:
            problem = verdict(report)
    if problem:
        print(f"::error::Agent Framework does not work with this SDK: {problem}")
        return 1
    print(f"Agent Framework works with this SDK: {EXPECTED_PASSES} vectors passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
