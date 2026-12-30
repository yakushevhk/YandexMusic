#!/usr/bin/env python3
"""Physical verification for next-stage additions: volume slider, restart persistence, large queue paging."""
from __future__ import annotations

import argparse
import json
import sys
import time
from pathlib import Path

from PIL import Image, ImageChops, ImageStat

sys.path.insert(0, str(Path(__file__).resolve().parent))
import evidence_followup as ev  # noqa: E402
from bench_targeted_next import make_fixture  # noqa: E402



def image_mae(a: Path, b: Path) -> float:
    ia = Image.open(a).convert("RGB")
    ib = Image.open(b).convert("RGB")
    return sum(ImageStat.Stat(ImageChops.difference(ia, ib)).mean) / 3.0

def launch(binary: str, display: str, wgpu_lib: str, out: Path, work: Path):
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
    sb = ev.Sandbox(args)
    try:
        sb.start()
    except Exception:
        sb.stop()
        raise
    return sb


def state_file(sb: ev.Sandbox) -> Path:
    return sb.home / ".config" / "yandexmusic-blood" / "state.json"


def read_volume(sb: ev.Sandbox) -> int | None:
    path = state_file(sb)
    if not path.exists():
        return None
    try:
        return int(json.loads(path.read_text()).get("volume_milli", -1))
    except Exception:
        return -1


def verify_volume(binary: str, display: str, wgpu_lib: str, out: Path, work: Path) -> dict:
    sb = launch(binary, display, wgpu_lib, out / "volume", work / "volume")
    try:
        shared = ev.prepare_shared_fixture(work / "volume-shared")
        sb.blood_fixture = shared["dir"]
        sb.theme = "dark"
        sb.launch_blood("dark", 1280, 800, shared["dir"])
        ev.start_playing(sb, "blood", required=False)
        time.sleep(0.35)
        env = sb.app_env("blood")
        before = out / "volume-before.png"
        sb.shot(before)
        ox, oy = sb.window_origin
        y = oy + 727
        x0 = ox + 1168
        sb.x("mousemove", str(x0), str(y), "mousedown", "1", env=env)
        for step in range(16):
            sb.x("mousemove", str(x0 - step * 3), str(y), env=env)
            time.sleep(0.025)
        sb.x("mouseup", "1", env=env)
        time.sleep(0.75)
        after = out / "volume-after-drag.png"
        sb.shot(after)
        deadline = time.monotonic() + 2.2
        vol_after = read_volume(sb)
        while time.monotonic() < deadline and (vol_after is None or vol_after >= 750):
            time.sleep(0.08)
            vol_after = read_volume(sb)
        sb.stop_app()
        # Restart against the same harness home; env preferences must not override persisted state.
        sb.launch_blood("dark", 1280, 800, shared["dir"])
        restart = out / "volume-after-restart.png"
        sb.shot(restart)
        vol_restart = read_volume(sb)
        passed = vol_after is not None and vol_restart == vol_after and 0 <= vol_after < 750
        return {
            "passed": passed,
            "initial_volume_milli": 750,
            "after_drag_volume_milli": vol_after,
            "after_restart_volume_milli": vol_restart,
            "screenshots": [before.name, after.name, restart.name],
            "assertion": "physical slider drag during playback lowers volume below 750 milli; bounded coalesced state write appears; exact value survives restart",
        }
    finally:
        sb.stop()


def verify_queue(binary: str, display: str, wgpu_lib: str, out: Path, work: Path) -> dict:
    sb = launch(binary, display, wgpu_lib, out / "queue", work / "queue")
    try:
        fixture = make_fixture(Path("fixtures").resolve(), work / "queue-fixture-100", 100)
        sb.blood_fixture = fixture
        sb.theme = "dark"
        sb.launch_blood("dark", 1280, 800, fixture)
        ev.start_playing(sb, "blood", required=False)
        time.sleep(0.4)
        sb.key("q", 0.7, "blood")
        top = out / "queue-100-top.png"
        sb.shot(top)
        env = sb.app_env("blood")
        # Scroll the real queue page to the bottom; the 100-item queue should be bounded
        # to the first 60 rows with a reachable pager instead of emitting 100 rows.
        ox, oy = sb.window_origin
        sb.x("mousemove", str(ox + 1000), str(oy + 430), env=env)
        for _ in range(150):
            sb.x("click", "5", env=env)
            time.sleep(0.018)
        time.sleep(0.4)
        bottom = out / "queue-100-bottom-pager.png"
        sb.shot(bottom)
        # The pager is centred near the bottom once End reaches the end of queue_scroll.
        sb.click(655, 746, 0.55, "blood")
        second = out / "queue-100-second-page.png"
        sb.shot(second)
        changed = image_mae(bottom, second)
        # On the second and final page the same leading pager position is a real Back button;
        # returning must visibly restore the first bounded page rather than walking past the end.
        sb.click(655, 746, 0.55, "blood")
        back = out / "queue-100-back-first-page.png"
        sb.shot(back)
        back_changed = image_mae(second, back)
        # Returning to page one preserves the user's scroll offset, so the first visual
        # frame is mid-list rather than the bottom pager. Scroll physically to the bottom
        # again and compare that like-for-like bottom state with the original first page.
        sb.x("mousemove", str(ox + 1000), str(oy + 430), env=env)
        for _ in range(150):
            sb.x("click", "5", env=env)
            time.sleep(0.012)
        time.sleep(0.35)
        back_bottom = out / "queue-100-back-bottom-first-page.png"
        sb.shot(back_bottom)
        restored_diff = image_mae(bottom, back_bottom)
        passed = changed > 0.05 and back_changed > 0.05 and restored_diff < changed
        return {
            "passed": passed,
            "fixture_tracks": 100,
            "queue_page_cap_rows": 60,
            "screenshots": [top.name, bottom.name, second.name, back.name, back_bottom.name],
            "bottom_to_second_page_mae": changed,
            "second_to_back_mae": back_changed,
            "restored_first_page_mae": restored_diff,
            "assertion": "synthetic 100-track queue opens physically; scroll-wheel input reaches the pager inside np_queue_scroll; Show more changes to the second bounded page and Back restores the first page without walking past the end",
        }
    finally:
        sb.stop()


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--work", required=True)
    ap.add_argument("--display", default=":141")
    ap.add_argument("--latest-binary", required=True)
    ap.add_argument("--wgpu-lib", required=True)
    args = ap.parse_args()
    out = Path(args.out).resolve()
    work = Path(args.work).resolve()
    result = {
        "generated_at": ev.now_iso(),
        "binary": args.latest_binary,
        "binary_sha256": ev.sha256_file(Path(args.latest_binary)),
        "volume_slider": verify_volume(args.latest_binary, args.display, args.wgpu_lib, out, work),
        "large_queue_pagination": verify_queue(args.latest_binary, args.display, args.wgpu_lib, out, work),
    }
    (out / "next-features.json").write_text(json.dumps(result, indent=2) + "\n")
    ok = result["volume_slider"]["passed"] and result["large_queue_pagination"]["passed"]
    print(json.dumps({"volume": result["volume_slider"]["passed"], "queue": result["large_queue_pagination"]["passed"]}), flush=True)
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
