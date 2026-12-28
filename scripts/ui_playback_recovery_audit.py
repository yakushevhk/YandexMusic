#!/usr/bin/env python3
"""Focused local non-musical playback error/reconnect recovery evidence."""

from __future__ import annotations

import argparse
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from ui_fixture_audit import AppHarness  # noqa: E402


def click_when_present(h: AppHarness, name: str, occurrence: int = 0, timeout: float = 3.0, settle: float = 0.65) -> bool:
    deadline = time.time() + timeout
    while time.time() < deadline:
        if h.mouse_click_object(name, occurrence=occurrence, settle=settle):
            return True
        time.sleep(0.25)
    return False


def stream_error_present(h: AppHarness, timeout: float = 3.0) -> str | None:
    deadline = time.time() + timeout
    while time.time() < deadline:
        names = h.a11y.names() if h.a11y else []
        for name in names:
            if name.startswith(("Поток:", "Stream:", "Не удалось декодировать аудио", "Failed to decode audio")):
                return name
        time.sleep(0.15)
    return None


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/yandexfast"))
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    rows: list[dict[str, object]] = []

    def check(name: str, passed: bool, detail: str, capture: Path | None = None) -> None:
        rows.append({"name": name, "status": "PASS" if passed else "FAIL", "detail": detail, "capture": capture.name if capture else ""})
        print(("PASS" if passed else "FAIL"), name, detail)

    h = AppHarness(args.binary.resolve(), out, 1024, 800, "dark", "ru", True)
    try:
        h.launch()
        audio = h.tmp / "fixture" / "audio" / "tone-alpha.wav"
        original = audio.read_bytes()
        audio.write_bytes(b"deterministic malformed non-audio fixture")
        h.key("ctrl+3", settle=0.8)
        click_when_present(h, "Треки", settle=0.5)
        clicked_error = click_when_present(h, "Мне нравится", occurrence=1, settle=1.2)
        error_name = stream_error_present(h, 3.5)
        error_cap = h.capture("playback-error-malformed-local-fixture")
        check(
            "malformed local fixture surfaces truthful playback error",
            clicked_error and error_name is not None,
            f"clicked={clicked_error} error={error_name!r}",
            error_cap,
        )

        audio.write_bytes(original)
        clicked_recovery = click_when_present(h, "Мне нравится", occurrence=1, settle=1.4)
        position = h.wait_seek_position_above(1.0, timeout=4.0)
        recovery_cap = h.capture("playback-recovered-local-tone")
        check(
            "restored local non-musical WAV reconnects playback after error",
            clicked_recovery and position is not None and position > 1.0,
            f"clicked={clicked_recovery} position={position}",
            recovery_cap,
        )
    finally:
        h.finish()

    counts: dict[str, int] = {}
    for row in rows:
        counts[row["status"]] = counts.get(row["status"], 0) + 1
    payload = {
        "method": "real X11 GPUI app; malformed then restored generated non-musical local WAV; no external media/service",
        "counts": counts,
        "rows": rows,
    }
    (out / "playback-recovery-matrix.json").write_text(json.dumps(payload, ensure_ascii=False, indent=2))
    lines = [
        "# Playback error/reconnect recovery matrix",
        "",
        "Malformed and restored generated non-musical local WAV only; no external media/service.",
        "",
        "| check | status | detail | capture |",
        "|---|---|---|---|",
    ]
    for row in rows:
        lines.append(f"| {row['name']} | {row['status']} | {str(row['detail']).replace('|','/')} | {row['capture']} |")
    lines.append("")
    lines.append(f"Counts: `{json.dumps(counts, sort_keys=True)}`")
    (out / "playback-recovery-matrix.md").write_text("\n".join(lines) + "\n")
    print("COUNTS", counts, "total", len(rows))
    return 1 if counts.get("FAIL") else 0


if __name__ == "__main__":
    raise SystemExit(main())
