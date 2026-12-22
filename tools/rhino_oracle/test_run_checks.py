"""Active suites use a single build without rewriting historical evidence."""

import importlib
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from . import run_checks


class CheckRunnerTests(unittest.TestCase):
    def test_all_suites_preserve_distinct_tests(self):
        for script in Path(__file__).parent.glob("check_*.py"):
            with self.subTest(suite=script.stem):
                module = importlib.import_module("." + script.stem, __package__)
                inventory = list(module.commands())
                active = list(run_checks.current_commands(inventory))
                self.assertEqual(len(active), len(dict(active)))
                commands = {tuple(args) for _, args in active}
                self.assertEqual(len(active), len(commands))
                for name, args in active:
                    self.assertNotIn("--features", args)
                    self.assertNotIn("portable", name)
                for name, args in inventory:
                    if name.endswith("-portable") and tuple(args) not in commands:
                        # The trimmed-offset native suite runs in two parts.
                        self.assertEqual(name, "command-portable")
                        self.assertIn("trim-command-native", dict(active))
                        self.assertIn("--skip", dict(active)["command-native"])

    def test_resume_skips_success_and_reruns_failure(self):
        plan = [("first", ["cargo", "fmt"]), ("second", ["cargo", "test"])]
        with tempfile.TemporaryDirectory() as tmp, patch.object(run_checks, "ROOT", Path(tmp)):
            proof = Path(tmp) / "docs" / "test-proof"
            with patch.object(subprocess, "run") as run, patch("sys.argv", ["check"]):
                run.side_effect = [subprocess.CompletedProcess([], code, b"") for code in (0, 1)]
                with self.assertRaises(SystemExit):
                    run_checks.run_checks(proof, plan)
            with patch.object(subprocess, "run") as run, patch("sys.argv", ["check", "--resume"]):
                run.return_value = subprocess.CompletedProcess([], 0, b"passed")
                run_checks.run_checks(proof, plan)
                self.assertEqual(run.call_count, 1)
                self.assertEqual(run.call_args.args[0], plan[1][1])
            self.assertFalse(proof.exists())
            manifest = Path(tmp) / "target/oracle-checks/test-proof/checks.json"
            self.assertEqual([r["status"] for r in json.loads(manifest.read_bytes())], [0, 0])
