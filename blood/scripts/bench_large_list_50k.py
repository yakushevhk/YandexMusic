#!/usr/bin/env python3
"""50k-track library rendering/scroll benchmark for checkpoint vs latest Blood binaries."""
from __future__ import annotations

import argparse
import csv
import hashlib
import json
import sys
import time
from pathlib import Path

from PIL import Image, ImageChops, ImageStat

sys.path.insert(0, str(Path(__file__).resolve().parent))
import evidence_followup as ev  # noqa: E402
from bench_targeted_next import make_fixture  # noqa: E402

TRIALS = 6


def mae(a: Path, b: Path) -> float:
    ia = Image.open(a).convert("RGB")
    ib = Image.open(b).convert("RGB")
    return sum(ImageStat.Stat(ImageChops.difference(ia, ib)).mean) / 3.0


def measure_click_visible(sb: ev.Sandbox, x: int, y: int, out: Path) -> float:
    before = out / "_click_before.png"
    probe = out / "_click_probe.png"
    sb.shot(before)
    t0 = time.monotonic()
    sb.click(x, y, 0.0, "blood")
    deadline = time.monotonic() + 4.0
    while time.monotonic() < deadline:
        sb.shot(probe)
        if mae(before, probe) > 0.15:
            return (time.monotonic() - t0) * 1000.0
        time.sleep(0.015)
    return 4000.0


def run_trial(binary: str, fixture: Path, display: str, wgpu_lib: str, out: Path, work: Path) -> dict:
    class Args:
        pass
    args = Args()
    args.out = str(out)
    args.work = str(work)
    args.display = display
    args.wgpu_lib = wgpu_lib
    args.blood_binary = binary
    args.rust_binary = ""
    sb = ev.Sandbox(args)
    try:
        sb.start()
        sb.blood_fixture = fixture
        sb.theme = "dark"
        sb.launch_blood("dark", 1280, 800, fixture)
        sb.key("ctrl+3", 0.45, "blood")
        tx, ty = ev.tracks_tab_xy(sb)
        open_ms = measure_click_visible(sb, tx, ty, out)
        time.sleep(0.35)
        usage = ev.measure_usage(sb.app_pid, 2.0)
        scroll_ms = ev.scroll_sample(sb, "blood", 720, 420)
        shot = out / f"large-list-{Path(binary).parent.name}-{int(time.time()*1000)}.png"
        sb.shot(shot)
        return {"open_tracks_ms": open_ms, "scroll_ms": scroll_ms, "usage": usage, "screenshot": shot.name}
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
    fixture = make_fixture(Path("fixtures").resolve(), work / "large-list-fixture-50000", 50000)
    raw = []
    apps = ["checkpoint", "latest"]
    bins = {"checkpoint": args.checkpoint_binary, "latest": args.latest_binary}
    for trial in range(TRIALS):
        order = apps if trial % 2 == 0 else list(reversed(apps))
        for app in order:
            r = run_trial(bins[app], fixture, args.display, args.wgpu_lib, out, work / f"{app}-{trial}")
            row = {"app": app, "trial": trial + 1, **r}
            raw.append(row)
            print(f"large-list {app} {trial+1}/{TRIALS}: open={r['open_tracks_ms']:.1f} scroll={r['scroll_ms']:.1f}", flush=True)
    summary = {"generated_at": ev.now_iso(), "fixture_size": 50000, "trials": TRIALS, "apps": {}}
    for app in apps:
        rows = [r for r in raw if r["app"] == app]
        summary["apps"][app] = {
            "binary_sha256": hashlib.sha256(Path(bins[app]).read_bytes()).hexdigest(),
            "open_tracks_ms": ev.summary_stats([r["open_tracks_ms"] for r in rows]),
            "scroll_ms": ev.summary_stats([r["scroll_ms"] for r in rows]),
            "rss_mib_end": ev.summary_stats([r["usage"]["rss_mib_end"] for r in rows]),
            "pss_mib_end": ev.summary_stats([r["usage"]["pss_mib_end"] for r in rows]),
            "cpu_percent": ev.summary_stats([r["usage"]["cpu_percent_one_core"] for r in rows]),
            "threads_end": ev.summary_stats([float(r["usage"]["threads_end"]) for r in rows]),
        }
    (out / "large-list-50k-summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    serial = []
    for r in raw:
        q = dict(r); q.pop("usage", None); serial.append(q)
    (out / "large-list-50k-raw.json").write_text(json.dumps(raw, indent=2) + "\n")
    with (out / "large-list-50k-raw.csv").open("w", newline="") as fh:
        wr = csv.writer(fh); wr.writerow(["app", "trial", "open_tracks_ms", "scroll_ms", "rss_mib_end", "pss_mib_end", "cpu", "threads"])
        for r in raw:
            wr.writerow([r["app"], r["trial"], r["open_tracks_ms"], r["scroll_ms"], r["usage"]["rss_mib_end"], r["usage"]["pss_mib_end"], r["usage"]["cpu_percent_one_core"], r["usage"]["threads_end"]])
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
