#!/usr/bin/env python3
"""Synthetic-fixture performance probe for YandexFast on the current Linux host."""

from __future__ import annotations

import argparse
import glob
import json
import os
import subprocess
import sys
import math
import statistics
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ui_fixture_audit as harnesslib  # noqa: E402


def tree_pids(root: int) -> list[int]:
    children: dict[int, list[int]] = {}
    for proc in glob.glob("/proc/[0-9]*"):
        try:
            parts = open(f"{proc}/stat").read().split()
            pid = int(parts[0])
            ppid = int(parts[3])
            children.setdefault(ppid, []).append(pid)
        except Exception:
            pass
    out: list[int] = []
    stack = [root]
    while stack:
        pid = stack.pop()
        if pid in out:
            continue
        out.append(pid)
        stack.extend(children.get(pid, []))
    return out


def usage(root: int) -> dict[str, float | int]:
    pids = tree_pids(root)
    rss = pss = cpu_ticks = 0
    for pid in pids:
        try:
            for line in open(f"/proc/{pid}/status"):
                if line.startswith("VmRSS:"):
                    rss += int(line.split()[1])
            parts = open(f"/proc/{pid}/stat").read().split()
            cpu_ticks += int(parts[13]) + int(parts[14])
            try:
                for line in open(f"/proc/{pid}/smaps_rollup"):
                    if line.startswith("Pss:"):
                        pss += int(line.split()[1])
            except Exception:
                pass
        except Exception:
            pass
    return {"pids": len(pids), "rss_mib": rss / 1024, "pss_mib": pss / 1024, "cpu_ticks": cpu_ticks}


def measure(root: int, seconds: float) -> dict[str, float | int]:
    before = usage(root)
    started = time.time()
    time.sleep(seconds)
    after = usage(root)
    elapsed = max(time.time() - started, 0.001)
    hz = os.sysconf("SC_CLK_TCK")
    return {
        "pids": after["pids"],
        "rss_mib": round(float(after["rss_mib"]), 1),
        "pss_mib": round(float(after["pss_mib"]), 1),
        "cpu_percent_one_core": round((float(after["cpu_ticks"]) - float(before["cpu_ticks"])) * 100 / (hz * elapsed), 2),
        "seconds": seconds,
    }


def window_geometry(wid: int) -> tuple[int, int]:
    proc = harnesslib.run_quiet(["xdotool", "getwindowgeometry", "--shell", str(wid)], timeout=2)
    values: dict[str, int] = {}
    for line in proc.stdout.splitlines():
        if "=" in line:
            key, value = line.split("=", 1)
            if key in ("X", "Y") and value.lstrip("-").isdigit():
                values[key] = int(value)
    return values.get("X", 0), values.get("Y", 0)


def capture_hash(wid: int, path: Path) -> int:
    harnesslib.run_quiet(["import", "-window", str(wid), "-crop", "700x360+220+120", str(path)], timeout=3)
    try:
        return hash(path.read_bytes())
    except FileNotFoundError:
        return 0


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", default="target/debug/yandexfast")
    parser.add_argument("--out", required=True)
    parser.add_argument("--fixture-track-limit", type=int, default=None)
    args = parser.parse_args()
    out = Path(args.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    harness = harnesslib.AppHarness(
        binary=Path(args.binary).resolve(),
        output=out,
        width=1280,
        height=800,
        theme="dark",
        language="ru",
        authenticated=True,
        metadata_server=harnesslib.FakeMetadataServer(),
        fixture_track_limit=args.fixture_track_limit,
    )
    result: dict[str, object] = {"platform": "linux-x11-software-vm", "method": "synthetic non-musical fixture; /proc RSS/PSS sampled every 200ms; CPU is percent of one core; input latency includes X11 capture and is an upper bound", "fixture_track_limit": args.fixture_track_limit or "default-7"}
    try:
        harness.launch()
        assert harness.proc is not None
        pid = harness.proc.pid
        wid = harness.wait_window()
        result["startup_to_mapped_window_seconds"] = round(harness.window_mapped_seconds or 0.0, 3)
        time.sleep(1.0)
        result["home_idle"] = measure(pid, 5.0)

        def marker_visible(marker: str) -> bool:
            if harness.a11y is None:
                return False
            return any(marker in name for name in harness.a11y.names())

        def one_navigation_latency(key: str, marker: str) -> float | None:
            started = time.time()
            harness.key(key, settle=0.0)
            deadline = time.time() + 3.5
            while time.time() < deadline:
                if marker_visible(marker):
                    return round((time.time() - started) * 1000, 1)
                time.sleep(0.03)
            return None

        navigation_latencies = []
        navigation_peak = dict(usage(pid))
        for index in range(7):
            value = one_navigation_latency("ctrl+3" if index % 2 == 0 else "ctrl+5", "Обзор" if index % 2 == 0 else "Включить lite-версию")
            if value is not None:
                navigation_latencies.append(value)
            sample = usage(pid)
            navigation_peak["rss_mib"] = max(float(navigation_peak["rss_mib"]), float(sample["rss_mib"]))
            navigation_peak["pss_mib"] = max(float(navigation_peak["pss_mib"]), float(sample["pss_mib"]))
        sorted_navigation = sorted(navigation_latencies)
        result["navigation_input_latency"] = {
            "samples": len(sorted_navigation),
            "p50_ms": round(statistics.median(sorted_navigation), 1) if sorted_navigation else None,
            "p95_ms": round(sorted_navigation[math.ceil(len(sorted_navigation) * 0.95) - 1], 1) if sorted_navigation else None,
            "max_ms": max(sorted_navigation) if sorted_navigation else None,
            "peak_rss_mib": round(float(navigation_peak["rss_mib"]), 1),
            "peak_pss_mib": round(float(navigation_peak["pss_mib"]), 1),
            "note": "upper bound until Linux AT-SPI tree changes after Ctrl+3/Ctrl+5; includes accessibility query overhead",
        }
        if not sorted_navigation:
            raise RuntimeError("navigation latency probes did not produce AT-SPI tree changes")

        harness.click("Коллекция", settle=0.7)
        harness.click("Треки", settle=0.6)
        x, y = window_geometry(wid)
        subprocess.run(["xdotool", "mousemove", str(x + 720), str(y + 420)], timeout=2)
        def one_scroll_latency(index: int, direction: str) -> float | None:
            baseline_path = out / f"scroll-baseline-{index}.png"
            poll_path = out / f"scroll-poll-{index}.png"
            baseline = capture_hash(wid, baseline_path)
            started = time.time()
            subprocess.run(["xdotool", "click", direction], timeout=1)
            changed = None
            for _ in range(20):
                time.sleep(0.05)
                if capture_hash(wid, poll_path) != baseline:
                    changed = round((time.time() - started) * 1000)
                    break
            baseline_path.unlink(missing_ok=True)
            poll_path.unlink(missing_ok=True)
            return changed

        latencies = []
        for index in range(7):
            value = one_scroll_latency(index, "5" if index % 2 == 0 else "4")
            if value is not None:
                latencies.append(float(value))
        changed_ms = max(latencies) if latencies else None

        def scroll_loop() -> None:
            end = time.time() + 3.0
            direction = "5"
            while time.time() < end:
                subprocess.run(["xdotool", "click", direction], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=1)
                direction = "4" if direction == "5" else "5"
                time.sleep(0.08)

        import threading

        before = usage(pid)
        cpu_started = time.time()
        peak = dict(before)
        thread = threading.Thread(target=scroll_loop)
        thread.start()
        while thread.is_alive():
            sample = usage(pid)
            peak["rss_mib"] = max(float(peak["rss_mib"]), float(sample["rss_mib"]))
            peak["pss_mib"] = max(float(peak["pss_mib"]), float(sample["pss_mib"]))
            time.sleep(0.2)
        thread.join()
        after = usage(pid)
        peak["rss_mib"] = max(float(peak["rss_mib"]), float(after["rss_mib"]))
        peak["pss_mib"] = max(float(peak["pss_mib"]), float(after["pss_mib"]))
        hz = os.sysconf("SC_CLK_TCK")
        elapsed = time.time() - cpu_started
        sorted_latencies = sorted(latencies)
        result["library_scroll"] = {
            "samples": len(sorted_latencies),
            "input_capture_latency_ms_upper_bound": {
                "p50": round(statistics.median(sorted_latencies), 1) if sorted_latencies else None,
                "p95": round(sorted_latencies[math.ceil(len(sorted_latencies) * 0.95) - 1], 1) if sorted_latencies else None,
                "max": changed_ms,
            },
            "cpu_percent_one_core": round((float(after["cpu_ticks"]) - float(before["cpu_ticks"])) * 100 / (hz * elapsed), 2),
            "end_rss_mib": round(float(after["rss_mib"]), 1),
            "end_pss_mib": round(float(after["pss_mib"]), 1),
            "peak_rss_mib": round(float(peak["rss_mib"]), 1),
            "peak_pss_mib": round(float(peak["pss_mib"]), 1),
            "note": "capture latency is an upper bound because X11 image capture itself is included",
        }

        playback_clicked = harness.click("Мне нравится", occurrence=1, settle=1.0)
        if not playback_clicked:
            playback_clicked = harness.click("Synthetic Fixture — Synthetic Tone Alpha", settle=1.0)
        if not playback_clicked:
            raise RuntimeError("fixture playback row/like control was not clickable")
        playback_position = harness.wait_seek_position_above(0.5, timeout=3.0)
        result["fixture_playback_position_after_start"] = playback_position
        if playback_position is None or playback_position <= 0.5:
            raise RuntimeError(f"fixture playback did not start before resource probe: position={playback_position}")
        result["fixture_playing"] = measure(pid, 5.0)
        harness.key("k", settle=0.5)
        result["fixture_paused"] = measure(pid, 5.0)

        # Bounded-queue burst probe: dispatch 32 rapid Ctrl+Up volume commands in
        # one xdotool batch, then measure how quickly the visible slider reaches
        # the coalesced terminal state. This is a UI latency measurement, not a
        # claim that all 32 commands must execute one by one.
        volume_rows = harness.slider_values()
        burst_initial = volume_rows[0][1] if volume_rows else None
        burst_peak = dict(usage(pid))
        harness.key("ctrl+1", settle=0.35)
        burst_started = time.time()
        for _ in range(32):
            subprocess.run(["xdotool", "key", "ctrl+Up"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=1)
        dispatch_ms = round((time.time() - burst_started) * 1000)
        settled_ms = None
        burst_final = burst_initial
        deadline = time.time() + 4.0
        while time.time() < deadline:
            rows = harness.slider_values()
            burst_final = rows[0][1] if rows else None
            sample = usage(pid)
            burst_peak["rss_mib"] = max(float(burst_peak["rss_mib"]), float(sample["rss_mib"]))
            burst_peak["pss_mib"] = max(float(burst_peak["pss_mib"]), float(sample["pss_mib"]))
            if burst_final is not None and burst_final >= 100.0:
                settled_ms = round((time.time() - burst_started) * 1000)
                break
            time.sleep(0.05)
        result["player_command_burst_32_volume"] = {
            "dispatch_ms": dispatch_ms,
            "settled_to_terminal_ms": settled_ms,
            "initial_volume": burst_initial,
            "final_volume": burst_final,
            "peak_rss_mib": round(float(burst_peak["rss_mib"]), 1),
            "peak_pss_mib": round(float(burst_peak["pss_mib"]), 1),
        }
        if settled_ms is None:
            raise RuntimeError(f"volume burst did not reach terminal state: {burst_initial}->{burst_final}")
        result["status"] = "PASS"
        code = 0
    except Exception as exc:
        result["status"] = "FAIL"
        result["error"] = type(exc).__name__
        code = 1
    finally:
        harness.finish()
        (out / "performance-manifest.json").write_text(json.dumps(result, ensure_ascii=False, indent=2))
    print(json.dumps(result, ensure_ascii=False, indent=2))
    return code


if __name__ == "__main__":
    raise SystemExit(main())
