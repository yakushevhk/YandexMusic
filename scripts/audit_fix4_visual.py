#!/usr/bin/env python3
"""FIX4 real focus-ring and modal/toast overlap checks (dark + light).

Uses real X11 keyboard focus traversal after clicking Search and real right-click
context menu + modal opening. No AT-SPI claim; assertions use screenshots, OCR,
pixel color clusters and WCAG contrast computations.
"""
from __future__ import annotations

import argparse
import json
import shutil
import statistics
import subprocess
import sys
import time
from argparse import Namespace
from pathlib import Path

from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
from audit_fixes_ui_audit import Audit, xd, run  # noqa: E402
from audit_ux_matrix import UXAudit  # noqa: E402


def wcag_lum(rgb):
    def f(v):
        v = v / 255.0
        return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4
    r, g, b = rgb
    return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b)


def contrast(a, b):
    la, lb = wcag_lum(a), wcag_lum(b)
    return (max(la, lb) + 0.05) / (min(la, lb) + 0.05)


class VisualAudit(UXAudit):
    pass


def launch(binary: Path, out: Path, theme: str, env_patch=None) -> VisualAudit:
    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True)
    ns = Namespace(
        binary=binary, out=out, widths=[1024], theme=theme, language="ru",
        authenticated=True, fixture_track_limit=24, server_flags={},
        settings_patch={}, env_patch=env_patch or {},
    )
    a = VisualAudit(ns)
    a.launch()
    deadline = time.time() + 8.0
    while time.time() < deadline:
        p = a.shot("_ready")
        # Use main-content OCR (exclude sidebar) so the persistent sidebar labels
        # cannot make startup look ready before the page content has loaded.
        t = a.content_ocr(p).lower()
        if "войдите в аккаунт" not in t and any(w in t for w in ("коллекция", "synthetic home", "моя волна", "тренды")):
            break
        time.sleep(0.25)
    return a


def close(a):
    try:
        a.close()
    except Exception:
        pass


def measure_focus(path: Path, theme: str):
    im = Image.open(path).convert("RGB")
    crop = im.crop((0, 100, 204, 230))
    px = crop.load()
    w, h = crop.size
    ring_pixels = []
    for y in range(h):
        for x in range(w):
            r, g, b = px[x, y]
            if theme == "light":
                # focus_ring_color() = hsl(60,100%,22%) ~= #707000
                if 60 <= r <= 150 and abs(r - g) <= 14 and b <= 28:
                    ring_pixels.append((x, y, (r, g, b)))
            else:
                # dark focus ring = #ffee00
                if r > 225 and g > 195 and b < 70:
                    ring_pixels.append((x, y, (r, g, b)))
    if not ring_pixels:
        return {"ring_pixels": 0, "contrast": 0.0, "bbox": None}
    xs = [p[0] for p in ring_pixels]
    ys = [p[1] for p in ring_pixels]
    ring_rgb = tuple(statistics.median(p[2][i] for p in ring_pixels) for i in range(3))
    # Dominant interior highlight background inside ring bounding box, excluding ring/text/icon extremes.
    x0, x1, y0, y1 = min(xs), max(xs), min(ys), max(ys)
    inside = []
    for y in range(y0 + 2, y1 - 1):
        for x in range(x0 + 2, x1 - 1):
            r, g, b = px[x, y]
            if theme == "light":
                if not (60 <= r <= 150 and abs(r - g) <= 14 and b <= 28):
                    if r > 150 and g > 150:
                        inside.append((r, g, b))
            else:
                if not (r > 180 and g > 160 and b < 90):
                    if max(r, g, b) > 18:
                        inside.append((r, g, b))
    if not inside:
        inside = [(245, 245, 245)] if theme == "light" else [(26, 26, 26)]
    bg_rgb = tuple(statistics.median(c[i] for c in inside) for i in range(3))
    return {
        "ring_pixels": len(ring_pixels),
        "ring_rgb": [round(v) for v in ring_rgb],
        "highlight_rgb": [round(v) for v in bg_rgb],
        "contrast": round(contrast(ring_rgb, bg_rgb), 3),
        "bbox": [x0, y0, x1, y1],
    }



def measure_title_contrast(path: Path, target_words=("Synthetic", "Wave", "Tone")):
    tsv = subprocess.run(
        ["tesseract", str(path), "stdout", "-l", "rus+eng", "--psm", "11", "tsv"],
        stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True,
    ).stdout
    lines = tsv.splitlines()
    if not lines:
        return None
    header = lines[0].split("\t")
    idx = {k: i for i, k in enumerate(header)}
    lines_map = {}
    for row in lines[1:]:
        cols = row.split("\t")
        if len(cols) <= idx.get("text", 0) or not cols[idx["text"]].strip():
            continue
        try:
            key = (cols[idx["block_num"]], cols[idx["par_num"]], cols[idx["line_num"]])
            text = cols[idx["text"]].strip()
            left, top, width, height = (int(cols[idx[k]]) for k in ("left", "top", "width", "height"))
            if left < 250:
                continue
            lines_map.setdefault(key, []).append((text, left, top, width, height))
        except Exception:
            continue
    for words in lines_map.values():
        joined = " ".join(w[0] for w in words).lower()
        if all(t.lower() in joined for t in target_words):
            x0 = min(w[1] for w in words)
            y0 = min(w[2] for w in words)
            x1 = max(w[1] + w[3] for w in words)
            y1 = max(w[2] + w[4] for w in words)
            im = Image.open(path).convert("RGB")
            bg_pixels = []
            for x in range(max(0, x0 - 8), min(im.width, x1 + 8)):
                for y in (max(0, y0 - 8), min(im.height - 1, y1 + 8)):
                    bg_pixels.append(im.getpixel((x, y)))
            if not bg_pixels:
                return None
            bg = tuple(statistics.median(c[i] for c in bg_pixels) for i in range(3))
            dark = []
            light = []
            for x in range(x0, x1):
                for y in range(y0, y1):
                    c = im.getpixel((x, y))
                    if contrast(c, bg) > 1.5:
                        if wcag_lum(c) < wcag_lum(bg):
                            dark.append(c)
                        else:
                            light.append(c)
            candidates = dark if len(dark) >= len(light) else light
            if not candidates:
                return None
            fg = tuple(statistics.median(c[i] for c in candidates) for i in range(3))
            return {"bbox": [x0, y0, x1, y1], "bg": [round(v) for v in bg],
                    "fg": [round(v) for v in fg], "contrast": round(contrast(fg, bg), 3),
                    "pixels": len(candidates)}
    return None

def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--binary", type=Path, required=True)
    ap.add_argument("--out", type=Path, required=True)
    args = ap.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    checks = []

    for theme in ("light", "dark"):
        a = launch(args.binary.resolve(), out / f"focus-{theme}", theme)
        try:
            a.click(100, 138, 0.8)  # sidebar Search
            xd(["mousemove", "--window", str(a.wid), "700", "600"])
            time.sleep(0.25)
            for _ in range(5):
                a.key("tab", 0.3)
            p = a.shot("focus-nav")
            shutil.copyfile(p, out / f"focus-{theme}.png")
            m = measure_focus(out / f"focus-{theme}.png", theme)
            ok = m["ring_pixels"] >= 30 and m["contrast"] >= 3.0
            checks.append({
                "id": f"focus-ring-{theme}", "status": "PASS" if ok else "FAIL",
                "assertion": "keyboard-focused sidebar Search shows visible focus ring with >=3:1 contrast",
                "evidence": f"focus-{theme}.png", "detail": m,
            })
            print(f"[{'PASS' if ok else 'FAIL'}] focus-ring-{theme}: {m}")
        finally:
            close(a)

    for theme in ("light", "dark"):
        a = launch(args.binary.resolve(), out / f"toast-modal-{theme}", theme)
        try:
            a.click(100, 420, 1.0)
            p = a.shot("library")
            pos = a.locate_ocr(p, "Synthetic Tone Alpha")
            if pos is not None:
                xd(["windowactivate", str(a.wid)])
                xd(["mousemove", "--window", str(a.wid), str(pos[0]), str(pos[1])])
                xd(["click", "3"])
                time.sleep(0.5)
                p_menu = a.shot("context-menu")
                menu_pos = a.locate_ocr(p_menu, "Добавить в конец очереди")
                if menu_pos is not None:
                    a.click(menu_pos[0], menu_pos[1], 0.45)
                p_notice = a.shot("notice-before-modal")
                t_notice = a.ocr(p_notice)
                row_pos = a.locate_ocr(p_notice, "Synthetic Tone Alpha")
                if row_pos is not None:
                    a.click(row_pos[0], row_pos[1], 0.8)
                p_modal = a.shot("modal-open")
                shutil.copyfile(p_modal, out / f"toast-hidden-under-modal-{theme}.png")
                t_modal = a.ocr(p_modal)
                notice_visible_before = any(w in t_notice.lower() for w in ("добавлен", "конец очереди"))
                modal_open = "текст песни" in t_modal.lower() or "synthetic lyric" in t_modal.lower()
                notice_hidden = not any(w in t_modal.lower() for w in ("добавлен в конец очереди", "конец очереди"))
                ok = notice_visible_before and modal_open and notice_hidden
                checks.append({
                    "id": f"toast-hidden-under-modal-{theme}", "status": "PASS" if ok else "FAIL",
                    "assertion": "queue-end toast is hidden while track modal overlay is open",
                    "evidence": f"toast-hidden-under-modal-{theme}.png",
                    "detail": {"notice_before": notice_visible_before, "modal_open": modal_open,
                               "notice_hidden": notice_hidden},
                })
                print(f"[{'PASS' if ok else 'FAIL'}] toast-hidden-under-modal-{theme}: "
                      f"notice_before={notice_visible_before} modal={modal_open} hidden={notice_hidden}")
        finally:
            close(a)

    # Light active Wave page readability (rendered dark adaptive text on loopback background).
    a = launch(args.binary.resolve(), out / "wave-light", "light",
               env_patch={"YANDEXFAST_TEST_WAVE_LOOPBACK": "1"})
    try:
        a.click(100, 190, 1.0)
        p = a.shot("wave-idle")
        # Restrict to the centered empty-Wave CTA; x>204 also includes the
        # sidebar hover tooltip, which can steal the first OCR match.
        pos = a.locate_ocr(p, "Моя волна", region=(320, 250, 900, 650))
        if pos is not None:
            a.click(pos[0], pos[1], 1.7)
        wave_deadline = time.time() + 5.0
        while True:
            p_wave = a.shot("wave-active-light")
            t_wave = a.ocr(p_wave)
            if "synthetic wave tone" in t_wave.lower() or time.time() >= wave_deadline:
                break
            time.sleep(0.3)
        shutil.copyfile(p_wave, out / "wave-active-light.png")
        # Full-window OCR can drop the active lyric words on the pastel gradient;
        # also OCR an enlarged crop of the lyric block itself.
        wave_img = Image.open(p_wave)
        lyrics_crop = wave_img.crop((
            int(wave_img.width * 0.37), int(wave_img.height * 0.427),
            int(wave_img.width * 0.76), int(wave_img.height * 0.505),
        )).resize((1200, 210))
        lyrics_path = out / "wave-active-light-lyrics.png"
        lyrics_crop.save(lyrics_path)
        t_lyrics = subprocess.run(
            ["tesseract", str(lyrics_path), "stdout", "-l", "rus+eng", "--psm", "6"],
            stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True,
        ).stdout
        m = measure_title_contrast(out / "wave-active-light.png")
        ok = "synthetic wave tone" in t_wave.lower() \
            and "synthetic lyric line alpha" in t_lyrics.lower() \
            and "synthetic lyric line beta" in t_lyrics.lower() \
            and m is not None and m["contrast"] >= 3.0
        checks.append({
            "id": "wave-active-light-contrast", "status": "PASS" if ok else "FAIL",
            "assertion": "active light Wave page renders Synthetic Wave Tone title/lyrics and title contrast >=3:1 (large text)",
            "evidence": "wave-active-light.png", "detail": m,
        })
        print(f"[{'PASS' if ok else 'FAIL'}] wave-active-light-contrast: {m}")
    finally:
        close(a)

    failed = [c for c in checks if c["status"] != "PASS"]
    payload = {
        "binary": str(args.binary.resolve()),
        "binary_sha256": __import__("hashlib").sha256(args.binary.read_bytes()).hexdigest(),
        "pass": len(checks) - len(failed), "fail": len(failed), "total": len(checks),
        "checks": checks,
    }
    (out / "visual-checks.json").write_text(json.dumps(payload, ensure_ascii=False, indent=2))
    lines = ["# FIX4 focus and overlay overlap visual checks", "",
             f"Result: **{payload['pass']} PASS / {len(failed)} FAIL / {len(checks)} checks**", "",
             "| Check | Status | Assertion | Detail | Evidence |", "|---|---|---|---|---|"]
    for c in checks:
        lines.append(f"| {c['id']} | {c['status']} | {c['assertion']} | {str(c['detail']).replace('|', '/')} | {c['evidence']} |")
    (out / "visual-checks.md").write_text("\n".join(lines) + "\n")
    print(f"VISUAL CHECKS: {payload['pass']} PASS / {len(failed)} FAIL / {len(checks)}")
    return 0 if not failed else 1


if __name__ == "__main__":
    raise SystemExit(main())
