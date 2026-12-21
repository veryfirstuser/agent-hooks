# Copyright (c) Microsoft. All rights reserved.

"""Tests for how check-agent-framework.py judges a run, and for the release gate."""

import importlib.util
import tempfile
import unittest
from pathlib import Path

MODULE_SPEC = importlib.util.spec_from_file_location(
    "check_agent_framework", Path(__file__).with_name("check-agent-framework.py")
)
assert MODULE_SPEC and MODULE_SPEC.loader
check = importlib.util.module_from_spec(MODULE_SPEC)
MODULE_SPEC.loader.exec_module(check)


class VerdictTest(unittest.TestCase):
    def judge(
        self, tests: int, failures: int = 0, errors: int = 0, skipped: int = 0
    ) -> str | None:
        with tempfile.TemporaryDirectory() as folder:
            report = Path(folder) / "report.xml"
            report.write_text(
                f'<testsuites><testsuite tests="{tests}" failures="{failures}" '
                f'errors="{errors}" skipped="{skipped}"/></testsuites>',
                encoding="utf-8",
            )
            return check.verdict(report)

    def test_the_claimed_vectors_must_pass(self) -> None:
        self.assertIsNone(self.judge(77, skipped=30))

    def test_failures_and_errors_are_problems(self) -> None:
        self.assertIn("1 of 77", self.judge(77, failures=1, skipped=30) or "")
        self.assertIn("44 of 77", self.judge(77, errors=44, skipped=30) or "")

    def test_skipping_or_running_nothing_is_a_problem(self) -> None:
        self.assertIn("0 vectors passed", self.judge(77, skipped=77) or "")
        self.assertIn("0 vectors passed", self.judge(0) or "")


class ReleaseGateTest(unittest.TestCase):
    def test_every_legacy_registry_job_waits_for_the_check(self) -> None:
        workflow = (check.ROOT / ".github/workflows/release.yml").read_text(
            encoding="utf-8"
        )
        for job in ("python", "typescript"):
            body = workflow.split(f"\n  {job}:\n", 1)[1]
            needs = next(
                line for line in body.splitlines() if line.startswith("    needs:")
            )
            self.assertIn("agent-framework", needs, job)


if __name__ == "__main__":
    unittest.main()
