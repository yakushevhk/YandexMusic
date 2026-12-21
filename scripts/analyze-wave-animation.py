#!/usr/bin/env python3
"""Objective frame-update analysis for a cropped Wave cloud recording.

Usage: python3 scripts/analyze-wave-animation.py recording.mkv
Requires ffmpeg/ffprobe and numpy. Prints one JSON object.
"""

import json
import subprocess
import sys
from pathlib import Path

import numpy as np

MOTION_THRESHOLD = 0.05
VISIBLE_CHANGE_THRESHOLD = 8


def probe(path: Path) -> tuple[int, int, float]:
    raw = subprocess.check_output(
        [
            "ffprobe",
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height,r_frame_rate",
            "-of",
            "json",
            str(path),
        ],
        text=True,
    )
    stream = json.loads(raw)["streams"][0]
    num, den = (int(part) for part in stream["r_frame_rate"].split("/"))
    return int(stream["width"]), int(stream["height"]), num / den


def analyze(path: Path) -> dict[str, object]:
    width, height, capture_fps = probe(path)
    raw = subprocess.check_output(
        ["ffmpeg", "-v", "error", "-i", str(path), "-f", "rawvideo", "-pix_fmt", "rgb24", "-"]
    )
    frame_size = width * height * 3
    frame_count = len(raw) // frame_size
    frames = np.frombuffer(raw[: frame_count * frame_size], dtype=np.uint8).reshape(
        frame_count, height, width, 3
    ).astype(np.int16)
    if frame_count < 2:
        raise SystemExit("recording contains fewer than two frames")

    diffs = np.abs(np.diff(frames, axis=0))
    mean_diff = diffs.mean(axis=(1, 2, 3))
    visible_fraction = (diffs > VISIBLE_CHANGE_THRESHOLD).mean(axis=(1, 2, 3)) * 100
    motion = mean_diff > MOTION_THRESHOLD

    static_runs: list[int] = []
    run_start = None
    for index, changed in enumerate(motion):
        if not changed and run_start is None:
            run_start = index
        elif changed and run_start is not None:
            static_runs.append(index - run_start)
            run_start = None
    if run_start is not None:
        static_runs.append(len(motion) - run_start)

    changed_indices = np.flatnonzero(motion)
    gaps = np.diff(changed_indices).tolist() if len(changed_indices) > 1 else []

    # Whole-crop color/brightness means are deliberately insensitive to pure
    # rotation: turning a tinted texture changes where pixels are, but not how
    # much light/color the crop contains. Their variation is therefore a useful
    # playback-reactivity signal separate from ordinary motion.
    signal_frames = frames.astype(np.float32) / 255.0
    brightness_series = signal_frames.mean(axis=(1, 2, 3))
    channel_sums = signal_frames.sum(axis=(1, 2))
    channel_totals = channel_sums.sum(axis=1).clip(min=0.0001)
    channel_fractions = channel_sums / channel_totals[:, None]
    channel_ranges = channel_fractions.max(axis=0) - channel_fractions.min(axis=0)
    brightness_range = float(brightness_series.max() - brightness_series.min())

    long_intervals = {}
    for seconds in (0.5, 1.0, 2.0):
        gap_frames = max(1, round(capture_fps * seconds))
        if frame_count <= gap_frames:
            continue
        interval_diffs = np.abs(frames[gap_frames:] - frames[:-gap_frames])
        long_intervals[f"{seconds:g}s"] = {
            "mean_abs_diff": round(float(interval_diffs.mean()), 3),
            "visible_pixels_percent": round(
                float((interval_diffs > VISIBLE_CHANGE_THRESHOLD).mean() * 100), 2
            ),
        }

    return {
        "capture_fps": round(capture_fps, 2),
        "frames": frame_count,
        "estimated_update_fps": round(float(motion.mean() * capture_fps), 2),
        "motion_percent": round(float(motion.mean() * 100), 1),
        "mean_abs_diff": round(float(mean_diff.mean()), 3),
        "brightness_mean": round(float(brightness_series.mean()), 5),
        "brightness_std": round(float(brightness_series.std()), 5),
        "brightness_range": round(brightness_range, 5),
        "brightness_cv_percent": round(
            float(brightness_series.std() / max(float(brightness_series.mean()), 0.0001) * 100),
            2,
        ),
        "color_channel_range_percent": {
            "red": round(float(channel_ranges[0] * 100), 2),
            "green": round(float(channel_ranges[1] * 100), 2),
            "blue": round(float(channel_ranges[2] * 100), 2),
        },
        "color_balance_range_percent": round(float(channel_ranges.max() * 100), 2),
        "median_abs_diff": round(float(np.median(mean_diff)), 3),
        "max_abs_diff": round(float(mean_diff.max()), 3),
        "mean_visible_pixels_percent": round(float(visible_fraction.mean()), 2),
        "long_intervals": long_intervals,
        "max_visible_pixels_percent": round(float(visible_fraction.max()), 2),
        "max_static_frames": int(max(static_runs or [0]) + 1),
        "mean_static_frames": round(float(np.mean(static_runs or [0]) + 1), 2),
        "update_gaps_frames": gaps[:40],
    }


def main() -> None:
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    print(json.dumps(analyze(Path(sys.argv[1])), ensure_ascii=False))


if __name__ == "__main__":
    main()
