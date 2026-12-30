#!/usr/bin/env python3
"""Broad-query 50k search-cache memory/CPU comparison.

Unlike the targeted exact-one benchmark, the query "tone" matches almost every row.
This specifically exercises the retained-match-index cache bound rather than hiding it
behind a rare query.
"""
from __future__ import annotations

import argparse
import csv
import hashlib
import json
import statistics
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import evidence_followup as ev  # noqa: E402
from bench_targeted_next import make_fixture, mae_file  # noqa: E402
from verify_next_features import launch  # noqa: E402

TRIALS = 6
N = 50000


def stats(vals: list[float]) -> dict:
    vals = sorted(vals)
    return {"n": len(vals), "median": round(statistics.median(vals), 3), "p95": round(ev.percentile(vals, 0.95), 3), "samples": [round(v, 3) for v in vals]}


def one_trial(binary: str, app: str, trial: int, fixture: Path, display: str, wgpu_lib: str, out: Path, work: Path) -> dict:
    sb = launch(binary, display, wgpu_lib, out / f"t{trial}-{app}", work / f"t{trial}-{app}")
    try:
        sb.blood_fixture = fixture
        sb.theme = "dark"
        sb.launch_blood("dark", 1280, 800, fixture)
        time.sleep(0.35)
        before = out / f"broad-before-{app}-{trial}.png"
        after = out / f"broad-after-{app}-{trial}.png"
        sb.shot(before)
        sb.key("ctrl+f", 0.25, "blood")
        env = sb.app_env("blood")
        sb.x("key", "--clearmodifiers", "ctrl+a", env=env)
        sb.x("key", "--clearmodifiers", "BackSpace", env=env)
        sb.x("type", "--clearmodifiers", "--delay", "2", "tone", env=env)
        # 550 ms debounce plus conservative software-frame settling time. At this point
        # committed results, not merely instant suggestions, are the retained state.
        time.sleep(1.45)
        sb.shot(after)
        time.sleep(0.35)
        usage = ev.measure_usage(sb.app_pid, 1.0)
        mae = mae_file(before, after)
        return {
            "app": app,
            "trial": trial,
            "binary_sha256": hashlib.sha256(Path(binary).read_bytes()).hexdigest(),
            "visible_change_mae": round(mae, 3),
            "rss_mib_end": usage["rss_mib_end"],
            "pss_mib_end": usage["pss_mib_end"],
            "rss_mib_peak": usage["rss_mib_peak"],
            "pss_mib_peak": usage["pss_mib_peak"],
            "cpu_percent_one_core": usage["cpu_percent_one_core"],
            "threads_end": usage["threads_end"],
            "assertion_passed": mae > 0.05,
        }
    finally:
        sb.stop()


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--work", required=True)
    ap.add_argument("--display", default=":141")
    ap.add_argument("--checkpoint-binary", required=True)
    ap.add_argument("--latest-binary", required=True)
    ap.add_argument("--wgpu-lib", required=True)
    args = ap.parse_args()
    out = Path(args.out).resolve(); out.mkdir(parents=True, exist_ok=True)
    work = Path(args.work).resolve()
    fixture = make_fixture(Path("fixtures").resolve(), work / "broad-fixture-50000", N)
    rows = []
    binaries = {"checkpoint": args.checkpoint_binary, "latest": args.latest_binary}
    for trial in range(1, TRIALS + 1):
        for app in ("checkpoint", "latest"):
            rows.append(one_trial(binaries[app], app, trial, fixture, args.display, args.wgpu_lib, out, work))
            print(f"broad-cache {app} trial {trial}/{TRIALS} done", flush=True)
    summary = {"generated_at": ev.now_iso(), "fixture_size": N, "trials": TRIALS, "query": "tone", "apps": {}, "visible_assertion_failures": [r for r in rows if not r["assertion_passed"]]}
    for app in ("checkpoint", "latest"):
        rr = [r for r in rows if r["app"] == app]
        summary["apps"][app] = {
            "rss_mib_end": stats([r["rss_mib_end"] for r in rr]),
            "pss_mib_end": stats([r["pss_mib_end"] for r in rr]),
            "rss_mib_peak": stats([r["rss_mib_peak"] for r in rr]),
            "cpu_percent_one_core": stats([r["cpu_percent_one_core"] for r in rr]),
            "threads_end": stats([float(r["threads_end"]) for r in rr]),
        }
    (out / "broad-cache-50k-raw.json").write_text(json.dumps(rows, indent=2) + "\n")
    with (out / "broad-cache-50k-raw.csv").open("w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0].keys()))
        w.writeheader(); w.writerows(rows)
    (out / "broad-cache-50k-summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(json.dumps(summary, indent=2))
    return 0 if not summary["visible_assertion_failures"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
