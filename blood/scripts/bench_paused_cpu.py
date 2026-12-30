#!/usr/bin/env python3
"""Short process-tree traces for settled paused playback on checkpoint vs latest Blood."""
from __future__ import annotations

import argparse
import hashlib
import json
import statistics
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import evidence_followup as ev  # noqa: E402
from bench_targeted_next import trace_usage  # noqa: E402
from verify_next_features import launch  # noqa: E402


def run_one(binary: str, app: str, display: str, wgpu_lib: str, out: Path, work: Path) -> dict:
    sb = launch(binary, display, wgpu_lib, out / app, work / app)
    try:
        shared = ev.prepare_shared_fixture(work / f"shared-{app}")
        sb.blood_fixture = shared["dir"]
        sb.theme = "dark"
        sb.launch_blood("dark", 1280, 800, shared["dir"])
        ev.start_playing(sb, "blood", required=True)
        time.sleep(0.4)
        sb.key("space", 0.8, "blood")
        # Let the final pause redraw and any already-scheduled playback tick pass; paused
        # state must not keep the 1 Hz playback timer alive.
        time.sleep(1.4)
        rows = trace_usage(sb.app_pid, 3.0, 0.1)
        cpus = [r["cpu_percent_one_core_interval"] for r in rows]
        result = {
            "binary_sha256": __import__("hashlib").sha256(Path(binary).read_bytes()).hexdigest(),
            "samples": rows,
            "cpu_median_percent_one_core": round(statistics.median(cpus), 3),
            "cpu_p95_percent_one_core": round(ev.percentile(sorted(cpus), 0.95), 3),
            "rss_start_mib": rows[0]["rss_mib"],
            "rss_end_mib": rows[-1]["rss_mib"],
            "pss_end_mib": rows[-1]["pss_mib"],
            "threads_end": rows[-1]["threads"],
            "assertion": "settled paused synthetic playback has no 1 Hz progress redraw timer; CPU should settle near zero apart from rare input/timer noise",
        }
        (out / f"paused-trace-{app}.json").write_text(json.dumps(result, indent=2) + "\n")
        return {k: v for k, v in result.items() if k != "samples"}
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
        print(f"paused trace {app} done", flush=True)
    summary = {
        "generated_at": ev.now_iso(),
        "renderer": "Mesa lavapipe software Vulkan",
        "checkpoint": results["checkpoint"],
        "latest": results["latest"],
    }
    (out / "paused-cpu-summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(json.dumps(summary, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
