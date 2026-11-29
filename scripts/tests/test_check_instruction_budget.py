# SPDX-License-Identifier: Apache-2.0
"""Tests for scripts/check_instruction_budget.py: the instruction-count gate (ADR 0025).

Run with: python -m unittest discover -s scripts/tests
"""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import check_instruction_budget as gate  # noqa: E402

CACHEGRIND = """==4101== Cachegrind, a high-precision tracing profiler
==4101== Command: target/release/examples/library_load_probe
==4101==
==4101== I refs:        3,373,904,985
"""


class ParseTest(unittest.TestCase):
    def test_reads_the_count(self):
        self.assertEqual(gate.parse_i_refs(CACHEGRIND), 3_373_904_985)

    def test_fails_without_a_count(self):
        with self.assertRaises(ValueError):
            gate.parse_i_refs("==1== Command: x\n")


class VerdictTest(unittest.TestCase):
    def test_within_the_threshold_passes(self):
        ok, line = gate.verdict(101_000, 100_000, 0.02)
        self.assertTrue(ok)
        self.assertIn("+1.000%", line)

    def test_a_faster_run_passes(self):
        self.assertTrue(gate.verdict(90_000, 100_000, 0.02)[0])

    def test_beyond_the_threshold_fails(self):
        ok, line = gate.verdict(102_001, 100_000, 0.02)
        self.assertFalse(ok)
        self.assertIn("more than the 2% allowed", line)

    def test_a_fractional_threshold_is_shown_as_it_is(self):
        ok, line = gate.verdict(1_003_000, 1_000_000, 0.005)
        self.assertTrue(ok)
        self.assertIn("within 0.5%", line)
        ok, line = gate.verdict(1_006_000, 1_000_000, 0.005)
        self.assertFalse(ok)
        self.assertIn("more than the 0.5% allowed", line)

    def test_no_baseline_is_reported_and_not_gated(self):
        ok, line = gate.verdict(5, None, 0.02)
        self.assertTrue(ok)
        self.assertIn("no baseline yet", line)


class ToolchainTest(unittest.TestCase):
    def test_the_pinned_toolchain_passes(self):
        self.assertIsNone(gate.toolchain_problem({"rustc": "1.100.1"}, "1.100.1"))

    def test_another_toolchain_fails(self):
        problem = gate.toolchain_problem({"rustc": "1.100.1"}, "1.101.0")
        self.assertIn("1.100.1", problem)
        self.assertIn("retake", problem)


class MainTest(unittest.TestCase):
    def test_an_unknown_budget_is_a_usage_error(self):
        import contextlib
        import io
        import json
        import tempfile

        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "baselines.json"
            path.write_text(json.dumps({"about": "", "rustc": "1.0.0", "library-load": {}}))
            err = io.StringIO()
            with contextlib.redirect_stderr(err):
                code = gate.main(["gate", str(path), "library_load", "probe"])
        self.assertEqual(code, 2)
        self.assertIn("library-load", err.getvalue())


class BaselinesTest(unittest.TestCase):
    def test_the_baselines_name_existing_budgets(self):
        root = Path(__file__).resolve().parent.parent.parent
        import json

        baselines = json.loads((root / "crates/sysml-bench/baselines.json").read_text())
        budgets = (root / "crates/sysml-bench/src/lib.rs").read_text()
        self.assertRegex(baselines["rustc"], r"^\d+\.\d+\.\d+$")
        for key, entry in baselines.items():
            if key in ("about", "rustc"):
                continue
            self.assertIn(f'id: "{key}"', budgets, key)
            self.assertTrue(entry["instructions"] is None or entry["instructions"] > 0)


if __name__ == "__main__":
    unittest.main()
