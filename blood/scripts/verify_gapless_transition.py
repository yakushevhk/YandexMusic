#!/usr/bin/env python3
"""Measure synthetic queue transition continuity across the first 45 s tone boundary.

Uses only generated non-musical tones. The pass criterion is deliberately strict about
audible continuity and exact tone succession, while the JSON also records the measured
maximum low-RMS gap so partial queue-advance behavior is not hidden.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import sys
import time
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import evidence_followup as ev  # noqa: E402
from verify_next_features import launch  # noqa: E402


def analyze_transition(raw_path: Path) -> dict:
    raw = np.fromfile(raw_path, dtype="<i2")
    if len(raw) < 4:
        return {"passed": False, "reason": "empty monitor capture"}
    mono = raw[0::2].astype(np.float64) / 32768.0
    rate = 48000
    win = rate // 2
    rows = []
    hann = np.hanning(win)
    for start in range(0, len(mono) - win + 1, win):
        seg = mono[start:start + win]
        rms = float(np.sqrt(np.mean(seg * seg)))
        spectrum = np.abs(np.fft.rfft(seg * hann))
        freqs = np.fft.rfftfreq(win, 1.0 / rate)
        mask = (freqs >= 100.0) & (freqs <= 1200.0)
        idx = np.argmax(spectrum[mask])
        freq = float(freqs[mask][idx])
        rows.append({"t": round(start / rate, 2), "rms": round(rms, 6), "freq_hz": round(freq, 2)})
    if len(rows) < 8:
        return {"passed": False, "reason": "monitor capture too short", "windows": rows}

    early = [r for r in rows if 1.0 <= r["t"] <= 8.0]
    late = rows[-5:]
    early_freq = float(np.median([r["freq_hz"] for r in early])) if early else 0.0
    late_freq = float(np.median([r["freq_hz"] for r in late])) if late else 0.0
    min_rms = min(r["rms"] for r in rows)
    low = [r for r in rows if r["rms"] < 0.01]
    max_low_run_windows = 0
    run = 0
    for r in rows:
        if r["rms"] < 0.01:
            run += 1
            max_low_run_windows = max(max_low_run_windows, run)
        else:
            run = 0
    transition_window = None
    for i in range(1, len(rows)):
        if abs(rows[i]["freq_hz"] - rows[i - 1]["freq_hz"]) > 40.0:
            transition_window = rows[i]["t"]
            break

    # High-resolution discontinuity measurement: 10 ms RMS windows reveal short
    # output gaps that a half-second continuity window would average away.
    short_win = rate // 100
    short_rows = []
    for start in range(0, len(mono) - short_win + 1, short_win):
        seg = mono[start:start + short_win]
        short_rows.append((start / rate, float(np.sqrt(np.mean(seg * seg)))))
    max_low_run_ms = 0.0
    run = 0
    for _t, rms10 in short_rows:
        if rms10 < 0.01:
            run += 1
            max_low_run_ms = max(max_low_run_ms, run * 10.0)
        else:
            run = 0
    low10_count = sum(1 for _t, rms10 in short_rows if rms10 < 0.01)

    tone_succession = 430.0 <= early_freq <= 450.0 and 513.0 <= late_freq <= 533.0
    continuous = max_low_run_ms <= 20.0
    passed = tone_succession and continuous and transition_window is not None
    return {
        "passed": bool(passed),
        "tone_succession": bool(tone_succession),
        "continuous_within_20ms": bool(continuous),
        "early_median_freq_hz": round(early_freq, 2),
        "late_median_freq_hz": round(late_freq, 2),
        "expected_tone_succession_hz": [440, 523],
        "transition_window_s": transition_window,
        "min_half_second_rms": round(min_rms, 6),
        "low_rms_window_count": len(low),
        "max_low_rms_run_s": round(max_low_run_windows * 0.5, 2),
        "max_low_rms_run_ms_10ms_windows": round(max_low_run_ms, 1),
        "low_rms_10ms_window_count": low10_count,
        "continuity_threshold_ms": 20.0,
        "windows": rows,
        "note": "strict continuity means correct tone succession plus no run of 10 ms RMS windows below 0.01 longer than 20 ms; half-second rows are retained for context",
    }


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--work", required=True)
    ap.add_argument("--display", default=":141")
    ap.add_argument("--blood-binary", required=True)
    ap.add_argument("--wgpu-lib", required=True)
    args = ap.parse_args()
    out = Path(args.out).resolve()
    work = Path(args.work).resolve()
    out.mkdir(parents=True, exist_ok=True)
    sb = launch(args.blood_binary, args.display, args.wgpu_lib, out / "run", work / "run")
    try:
        shared = ev.prepare_shared_fixture(work / "shared")
        sb.blood_fixture = shared["dir"]
        sb.theme = "dark"
        sb.launch_blood("dark", 1280, 800, shared["dir"])
        ev.start_playing(sb, "blood", required=True)
        threads_before = ev.proc_usage(sb.app_pid)["threads"]
        env = sb.app_env("blood")
        # Two physical +15 s seeks put the first 45 s / 440 Hz tone at about t=31 s.
        # The following 17 s monitor capture crosses the automatic queue transition
        # into the 523 Hz second tone with several seconds of post-transition evidence.
        sb.x("key", "--clearmodifiers", "Right", env=env)
        time.sleep(0.25)
        sb.x("key", "--clearmodifiers", "Right", env=env)
        time.sleep(0.35)
        raw = out / "queue-transition.raw"
        elapsed, err = ev.capture_monitor(sb, raw, 17.0)
        result = analyze_transition(raw)
        threads_after = ev.proc_usage(sb.app_pid)["threads"]
        result.update({
            "threads_before_transition": threads_before,
            "threads_after_transition": threads_after,
            "thread_lifetime_note": "the Linux bridge keeps one bounded playback worker alive across a preloaded transition instead of spawning a worker per track",
            "capture_elapsed_s": round(elapsed, 3),
            "capture_error": err.strip(),
            "raw_capture": raw.name,
            "binary_sha256": __import__("hashlib").sha256(Path(args.blood_binary).read_bytes()).hexdigest(),
            "sequence": "start first synthetic tone; press Right twice (+30 s); capture 17 s across automatic advance into second synthetic tone",
        })
        (out / "gapless-transition.json").write_text(json.dumps(result, indent=2) + "\n")
        print(json.dumps({k: result[k] for k in ("passed", "tone_succession", "continuous_within_20ms", "early_median_freq_hz", "late_median_freq_hz", "transition_window_s", "min_half_second_rms", "max_low_rms_run_s")}, indent=2))
        return 0 if result["passed"] else 1
    finally:
        sb.stop()


if __name__ == "__main__":
    raise SystemExit(main())
