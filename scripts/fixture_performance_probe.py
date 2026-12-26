#!/usr/bin/env python3
"""Synthetic-fixture performance probe for YandexFast on the current Linux host."""

from __future__ import annotations

import argparse
import glob
import json
import os
import subprocess
import sys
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
    )
    result: dict[str, object] = {"platform": "linux-x11-software-vm", "method": "synthetic non-musical fixture; /proc RSS/PSS; CPU is percent of one core"}
    try:
        harness.launch()
        assert harness.proc is not None
        pid = harness.proc.pid
        wid = harness.wait_window()
        result["startup_to_mapped_window_seconds"] = round(harness.window_mapped_seconds or 0.0, 3)
        time.sleep(1.0)
        result["home_idle"] = measure(pid, 5.0)

        harness.click("Коллекция", settle=0.7)
        harness.click("Треки", settle=0.6)
        x, y = window_geometry(wid)
        subprocess.run(["xdotool", "mousemove", str(x + 720), str(y + 420)], timeout=2)
        baseline = capture_hash(wid, out / "scroll-baseline.png")
        started = time.time()
        subprocess.run(["xdotool", "click", "5"], timeout=1)
        changed_ms = None
        for index in range(20):
            time.sleep(0.05)
            if capture_hash(wid, out / f"scroll-poll-{index}.png") != baseline:
                changed_ms = round((time.time() - started) * 1000)
                break
        for path in out.glob("scroll-poll-*.png"):
            path.unlink(missing_ok=True)
        (out / "scroll-baseline.png").unlink(missing_ok=True)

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
        thread = threading.Thread(target=scroll_loop)
        thread.start()
        thread.join()
        after = usage(pid)
        hz = os.sysconf("SC_CLK_TCK")
        elapsed = time.time() - cpu_started
        result["library_scroll"] = {
            "input_to_first_changed_capture_ms_upper_bound": changed_ms,
            "cpu_percent_one_core": round((float(after["cpu_ticks"]) - float(before["cpu_ticks"])) * 100 / (hz * elapsed), 2),
            "rss_mib": round(float(after["rss_mib"]), 1),
            "pss_mib": round(float(after["pss_mib"]), 1),
            "note": "capture latency is an upper bound because X11 image capture itself is included",
        }

        harness.click("Мне нравится", occurrence=1, settle=2.0)
        result["fixture_playing"] = measure(pid, 5.0)
        harness.key("k", settle=0.5)
        result["fixture_paused"] = measure(pid, 5.0)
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
