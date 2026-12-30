#!/usr/bin/env python3
"""Process-tree traces for repeated navigation, theme switching, and resizing.

This is an investigation benchmark, not a pass/fail visual test: it records whether
input-driven invalidation stays bounded instead of creating a continuous idle render loop.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import statistics
import sys
import threading
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import evidence_followup as ev  # noqa: E402
from bench_targeted_next import trace_usage  # noqa: E402
from verify_next_features import launch  # noqa: E402


def operate(sb: ev.Sandbox, mode: str, stop: threading.Event) -> None:
    env = sb.app_env("blood")
    nav_keys = ["ctrl+1", "ctrl+2", "ctrl+3", "ctrl+4"]
    i = 0
    while not stop.is_set():
        if mode == "navigation":
            sb.x("key", "--clearmodifiers", nav_keys[i % len(nav_keys)], env=env)
            time.sleep(0.12)
        elif mode == "theme":
            sb.x("key", "--clearmodifiers", "t", env=env)
            time.sleep(0.35)
        elif mode == "resize":
            size = ("1024", "640") if i % 2 == 0 else ("1280", "800")
            sb.x("windowsize", sb.window, size[0], size[1], env=env)
            time.sleep(0.35)
        i += 1


def scenario(sb: ev.Sandbox, mode: str, seconds: float = 3.0) -> dict:
    env = sb.app_env("blood")
    sb.x("key", "--clearmodifiers", "ctrl+1", env=env)
    time.sleep(0.3)
    stop = threading.Event()
    th = threading.Thread(target=operate, args=(sb, mode, stop), daemon=True)
    th.start()
    rows = trace_usage(sb.app_pid, seconds, 0.1)
    stop.set()
    th.join(timeout=2.0)
    cpus = [r["cpu_percent_one_core_interval"] for r in rows]
    return {
        "samples": rows,
        "cpu_median_percent_one_core": round(statistics.median(cpus), 3),
        "cpu_p95_percent_one_core": round(ev.percentile(sorted(cpus), 0.95), 3),
        "rss_start_mib": rows[0]["rss_mib"],
        "rss_end_mib": rows[-1]["rss_mib"],
        "pss_end_mib": rows[-1]["pss_mib"],
        "threads_end": rows[-1]["threads"],
    }


def run_one(binary: str, app: str, display: str, wgpu_lib: str, out: Path, work: Path) -> dict:
    sb = launch(binary, display, wgpu_lib, out / app, work / app)
    try:
        shared = ev.prepare_shared_fixture(work / f"shared-{app}")
        sb.blood_fixture = shared["dir"]
        sb.theme = "dark"
        sb.launch_blood("dark", 1280, 800, shared["dir"])
        time.sleep(0.5)
        result = {"binary_sha256": hashlib.sha256(Path(binary).read_bytes()).hexdigest()}
        for mode in ("navigation", "theme", "resize"):
            result[mode] = scenario(sb, mode)
            (out / f"ui-{mode}-{app}.json").write_text(json.dumps(result[mode], indent=2) + "\n")
            time.sleep(0.4)
        return result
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
    out = Path(args.out).resolve()
    work = Path(args.work).resolve()
    out.mkdir(parents=True, exist_ok=True)
    results = {}
    for app, binary in (("checkpoint", args.checkpoint_binary), ("latest", args.latest_binary)):
        results[app] = run_one(binary, app, args.display, args.wgpu_lib, out, work)
        print(f"ui repeated ops {app} done", flush=True)
    summary = {
        "generated_at": ev.now_iso(),
        "renderer": "Mesa lavapipe software Vulkan",
        "method": "3 s process-tree traces while xdotool repeatedly navigates, toggles theme, or resizes; instantaneous CPU is percent of one core per 100 ms interval",
        "checkpoint": results["checkpoint"],
        "latest": results["latest"],
    }
    (out / "ui-repeated-ops-summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(json.dumps(summary, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
