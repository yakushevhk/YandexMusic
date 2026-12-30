#!/usr/bin/env python3
"""Supplemental exact 1024x640 physical responsive check for the final Blood binary."""
from __future__ import annotations

import argparse
import json
import sys
import time
from pathlib import Path

from PIL import Image, ImageChops, ImageStat

sys.path.insert(0, str(Path(__file__).resolve().parent))
import evidence_followup as ev  # noqa: E402


def mae(a: Path, b: Path) -> float:
    ia = Image.open(a).convert("RGB")
    ib = Image.open(b).convert("RGB")
    if ia.size != ib.size:
        return 255.0
    return sum(ImageStat.Stat(ImageChops.difference(ia, ib)).mean) / 3.0


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--work", required=True)
    ap.add_argument("--display", required=True)
    ap.add_argument("--wgpu-lib", required=True)
    ap.add_argument("--blood-binary", required=True)
    args = ap.parse_args()
    out = Path(args.out).resolve()
    work = Path(args.work).resolve()
    shared = ev.prepare_shared_fixture(work)
    sb = ev.Sandbox(args)
    rows = []
    try:
        sb.start()
        sb.blood_fixture = shared["dir"]
        sb.theme = "dark"
        sb.launch_blood("dark", 1024, 640, shared["dir"])

        def shot(name: str) -> Path:
            p = out / name
            sb.shot(p)
            return p

        def add(control: str, action: str, ok: bool, detail: str, before: Path, after: Path) -> None:
            rows.append({
                "area": "responsive/1024x640",
                "control": control,
                "action": action,
                "status": "PASS" if ok else "FAIL",
                "detail": detail,
                "before": before.name,
                "after": after.name,
            })

        home = shot("01-home-dark.png")
        sb.click(120, 371, 0.55, "blood")
        library = shot("02-library-dark.png")
        d = mae(home, library)
        add("sidebar Collection", "click sidebar Collection at exact 1024x640", d > 1.0, f"content changed MAE {d:.3f}", home, library)

        sb.key("ctrl+f", 0.25, "blood")
        sb.type_text("tone", 0.95, "blood")
        search = shot("03-search-results-dark.png")
        crop = Image.open(search).convert("RGB").crop((230, 120, 990, 610))
        stat = ImageStat.Stat(crop)
        bright = sum(1 for r, g, b in crop.getdata() if max(r, g, b) > 70) / max(1, crop.width * crop.height)
        add("search input/results", "Ctrl+F then type tone at exact 1024x640", bright > 0.01, f"result crop bright fraction {bright:.5f}, mean {stat.mean}", library, search)

        sb.key("ctrl+1", 0.35, "blood")  # leave the focused search field before testing the global plain-letter shortcut
        sb.key("t", 0.55, "blood")
        light = shot("04-light.png")
        px = Image.open(light).convert("RGB").getpixel((80, 400))
        add("theme shortcut", "press T at exact 1024x640", sum(px) > 500, f"sidebar background pixel {px}", search, light)

        sb.key("ctrl+b", 0.45, "blood")
        rail = shot("05-collapsed-light.png")
        d = mae(light, rail)
        add("collapse sidebar", "press Ctrl+B at exact 1024x640", d > 0.1, f"layout changed MAE {d:.3f}", light, rail)

        passed = sum(1 for r in rows if r["status"] == "PASS")
        result = {
            "generated_at": ev.now_iso(),
            "window_size": "1024x640 exact total X11 window (physical control evidence; visual-final separately has logical cropped size)",
            "blood_binary": str(Path(args.blood_binary).resolve()),
            "blood_binary_sha256": ev.sha256_file(Path(args.blood_binary)),
            "total": len(rows),
            "passed": passed,
            "failed": len(rows) - passed,
            "records": rows,
        }
        out.mkdir(parents=True, exist_ok=True)
        (out / "responsive-1024x640.json").write_text(json.dumps(result, indent=2) + "\n")
        print(json.dumps({"total": len(rows), "passed": passed, "failed": len(rows) - passed}))
        return 0 if passed == len(rows) else 1
    finally:
        sb.stop()


if __name__ == "__main__":
    raise SystemExit(main())
