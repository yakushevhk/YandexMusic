#!/usr/bin/env python3
"""Decompose physical-input latency into scripting, capture, AT-SPI and app-side upper bounds."""

from __future__ import annotations

import argparse
import hashlib
import json
import statistics
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from ui_fixture_audit import AppHarness, FakeMetadataServer, xdotool, xdotool_key_name  # noqa: E402


def percentile(values: list[float], fraction: float) -> float | None:
    if not values:
        return None
    ordered = sorted(values)
    index = min(len(ordered) - 1, max(0, int(len(ordered) * fraction + 0.999999) - 1))
    return round(ordered[index], 1)


def summary(values: list[float]) -> dict[str, float | int | None]:
    return {
        "samples": len(values),
        "p50_ms": round(statistics.median(values), 1) if values else None,
        "p95_ms": percentile(values, 0.95),
        "max_ms": round(max(values), 1) if values else None,
    }


def timed_xdotool_key(key: str) -> float:
    mapped = xdotool_key_name(key)
    started = time.time()
    xdotool(["key", mapped], timeout=2)
    return (time.time() - started) * 1000


def capture_digest(wid: int, crop: str = "700x360+220+120") -> tuple[int, float]:
    started = time.time()
    proc = subprocess.run(
        ["import", "-window", str(wid), "-crop", crop, "png:-"],
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        timeout=3,
    )
    elapsed = (time.time() - started) * 1000
    if proc.returncode != 0 or not proc.stdout:
        return 0, elapsed
    return int.from_bytes(hashlib.sha256(proc.stdout).digest()[:8], "big"), elapsed


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--rounds", type=int, default=10)
    args = parser.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)

    h = AppHarness(
        args.binary.resolve(), out, 1280, 800, "dark", "ru", True,
        metadata_server=FakeMetadataServer(), progressive_audio=True,
    )
    result: dict[str, object] = {
        "method": "same app instance; separate iterations for pixel and AT-SPI detection so measurement backends do not inflate each other; subtraction values are conservative upper-bound decompositions, not exact kernel/input timestamps",
        "rounds": args.rounds,
    }
    try:
        h.launch()
        wid = h.wait_window()
        time.sleep(1.0)

        # Measure capture cost with no intentional UI change.
        noop_capture_times: list[float] = []
        for _ in range(6):
            _, elapsed = capture_digest(wid)
            noop_capture_times.append(round(elapsed, 1))
        # Measure one AT-SPI snapshot/query cost before input measurement.
        atspi_query_times: list[float] = []
        for _ in range(6):
            started = time.time()
            h.a11y.names()  # type: ignore[union-attr]
            atspi_query_times.append(round((time.time() - started) * 1000, 1))

        navigation_rows: list[dict[str, object]] = []
        for index in range(args.rounds * 2):
            backend = "pixel" if index % 2 == 0 else "atspi"
            to_settings = index % 4 in (0, 1)
            key = "ctrl+5" if to_settings else "ctrl+3"
            marker = "Включить lite-версию" if to_settings else "Обзор"
            baseline, baseline_capture_ms = capture_digest(wid)
            started = time.time()
            input_ms = timed_xdotool_key(key)
            input_done = time.time()
            detected_ms = None
            post_input_detect_ms = None
            measure_ms = None
            if backend == "pixel":
                deadline = time.time() + 1.5
                while time.time() < deadline:
                    digest, capture_ms = capture_digest(wid)
                    if digest != baseline and digest != 0:
                        detected_ms = (time.time() - started) * 1000
                        post_input_detect_ms = (time.time() - input_done) * 1000
                        measure_ms = capture_ms
                        break
                    time.sleep(0.008)
            else:
                deadline = time.time() + 1.5
                while time.time() < deadline:
                    query_started = time.time()
                    visible = marker in h.a11y.names()  # type: ignore[union-attr]
                    query_ms = (time.time() - query_started) * 1000
                    if visible:
                        detected_ms = (time.time() - started) * 1000
                        post_input_detect_ms = (time.time() - input_done) * 1000
                        measure_ms = query_ms
                        break
                    time.sleep(0.015)
            navigation_rows.append({
                "backend": backend,
                "key": key,
                "input_process_ms": round(input_ms, 1),
                "detected_ms": round(detected_ms, 1) if detected_ms is not None else None,
                "post_input_detect_ms": round(post_input_detect_ms, 1) if post_input_detect_ms is not None else None,
                "measurement_operation_ms": round(measure_ms, 1) if measure_ms is not None else None,
                "baseline_capture_ms": round(baseline_capture_ms, 1),
            })
            if detected_ms is None:
                raise RuntimeError(f"navigation marker/pixel not detected for {key} via {backend}")
            time.sleep(0.18)

        result["capture_noop_ms"] = summary(noop_capture_times)
        result["atspi_query_noop_ms"] = summary(atspi_query_times)
        result["navigation_rows"] = navigation_rows
        nav_grouped: dict[str, object] = {}
        for backend in ("pixel", "atspi"):
            rows = [row for row in navigation_rows if row["backend"] == backend]
            detected = [float(row["detected_ms"]) for row in rows if row["detected_ms"] is not None]
            post = [float(row["post_input_detect_ms"]) for row in rows if row["post_input_detect_ms"] is not None]
            measurement = [float(row["measurement_operation_ms"]) for row in rows if row["measurement_operation_ms"] is not None]
            input_times = [float(row["input_process_ms"]) for row in rows]
            baseline_overhead = statistics.median(noop_capture_times if backend == "pixel" else atspi_query_times)
            adjusted_post = [max(0.0, value - baseline_overhead) for value in post]
            nav_grouped[backend] = {
                "input_process_ms": summary(input_times),
                "detected_ms": summary(detected),
                "post_input_detect_ms": summary(post),
                "measurement_operation_ms": summary(measurement),
                "post_input_minus_noop_measurement_ms": summary(adjusted_post),
                "note": "post-input minus no-op measurement is a conservative app-side/rendering upper-bound approximation",
            }
        result["navigation"] = nav_grouped

        # Volume burst decomposition. First reproduce the old 32-process cadence,
        # then use one xdotool repeat process as a high-rate comparable input batch.
        def slider_volume() -> tuple[float | None, float]:
            query_started = time.time()
            rows = h.slider_values()
            query_ms = (time.time() - query_started) * 1000
            return (rows[0][1] if rows else None), query_ms

        def volume_burst(mode: str) -> dict[str, object]:
            initial, initial_query_ms = slider_volume()
            started = time.time()
            per_key_ms: list[float] = []
            if mode == "32-separate-processes":
                for _ in range(32):
                    key_started = time.time()
                    subprocess.run(["xdotool", "key", "ctrl+Up"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=1)
                    per_key_ms.append(round((time.time() - key_started) * 1000, 1))
            else:
                key_started = time.time()
                subprocess.run(["xdotool", "key", "--repeat", "32", "--delay", "0", "ctrl+Up"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=3)
                per_key_ms.append(round((time.time() - key_started) * 1000, 1))
            input_done = time.time()
            dispatch_ms = (input_done - started) * 1000
            terminal_ms = None
            post_input_terminal_ms = None
            terminal_query_ms = None
            final = initial
            deadline = time.time() + 4.0
            query_times: list[float] = []
            while time.time() < deadline:
                value, query_ms = slider_volume()
                query_times.append(query_ms)
                final = value
                if final is not None and final >= 100.0:
                    terminal_ms = (time.time() - started) * 1000
                    post_input_terminal_ms = (time.time() - input_done) * 1000
                    terminal_query_ms = query_ms
                    break
                time.sleep(0.015)
            if terminal_ms is None:
                raise RuntimeError(f"volume burst {mode} did not reach terminal volume: {initial}->{final}")
            return {
                "mode": mode,
                "initial_volume": initial,
                "final_volume": final,
                "initial_query_ms": round(initial_query_ms, 1),
                "per_key_process_ms": per_key_ms,
                "dispatch_ms": round(dispatch_ms, 1),
                "terminal_from_burst_start_ms": round(terminal_ms, 1),
                "post_input_terminal_ms": round(post_input_terminal_ms or 0.0, 1),
                "terminal_query_ms": round(terminal_query_ms or 0.0, 1),
                "poll_query_ms": summary(query_times),
                "median_per_key_process_ms": round(statistics.median(per_key_ms), 1),
                "keys_per_second_scripted_upper_bound": round(32 / max(dispatch_ms / 1000, 0.001), 1),
            }

        old_mode = volume_burst("32-separate-processes")
        # Bring volume down near the initial range without relying on exact equality;
        # the terminal property is what matters for the comparable batch.
        subprocess.run(["xdotool", "key", "--repeat", "4", "--delay", "0", "ctrl+Down"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=2)
        time.sleep(0.3)
        batch_mode = volume_burst("one-xdotool-repeat-process")
        result["volume_bursts"] = [old_mode, batch_mode]
        query_baseline = statistics.median(atspi_query_times)
        result["volume_decomposition"] = {
            "old_loop_extra_scripting_ms_vs_batch": round(old_mode["dispatch_ms"] - batch_mode["dispatch_ms"], 1),  # type: ignore[index]
            "batch_post_input_terminal_upper_bound_ms": batch_mode["post_input_terminal_ms"],
            "batch_terminal_observation_query_ms": batch_mode["terminal_query_ms"],
            "atspi_query_noop_median_ms": round(query_baseline, 1),
            "note": "positive old-loop time is process/cadence cost before the app can receive later keys; terminal detection is first observed at query completion, so post-input terminal is an upper bound and query cost must not be subtracted as exact app latency",
        }
        h.capture("latency-probe-final-shell")
        result["status"] = "PASS"
    finally:
        h.finish()

    (out / "input-latency-profile.json").write_text(json.dumps(result, ensure_ascii=False, indent=2))
    print(json.dumps(result, ensure_ascii=False, indent=2))
    return 0 if result.get("status") == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())
