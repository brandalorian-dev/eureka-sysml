#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Gate a benchmark's instruction count against its baseline (ADR 0025; step 1a.11).

Usage: python scripts/check_instruction_budget.py BASELINES ID PROBE [ARGS...]

Runs PROBE once under Valgrind's Cachegrind (`--tool=cachegrind --cache-sim=no`), reads the
`I refs` it reports, and compares the count with `BASELINES[ID]["instructions"]`. It fails when
the count exceeds the baseline by more than `BASELINES[ID]["threshold"]` (a fraction, 0.02 by
default). A baseline of `null` is measured and reported but not gated, which is how a new
probe's first baseline is taken on CI.

The counts are reproducible to 0.005% across GitHub's runners, while wall-clock times differ by
46% between them (evidence of step 1a.11). The baseline is taken on CI, and a PR that changes
the count on purpose updates it, where review sees it. With `GITHUB_STEP_SUMMARY` set, the
result is also written to the job summary.

The counts depend on the compiler, so BASELINES["rustc"] names the toolchain they were taken
with, which the CI job installs. Measured with another one, the gate fails and asks for the
baselines to be retaken rather than compare counts of two compilers.
"""
from __future__ import annotations

import json
import os
import re
import subprocess
import sys
from pathlib import Path

I_REFS = re.compile(r"I\s+refs:\s+([\d,]+)")
DEFAULT_THRESHOLD = 0.02


def parse_i_refs(output: str) -> int:
    """The instruction count in Cachegrind's report."""
    m = I_REFS.search(output)
    if not m:
        raise ValueError("no `I refs` in Cachegrind's output")
    return int(m.group(1).replace(",", ""))


def verdict(measured: int, baseline: int | None, threshold: float) -> tuple[bool, str]:
    """Whether the count passes, and a sentence saying so."""
    if baseline is None:
        return True, f"{measured:,} instructions; no baseline yet, so not gated"
    change = measured / baseline - 1
    line = f"{measured:,} instructions, {change:+.3%} against the baseline of {baseline:,}"
    allowed = f"{threshold * 100:g}%"
    if change > threshold:
        return False, f"{line}: more than the {allowed} allowed"
    return True, f"{line}: within {allowed}"


def measure(probe: list[str]) -> int:
    """Run the probe under Cachegrind and return its instruction count."""
    run = subprocess.run(
        ["valgrind", "--tool=cachegrind", "--cache-sim=no", "--cachegrind-out-file=/dev/null", *probe],
        capture_output=True,
        text=True,
        check=False,
    )
    if run.returncode != 0:
        raise RuntimeError(f"the probe failed ({run.returncode}):\n{run.stderr}")
    return parse_i_refs(run.stderr)


def rustc_version() -> str:
    """The version of the active `rustc`, for example `1.100.1`."""
    out = subprocess.run(["rustc", "--version"], capture_output=True, text=True, check=True).stdout
    return out.split()[1]


def toolchain_problem(baselines: dict, version: str) -> str | None:
    """Why counts measured with `rustc` `version` cannot be compared with the baselines, if so."""
    pinned = baselines.get("rustc")
    if pinned is not None and pinned != version:
        return (
            f"the baselines were taken with rustc {pinned}, and this is rustc {version}: "
            "retake them with this toolchain, or install that one"
        )
    return None


def main(argv: list[str]) -> int:
    if len(argv) < 4:
        print(__doc__, file=sys.stderr)
        return 2
    baselines = json.loads(Path(argv[1]).read_text())
    budgets = [k for k, v in baselines.items() if isinstance(v, dict)]
    if argv[2] not in budgets:
        print(f"{argv[2]}: no such budget in {argv[1]} (it has {', '.join(budgets)})", file=sys.stderr)
        return 2
    entry = baselines[argv[2]]
    problem = toolchain_problem(baselines, rustc_version())
    if problem:
        print(f"{argv[2]}: {problem}", file=sys.stderr)
        return 1
    measured = measure(argv[3:])
    ok, line = verdict(measured, entry.get("instructions"), entry.get("threshold", DEFAULT_THRESHOLD))
    message = f"{argv[2]}: {line}"
    print(message)
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a", encoding="utf-8") as f:
            f.write(f"- {'✅' if ok else '❌'} {message}\n")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
