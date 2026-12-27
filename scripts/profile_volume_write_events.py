#!/usr/bin/env python3
"""Measure settings-file write amplification during a scripted volume burst.

Linux-only diagnostic. It uses low-overhead inotify on the isolated fixture
configuration directory; no real account or external service is involved.
"""

from __future__ import annotations

import argparse
import ctypes
import json
import os
import select
import struct
import subprocess
import sys
import threading
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from ui_fixture_audit import AppHarness, FakeMetadataServer  # noqa: E402

IN_CLOSE_WRITE = 0x8
IN_MOVED_TO = 0x80
IN_CREATE = 0x100


class InotifyMonitor:
    def __init__(self, path: Path):
        self.libc = ctypes.CDLL(None, use_errno=True)
        self.fd = self.libc.inotify_init1(os.O_NONBLOCK)
        if self.fd < 0:
            raise OSError(ctypes.get_errno(), "inotify_init1")
        self.wd = self.libc.inotify_add_watch(self.fd, str(path).encode(), IN_CLOSE_WRITE | IN_MOVED_TO | IN_CREATE)
        if self.wd < 0:
            os.close(self.fd)
            raise OSError(ctypes.get_errno(), "inotify_add_watch")
        self.events: list[tuple[float, int, str]] = []
        self.stopping = False
        self.thread = threading.Thread(target=self._run, daemon=True)
        self.thread.start()

    def _run(self) -> None:
        while not self.stopping:
            ready, _, _ = select.select([self.fd], [], [], 0.025)
            if not ready:
                continue
            while True:
                try:
                    data = os.read(self.fd, 65536)
                except BlockingIOError:
                    break
                if not data:
                    break
                stamp = time.monotonic()
                pos = 0
                while pos + 16 <= len(data):
                    _wd, mask, _cookie, length = struct.unpack_from("iIII", data, pos)
                    name = data[pos + 16:pos + 16 + length].split(b"\0", 1)[0].decode("utf-8", "replace")
                    self.events.append((stamp, mask, name))
                    pos += 16 + length

    def clear(self) -> None:
        self.events.clear()

    def stop(self) -> None:
        self.stopping = True
        self.thread.join(timeout=1)
        os.close(self.fd)


def dispatch_volume_burst(mode: str) -> tuple[float, float, list[float]]:
    started = time.monotonic()
    per_process: list[float] = []
    if mode == "32-separate-processes":
        for _ in range(32):
            key_started = time.monotonic()
            subprocess.run(["xdotool", "key", "ctrl+Up"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=1)
            per_process.append(round((time.monotonic() - key_started) * 1000, 1))
    else:
        key_started = time.monotonic()
        subprocess.run(["xdotool", "key", "--repeat", "32", "--delay", "0", "ctrl+Up"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=3)
        per_process.append(round((time.monotonic() - key_started) * 1000, 1))
    return started, time.monotonic(), per_process


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--mode", choices=["one-xdotool-repeat-process", "32-separate-processes"], default="one-xdotool-repeat-process")
    args = parser.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    h = AppHarness(args.binary.resolve(), out, 1024, 800, "dark", "ru", True, metadata_server=FakeMetadataServer())
    result: dict[str, object] = {"method": "inotify IN_MOVED_TO/IN_CLOSE_WRITE/IN_CREATE on isolated fixture settings.json during ctrl+Up burst", "mode": args.mode}
    monitor: InotifyMonitor | None = None
    try:
        h.launch()
        time.sleep(2.0)
        config = h.tmp / "fixture" / "config" / "yandexfast"
        monitor = InotifyMonitor(config)
        monitor.clear()
        started, input_done, per_process = dispatch_volume_burst(args.mode)
        # Keep collecting briefly after input so delayed writes are not missed.
        time.sleep(0.5)
        events = list(monitor.events)
        settings_moves = [(stamp, mask, name) for stamp, mask, name in events if name == "settings.json" and mask & IN_MOVED_TO]
        settings_close = [(stamp, mask, name) for stamp, mask, name in events if "settings.json" in name and mask & IN_CLOSE_WRITE]
        settings_create = [(stamp, mask, name) for stamp, mask, name in events if "settings.json" in name and mask & IN_CREATE]
        time.sleep(0.3)
        query_started = time.monotonic()
        values = h.slider_values()
        query_ms = (time.monotonic() - query_started) * 1000
        final_volume = values[0][1] if values else None
        result.update({
            "input_dispatch_ms": round((input_done - started) * 1000, 1),
            "per_key_process_ms": per_process,
            "settings_moved_to_count": len(settings_moves),
            "settings_close_write_count": len(settings_close),
            "settings_create_count": len(settings_create),
            "first_settings_move_from_burst_start_ms": round((settings_moves[0][0] - started) * 1000, 1) if settings_moves else None,
            "last_settings_move_from_burst_start_ms": round((settings_moves[-1][0] - started) * 1000, 1) if settings_moves else None,
            "last_settings_move_after_input_ms": round((settings_moves[-1][0] - input_done) * 1000, 1) if settings_moves else None,
            "final_volume": final_volume,
            "terminal_volume_observation_query_ms": round(query_ms, 1),
            "events": [
                {"from_burst_start_ms": round((stamp - started) * 1000, 1), "mask": hex(mask), "name": name}
                for stamp, mask, name in events
            ],
        })
        result["status"] = "PASS" if final_volume is not None and final_volume >= 100.0 else "FAIL"
    finally:
        if monitor is not None:
            monitor.stop()
        h.finish()

    (out / "volume-write-events.json").write_text(json.dumps(result, ensure_ascii=False, indent=2))
    print(json.dumps({key: value for key, value in result.items() if key != "events"}, ensure_ascii=False, indent=2))
    return 0 if result.get("status") == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())
