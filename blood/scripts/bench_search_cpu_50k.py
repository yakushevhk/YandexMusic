#!/usr/bin/env python3
"""Isolate application CPU spent from query dispatch to exact committed search result at 50k tracks."""
from __future__ import annotations

import argparse
import csv
import hashlib
import json
import sys
import time
from pathlib import Path

from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import evidence_followup as ev  # noqa: E402
from bench_targeted_next import exact_one_result, make_fixture  # noqa: E402

TRIALS = 6


def run_trial(binary: str, fixture: Path, display: str, wgpu_lib: str, out: Path, work: Path) -> dict:
    class Args:
        pass
    args = Args()
    args.out = str(out); args.work = str(work); args.display = display
    args.wgpu_lib = wgpu_lib; args.blood_binary = binary; args.rust_binary = ""
    sb = ev.Sandbox(args)
    try:
        sb.start(); sb.blood_fixture = fixture; sb.theme = "dark"
        sb.launch_blood("dark", 1280, 800, fixture)
        # 50k JSON parse/index/first render is startup work, not search work. Wait until
        # the process is actually idle before opening the search field.
        idle_deadline = time.monotonic() + 12.0
        while time.monotonic() < idle_deadline:
            a = ev.proc_usage(sb.app_pid)
            time.sleep(0.5)
            b = ev.proc_usage(sb.app_pid)
            if b["cpu_ticks"] - a["cpu_ticks"] <= 1:
                break
        env = sb.app_env("blood")
        sb.key("ctrl+f", 0.25, "blood")
        sb.x("key", "--clearmodifiers", "ctrl+a", env=env)
        sb.x("key", "--clearmodifiers", "BackSpace", env=env)
        time.sleep(0.35)
        before = ev.proc_usage(sb.app_pid)
        wall0 = time.monotonic()
        sb.x("key", "--clearmodifiers", "ctrl+a", env=env)
        sb.x("type", "--clearmodifiers", "--delay", "2", "needle", env=env)
        probe = out / "_cpu_probe.png"
        exact = False; details = {}
        deadline = time.monotonic() + 15.0
        while time.monotonic() < deadline:
            sb.shot(probe)
            exact, details = exact_one_result(Image.open(probe).convert("RGB"))
            if exact:
                break
            time.sleep(0.025)
        after = ev.proc_usage(sb.app_pid)
        wall_ms = (time.monotonic() - wall0) * 1000.0
        cpu_ms = (after["cpu_ticks"] - before["cpu_ticks"]) * 10.0  # 100 ticks = 1 core-second
        return {
            "wall_to_exact_ms": round(wall_ms, 3),
            "app_cpu_ms_during_search": round(cpu_ms, 3),
            "rss_delta_mib": round(after["rss_mib"] - before["rss_mib"], 3),
            "exact": exact,
            "details": details,
        }
    finally:
        sb.stop()


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True); ap.add_argument("--work", required=True)
    ap.add_argument("--display", default=":141")
    ap.add_argument("--checkpoint-binary", required=True); ap.add_argument("--latest-binary", required=True)
    ap.add_argument("--wgpu-lib", required=True)
    args = ap.parse_args()
    out = Path(args.out).resolve(); out.mkdir(parents=True, exist_ok=True)
    work = Path(args.work).resolve()
    fixture = make_fixture(Path("fixtures").resolve(), work / "search-cpu-fixture-50000", 50000)
    apps = ["checkpoint", "latest"]
    bins = {"checkpoint": args.checkpoint_binary, "latest": args.latest_binary}
    raw = []
    for trial in range(TRIALS):
        for app in (apps if trial % 2 == 0 else list(reversed(apps))):
            r = run_trial(bins[app], fixture, args.display, args.wgpu_lib, out, work / f"{app}-{trial}")
            raw.append({"app": app, "trial": trial + 1, **r})
            print(f"search-cpu {app} {trial+1}/{TRIALS}: cpu={r['app_cpu_ms_during_search']:.1f} wall={r['wall_to_exact_ms']:.1f}", flush=True)
    summary = {"generated_at": ev.now_iso(), "fixture_size": 50000, "trials": TRIALS, "query": "needle", "expected_exact_count": 1, "apps": {}}
    ok = True
    for app in apps:
        rows = [r for r in raw if r["app"] == app]
        ok = ok and all(r["exact"] for r in rows)
        summary["apps"][app] = {
            "binary_sha256": hashlib.sha256(Path(bins[app]).read_bytes()).hexdigest(),
            "app_cpu_ms_during_search": ev.summary_stats([r["app_cpu_ms_during_search"] for r in rows]),
            "wall_to_exact_ms": ev.summary_stats([r["wall_to_exact_ms"] for r in rows]),
            "rss_delta_mib": ev.summary_stats([r["rss_delta_mib"] for r in rows]),
            "exact_failures": sum(0 if r["exact"] else 1 for r in rows),
        }
    (out / "search-cpu-50k-summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    (out / "search-cpu-50k-raw.json").write_text(json.dumps(raw, indent=2) + "\n")
    with (out / "search-cpu-50k-raw.csv").open("w", newline="") as fh:
        wr = csv.writer(fh); wr.writerow(["app", "trial", "cpu_ms", "wall_ms", "rss_delta_mib", "exact"])
        for r in raw:
            wr.writerow([r["app"], r["trial"], r["app_cpu_ms_during_search"], r["wall_to_exact_ms"], r["rss_delta_mib"], r["exact"]])
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
