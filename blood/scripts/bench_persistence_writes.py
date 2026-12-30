#!/usr/bin/env python3
"""Measure coalesced local-state writes during rapid volume changes and physical slider drags."""
from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
import sys
import threading
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import evidence_followup as ev  # noqa: E402


def watch_state(path: Path, seconds: float, out: list[dict]) -> None:
    deadline = time.monotonic() + seconds
    seen = set()
    while time.monotonic() < deadline:
        try:
            st = path.stat()
            key = (st.st_mtime_ns, st.st_ino, st.st_size)
            if key not in seen:
                seen.add(key)
                out.append({"t": round(time.monotonic(), 4), "mtime_ns": st.st_mtime_ns, "ino": st.st_ino, "size": st.st_size})
        except FileNotFoundError:
            pass
        time.sleep(0.008)


def volume_key_burst(sb: ev.Sandbox) -> None:
    env = sb.app_env("blood")
    keys = []
    for _ in range(30):
        keys.extend(["Up", "Down"])
    # Three physical xdotool bursts spread over about a second; each keypress changes volume.
    for part in (keys[:20], keys[20:40], keys[40:]):
        sb.x("key", "--clearmodifiers", *part, env=env)
        time.sleep(0.35)


def slider_drag(sb: ev.Sandbox) -> bool:
    env = sb.app_env("blood")
    sb.activate_app(env)
    ox, oy = sb.window_origin
    # Wide-layout volume slider in the bottom-right player strip.
    y = oy + 727
    x0 = ox + 1168
    sb.x("mousemove", str(x0), str(y), "mousedown", "1", env=env)
    for step in range(18):
        x = x0 - step * 3
        sb.x("mousemove", str(x), str(y), env=env)
        time.sleep(0.035)
    sb.x("mouseup", "1", env=env)
    time.sleep(0.2)
    return True


def run_one(binary: str, scenario: str, display: str, wgpu_lib: str, out: Path, work: Path) -> dict:
    class Args:
        pass
    args = Args()
    args.out = str(out)
    args.work = str(work)
    args.display = display
    args.wgpu_lib = wgpu_lib
    args.blood_binary = binary
    args.rust_binary = ""
    out.mkdir(parents=True, exist_ok=True)
    shared = ev.prepare_shared_fixture(Path(work) / "shared")
    sb = ev.Sandbox(args)
    writes: list[dict] = []
    try:
        sb.start()
        sb.blood_fixture = shared["dir"]
        sb.theme = "dark"
        sb.launch_blood("dark", 1280, 800, shared["dir"])
        state = sb.home / ".config" / "yandexmusic-blood" / "state.json"
        watcher = threading.Thread(target=watch_state, args=(state, 2.7, writes), daemon=True)
        start = time.monotonic()
        watcher.start()
        if scenario == "keyboard_volume_burst":
            volume_key_burst(sb)
        else:
            slider_drag(sb)
        watcher.join(timeout=3.2)
        elapsed = time.monotonic() - start
        time.sleep(0.55)
        final_exists = state.exists()
        final_size = state.stat().st_size if final_exists else 0
        shot = out / f"{scenario}-{Path(binary).parent.name}.png"
        sb.shot(shot)
        return {
            "binary": binary,
            "binary_sha256": hashlib.sha256(Path(binary).read_bytes()).hexdigest(),
            "scenario": scenario,
            "write_events_observed": len(writes),
            "write_events": writes,
            "elapsed_s": round(elapsed, 3),
            "final_state_exists": final_exists,
            "final_state_size": final_size,
            "screenshot": shot.name,
            "passed": final_exists and len(writes) <= 8,
        }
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
    result = {
        "generated_at": ev.now_iso(),
        "method": "poll state.json inode+mtime every 8 ms while sending identical rapid Up/Down volume key bursts; latest also receives a physical bottom-right volume-slider drag",
        "keyboard_volume_burst": {},
        "slider_drag_latest": {},
    }
    for name, binary in (("checkpoint", args.checkpoint_binary), ("latest", args.latest_binary)):
        result["keyboard_volume_burst"][name] = run_one(binary, "keyboard_volume_burst", args.display, args.wgpu_lib, out, work / f"{name}-keys")
        print(f"persistence keys {name}: writes={result['keyboard_volume_burst'][name]['write_events_observed']}", flush=True)
    result["slider_drag_latest"] = run_one(args.latest_binary, "slider_drag", args.display, args.wgpu_lib, out, work / "latest-slider")
    print(f"persistence slider latest: writes={result['slider_drag_latest']['write_events_observed']}", flush=True)
    (out / "persistence-writes.json").write_text(json.dumps(result, indent=2) + "\n")
    # checkpoint is retained as a before/after control even when it demonstrates the pre-fix regression;
    # script success means the final binary stays within the bounded-write target.
    ok = result["keyboard_volume_burst"]["latest"]["passed"] and result["slider_drag_latest"]["passed"]
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
