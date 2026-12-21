# Copyright (c) Microsoft. All rights reserved.

"""Tests for sdk/python/scripts/check-draft-schema-mirror.py."""

import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = (
    Path(__file__).resolve().parents[1]
    / "sdk/python/scripts/check-draft-schema-mirror.py"
)


class DraftSchemaMirrorTest(unittest.TestCase):
    def setUp(self) -> None:
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.draft = self.root / "spec/draft/schema/generated"
        self.mirror = self.root / "sdk/python/python/agent_hooks/schema/draft"
        for folder in (self.draft, self.mirror):
            folder.mkdir(parents=True)
            (folder / "Verdict.json").write_text(
                '{"title": "same"}\n', encoding="utf-8"
            )

    def run_script(self, summary: str | None) -> subprocess.CompletedProcess[str]:
        env = {k: v for k, v in os.environ.items() if k != "GITHUB_STEP_SUMMARY"}
        if summary is not None:
            env["GITHUB_STEP_SUMMARY"] = summary
        return subprocess.run(
            [sys.executable, str(SCRIPT)],
            cwd=self.root,
            env=env,
            capture_output=True,
            text=True,
        )

    def drift(self) -> None:
        (self.draft / "Verdict.json").write_text(
            '{"title": "changed"}\n', encoding="utf-8"
        )

    def test_drift_is_printed_outside_actions(self) -> None:
        self.drift()
        # Some shells and runners set the variable to nothing.
        for summary in (None, ""):
            with self.subTest(summary=summary):
                result = self.run_script(summary)
                self.assertEqual((result.returncode, result.stderr), (0, ""))
                self.assertIn('+{"title": "changed"}', result.stdout)
                self.assertIn(
                    "warning: experimental SDK draft schema copies", result.stdout
                )
                self.assertNotIn("job summary", result.stdout)

    def test_drift_goes_to_the_job_summary_in_actions(self) -> None:
        self.drift()
        summary = self.root / "summary.md"
        summary.write_text("earlier step\n", encoding="utf-8")
        result = self.run_script(str(summary))
        self.assertEqual((result.returncode, result.stderr), (0, ""))
        self.assertEqual(
            result.stdout,
            "::warning::experimental SDK draft schema copies differ from the latest draft; "
            "see the job summary\n",
        )
        text = summary.read_text(encoding="utf-8")
        self.assertTrue(
            text.startswith("earlier step\n## Experimental draft schema mirror\n")
        )
        self.assertIn('+{"title": "changed"}', text)

    def test_matching_copies_give_no_warning(self) -> None:
        summary = self.root / "summary.md"
        for target in (None, str(summary)):
            with self.subTest(target=target):
                result = self.run_script(target)
                self.assertEqual(result.returncode, 0)
                self.assertNotIn("warning", result.stdout)
        self.assertIn(
            "match the current draft schemas", summary.read_text(encoding="utf-8")
        )

    def test_a_failed_comparison_fails(self) -> None:
        (self.mirror / "Verdict.json").unlink()
        self.mirror.rmdir()
        result = self.run_script(None)
        self.assertGreater(result.returncode, 1)
        self.assertIn("::error::could not compare", result.stdout)

    def test_missing_schemas_fail(self) -> None:
        (self.draft / "Verdict.json").unlink()
        self.assertNotEqual(self.run_script(None).returncode, 0)


if __name__ == "__main__":
    unittest.main()
