#!/usr/bin/env python3
"""Physical re-verification of the three fixed bugs on the exact candidate binary.

Synthetic fixtures only. 1) manual next under repeat-one advances the track,
2) order-driven mutations flush to disk while paused in idle, 3) Alt+Left/Right
global back/forward navigation.
"""
from __future__ import annotations

import argparse
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import evidence_followup as ev  # noqa: E402
from PIL import Image, ImageChops, ImageStat  # noqa: E402


def read_state(sb: ev.Sandbox) -> dict:
    p = sb.home / ".config" / "yandexmusic-blood" / "state.json"
    try:
        return json.loads(p.read_text())
    except Exception:
        return {}


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--work", required=True)
    ap.add_argument("--display", default=":148")
    ap.add_argument("--binary", required=True)
    ap.add_argument("--wgpu-lib", required=True)
    args = ap.parse_args()
    out = Path(args.out).resolve(); out.mkdir(parents=True, exist_ok=True)
    work = Path(args.work).resolve()

    class A:
        pass
    a = A()
    a.out = str(out); a.work = str(work); a.display = args.display
    a.wgpu_lib = args.wgpu_lib; a.blood_binary = args.binary; a.rust_binary = ""
    sb = ev.Sandbox(a)
    checks = []
    try:
        sb.start()
        sb.theme = "dark"
        fixture = Path("fixtures").resolve()
        sb.blood_fixture = fixture
        sb.launch_blood("dark", 1280, 800, fixture)
        time.sleep(1.0)

        def note(name, ok, detail):
            checks.append({"check": name, "status": "PASS" if ok else "FAIL", "detail": detail})
            print(f"{'PASS' if ok else 'FAIL'} {name}: {detail}", flush=True)

        # --- bug 1: manual next under repeat-one must advance to a different track
        ev.start_playing(sb, "blood")
        time.sleep(0.5)
        sb.key("r", 0.3, "blood")  # off -> all
        sb.key("r", 0.5, "blood")  # all -> one
        st0 = read_state(sb)
        cur0 = st0.get("current_index", -1)
        pos0 = st0.get("queue_pos", -1)
        sb.key("n", 1.2, "blood")  # manual next
        # wait for persistence flush of the change
        deadline = time.time() + 3.5
        st1 = {}
        while time.time() < deadline:
            st1 = read_state(sb)
            if st1.get("queue_pos", pos0) != pos0 or st1.get("current_index", cur0) != cur0:
                break
            time.sleep(0.2)
        advanced = st1.get("queue_pos", pos0) != pos0 or st1.get("current_index", cur0) != cur0
        note("repeat-one-manual-next", advanced, f"before pos={pos0} cur={cur0} after pos={st1.get('queue_pos')} cur={st1.get('current_index')}")
        sb.shot(out / "bug1-repeat-one-next.png")

        # --- bug 2: paused idle persistence flush — toggle like while paused, state.json updates
        sb.key("space", 0.6, "blood")  # pause
        st_before = read_state(sb)
        liked_before = list(st_before.get("liked", []))
        mtime_before = (sb.home / ".config" / "yandexmusic-blood" / "state.json").stat().st_mtime
        # unlike the currently playing track via keyboard 'l'? no binding — use context-free like of current via heart click in player
        # simplest deterministic mutation while paused: toggle shuffle ('s') sets persist_dirty
        sh_before = st_before.get("shuffle", False)
        sb.key("s", 0.3, "blood")
        flushed = False
        deadline = time.time() + 4.0
        while time.time() < deadline:
            time.sleep(0.25)
            st_now = read_state(sb)
            if st_now.get("shuffle", sh_before) != sh_before:
                flushed = True
                break
        note("paused-persistence-flush", flushed, f"shuffle {sh_before} -> {read_state(sb).get('shuffle')} within 4s while paused")
        # confirm still paused (no sink input)
        full = sb.check(["pactl", "list", "sink-inputs"])
        corked = "Corked: yes" in full or not full.strip()
        note("paused-no-audio", corked, "sink corked or absent while paused")

        # --- bug 3: Alt+Left / Alt+Right global navigation
        sb.key("ctrl+1", 0.6, "blood")  # home
        sb.key("ctrl+3", 0.6, "blood")  # library
        sb.shot(out / "bug3-library.png")
        lib_bytes = (out / "bug3-library.png").stat().st_size
        sb.key("ctrl+1", 0.6, "blood")  # home again
        # alt+Left should go back to library
        sb.x("key", "--clearmodifiers", "alt+Left", env=sb.app_env("blood"))
        time.sleep(0.8)
        sb.shot(out / "bug3-alt-back.png")
        def mae(pa, pb):
            d = ImageChops.difference(Image.open(pa).convert("RGB"), Image.open(pb).convert("RGB"))
            return sum(ImageStat.Stat(d).mean) / 3.0
        same_as_lib = mae(out / "bug3-library.png", out / "bug3-alt-back.png")
        note("alt-left-back", same_as_lib < 1.0, f"mae vs library={same_as_lib:.2f}")
        # alt+Right should go forward to home again
        sb.x("key", "--clearmodifiers", "alt+Right", env=sb.app_env("blood"))
        time.sleep(0.8)
        sb.shot(out / "bug3-alt-forward.png")
        fwd_diff = mae(out / "bug3-alt-back.png", out / "bug3-alt-forward.png")
        note("alt-right-forward", fwd_diff > 1.0, f"mae back-vs-forward={fwd_diff:.2f}")
    finally:
        sb.stop()
    passed = sum(1 for c in checks if c["status"] == "PASS")
    (out / "three-bugs-verify.json").write_text(json.dumps({
        "generated_at": ev.now_iso(), "binary": args.binary, "checks": checks,
        "pass": passed, "total": len(checks),
    }, indent=2) + "\n")
    print(f"three-bugs verify: {passed}/{len(checks)} PASS", flush=True)
    return 0 if passed == len(checks) else 1


if __name__ == "__main__":
    raise SystemExit(main())
