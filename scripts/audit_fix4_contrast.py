#!/usr/bin/env python3
"""WCAG contrast, truncation and tab-layout checks for FIX4.

Combines exact source-palette contrast calculations (same Hsla values as
src/app.rs) with rendered pixel measurements from real Xvfb screenshots:
  * yellow modal Listen button: FIX3 white-on-yellow vs FIX4 dark-on-yellow
  * light/dark sidebar label OCR (no ellipsis on fixed navigation labels)
  * library tabs at 800/600/460: single row at 800/600, no lone trailing tab at 460
No screenshot is synthetic; all pixels come from the app under Xvfb.
"""
from __future__ import annotations

import argparse
import colorsys
import json
import re
import statistics
import subprocess
from pathlib import Path

from PIL import Image


def hsl(h: float, s: float, l: float, a: float = 1.0) -> tuple[float, float, float]:
    r, g, b = colorsys.hls_to_rgb(h, l, s)
    return r, g, b


def blend(fg, bg, alpha):
    if alpha >= 1.0:
        return fg
    return tuple(fg[i] * alpha + bg[i] * (1.0 - alpha) for i in range(3))


def lin(v: float) -> float:
    return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4


def luminance(rgb) -> float:
    r, g, b = rgb
    return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)


def ratio(a, b) -> float:
    la, lb = luminance(a), luminance(b)
    return (max(la, lb) + 0.05) / (min(la, lb) + 0.05)


def hex_rgb(value: str):
    value = value.lstrip("#")
    return tuple(int(value[i:i + 2], 16) / 255.0 for i in (0, 2, 4))


def palette(light: bool):
    def yellow():
        return hsl(0.15556, 1.0, 0.5)
    def accent(l=0.22):
        return hsl(1.0 / 6.0, 1.0, l if light else 0.5)
    def black():
        return hsl(0.0, 0.0, 0.961 if light else 0.0)
    def panel():
        return hsl(0.0, 0.0, 0.961 if light else 0.102)
    def panel2():
        return hsl(0.0, 0.0, 1.0 if light else 0.0706)
    def fg():
        return hsl(0.0, 0.0, 0.102 if light else 0.9)
    def muted():
        c = hsl(0.0, 0.0, 0.4 if light else 1.0)
        return c if light else blend(c, panel(), 0.5)
    def dim():
        return hsl(0.0, 0.0, 0.4 if light else 0.52)
    return {
        "yellow": yellow(), "accent_after": accent(0.22), "accent_before": accent(0.28),
        "black": black(), "panel": panel(), "panel2": panel2(), "fg": fg(),
        "muted": muted(), "dim": dim(), "on_yellow": (0.0, 0.0, 0.0),
        "on_vivid": (0.97, 0.97, 0.97),
    }


def static_measurements() -> list[dict]:
    rows = []

    def add(name, fg, bg, min_ratio, note, source):
        r = ratio(fg, bg)
        passed = r >= min_ratio
        baseline = "FIX3 before" in name
        status = "PASS" if passed else ("BASELINE_FAIL" if baseline else "FAIL")
        rows.append({"name": name, "ratio": round(r, 3), "threshold": min_ratio,
                     "status": status, "note": note, "source": source})

    light = palette(True)
    dark = palette(False)
    add("light modal Listen (FIX3 before)", light["black"], light["yellow"], 4.5,
        "old color_black() = #f5f5f5 text on #ffee00", "source palette")
    add("light modal Listen (FIX4 after)", light["on_yellow"], light["yellow"], 4.5,
        "ON_YELLOW = #000000 text on #ffee00", "source palette")
    add("dark modal Listen (unchanged)", dark["black"], dark["yellow"], 4.5,
        "dark color_black() = #000000 on #ffee00", "source palette")
    add("light accent text on panel (FIX3 before)", light["accent_before"], light["panel"], 4.5,
        "l=0.28 olive on #f5f5f5", "source palette")
    add("light accent text on panel (FIX4 after)", light["accent_after"], light["panel"], 4.5,
        "l=0.22 olive on #f5f5f5", "source palette")
    add("light accent text on white panel2 (FIX3 before)", light["accent_before"], light["panel2"], 4.5,
        "l=0.28 olive on #ffffff", "source palette")
    add("light accent text on white panel2 (FIX4 after)", light["accent_after"], light["panel2"], 4.5,
        "l=0.22 olive on #ffffff", "source palette")
    add("dark accent text on panel (unchanged)", dark["accent_after"], dark["panel"], 4.5,
        "#ffee00 on #1a1a1a", "source palette")
    add("light focus ring on panel (FIX3 before)", light["yellow"], light["panel"], 3.0,
        "yellow focus ring on #f5f5f5", "source palette")
    add("light focus ring on panel (FIX4 after)", light["accent_after"], light["panel"], 3.0,
        "focus_ring_color() dark olive on #f5f5f5", "source palette")
    add("light focus ring on white panel2 (FIX4 after)", light["accent_after"], light["panel2"], 3.0,
        "focus_ring_color() dark olive on #ffffff", "source palette")
    add("dark focus ring on panel2 (unchanged)", dark["yellow"], dark["panel2"], 3.0,
        "dark yellow ring on #121212", "source palette")
    add("light wave inline dark ink on panel (FIX4)", light["fg"], light["panel"], 4.5,
        "wave_ink()/wave_solid_ink() uses color_fg() in light theme", "source palette")
    add("light muted body text on panel", light["muted"], light["panel"], 4.5,
        "color_muted() light l=0.4", "source palette")
    add("light dim secondary text on panel", light["dim"], light["panel"], 4.5,
        "color_dim() light l=0.4", "source palette")
    add("dark muted body text on panel", dark["muted"], dark["panel"], 4.5,
        "dark muted alpha 0.5 blended over panel", "source palette")
    add("dark dim secondary text on panel", dark["dim"], dark["panel"], 4.5,
        "dark color_dim() l=0.52", "source palette")
    # Light feature card white text over opaque 0.32 black overlay on worst bright
    # source gradient primary (l=0.52 yellow/orange) vs card top color.
    bright = hsl(0.13, 0.92, 0.52)
    darkened = blend((0.0, 0.0, 0.0), bright, 0.48)
    add("light feature card white text after 0.48 scrim (worst bright)", light["on_vivid"], darkened, 4.5,
        "white ON_VIVID text over SCRIM_BLACK 0.48 atop l=0.52 gradient", "source palette")
    # Poster hover white icon over SCRIM_BLACK 0.48 over worst-case white cover.
    hovered = blend((0.0, 0.0, 0.0), (1.0, 1.0, 1.0), 0.48)
    add("poster hover white icon on 0.48 scrim (worst white cover)", light["on_vivid"], hovered, 3.0,
        "non-text icon threshold 3:1", "source palette")
    return rows


def yellow_components(path: Path, minarea: int = 1500, miny: int = 80):
    im = Image.open(path).convert("RGB")
    w, h = im.size
    px = im.load()
    seen = set()
    comps = []
    for y in range(miny, h, 2):
        for x in range(0, w, 2):
            r, g, b = px[x, y]
            if not (r > 190 and g > 150 and b < 125) or (x, y) in seen:
                continue
            stack = [(x, y)]
            seen.add((x, y))
            xs, ys = [], []
            while stack:
                cx, cy = stack.pop()
                xs.append(cx)
                ys.append(cy)
                for nx, ny in ((cx + 1, cy), (cx - 1, cy), (cx, cy + 1), (cx, cy - 1)):
                    if 0 <= nx < w and 0 <= ny < h and (nx, ny) not in seen:
                        rr, gg, bb = px[nx, ny]
                        if rr > 190 and gg > 150 and bb < 125:
                            seen.add((nx, ny))
                            stack.append((nx, ny))
            if len(xs) * 4 >= minarea:
                comps.append((len(xs) * 4, min(xs), min(ys), max(xs), max(ys)))
    comps.sort(reverse=True)
    return comps


def measure_listen_button(path: Path) -> dict | None:
    if not path.exists():
        return None
    comps = yellow_components(path)
    if not comps:
        return None
    _, x0, y0, x1, y1 = comps[0]
    im = Image.open(path).convert("RGB")
    crop = im.crop((x0 + 3, y0 + 3, x1 - 2, y1 - 2))
    cols = list(crop.get_flattened_data() if hasattr(crop, "get_flattened_data") else crop.getdata())
    bg = [c for c in cols if c[0] > 190 and c[1] > 150 and c[2] < 125]
    if not bg:
        return None
    bg_med = tuple(statistics.median(c[i] for c in bg) for i in range(3))
    distant = [c for c in cols if sum((c[i] - bg_med[i]) ** 2 for i in range(3)) ** 0.5 > 80]
    fg = tuple(statistics.mean(c[i] for c in distant) for i in range(3)) if distant else bg_med
    r = ratio(tuple(v / 255.0 for v in bg_med), tuple(v / 255.0 for v in fg))
    return {
        "bbox": [x0, y0, x1, y1],
        "background_rgb": [round(v) for v in bg_med],
        "text_rgb": [round(v) for v in fg],
        "contrast": round(r, 3),
        "pixels_sampled": len(distant),
    }


def ocr_text(path: Path, crop=None, psm="6") -> str:
    im = Image.open(path)
    if crop:
        im = im.crop(crop)
        tmp = path.with_name(path.stem + f"-crop-{crop[0]}-{crop[1]}.png")
        im.save(tmp)
        target = tmp
    else:
        target = path
    return subprocess.run(
        ["tesseract", str(target), "stdout", "-l", "rus+eng", "--psm", psm],
        stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True,
    ).stdout


def flatten(text: str) -> str:
    return " ".join(re.findall(r"[a-zа-я0-9]+", text.lower().replace("ё", "е")))


def ocr_boxes(path: Path):
    tsv = subprocess.run(
        ["tesseract", str(path), "stdout", "-l", "rus+eng", "--psm", "11", "tsv"],
        stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True,
    ).stdout
    lines = tsv.splitlines()
    if not lines:
        return []
    header = lines[0].split("\t")
    idx = {k: i for i, k in enumerate(header)}
    out = []
    for row in lines[1:]:
        cols = row.split("\t")
        if len(cols) <= idx.get("text", 0) or not cols[idx["text"]].strip():
            continue
        try:
            out.append({
                "text": cols[idx["text"]].strip(),
                "x": int(cols[idx["left"]]), "y": int(cols[idx["top"]]),
                "w": int(cols[idx["width"]]), "h": int(cols[idx["height"]]),
            })
        except Exception:
            continue
    return out


def layout_checks(capture_dir: Path, theme: str) -> list[dict]:
    rows = []
    if not capture_dir.exists():
        return rows
    home = capture_dir / f"{theme}-1024-home.png"
    if home.exists():
        txt = flatten(ocr_text(home, crop=(0, 0, 230, 480), psm="6"))
        ok = "для вас и тренды" in txt and "книги и подкасты" in txt
        rows.append({
            "name": f"{theme} 1024 sidebar labels full (no truncation)",
            "status": "PASS" if ok else "FAIL",
            "note": "OCR crop x0..230 y0..480: checks full 'Для вас и Тренды' and 'Книги и подкасты'",
            "evidence": str(home),
        })
    for width in (800, 600, 460):
        img = capture_dir / f"{theme}-{width}-library.png"
        if not img.exists():
            continue
        boxes = ocr_boxes(img)
        words = [b for b in boxes if b["x"] > 80 and b["y"] < 240]
        labels = ["Обзор", "Треки", "Плейлисты", "Альбомы", "Артисты", "Подкасты", "История", "Статистика"]
        found = {}
        for label in labels:
            target = flatten(label)
            for b in words:
                if flatten(b["text"]) == target:
                    found[label] = b
                    break
        if width in (800, 600):
            ys = [b["y"] for b in found.values()]
            ok = len(found) >= 7 and (max(ys) - min(ys) <= 16 if ys else False)
            note = f"found={sorted(found)} row_ys={sorted(set(ys))}"
            rows.append({"name": f"{theme} {width} library tabs single row", "status": "PASS" if ok else "FAIL",
                         "note": note, "evidence": str(img)})
        else:
            stat = found.get("Статистика")
            same_row = [label for label, b in found.items()
                        if stat and label != "Статистика" and abs(b["y"] - stat["y"]) <= 8]
            ok = stat is not None and len(same_row) >= 2
            rows.append({
                "name": f"{theme} 460 library tabs wrap without lone Статистика",
                "status": "PASS" if ok else "FAIL",
                "note": f"same_row_with_statistika={same_row} found={sorted(found)}",
                "evidence": str(img),
            })
    return rows


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--fix3-ux-light", type=Path, default=Path("docs/audit-evidence/audit-fixes3-20261228/ux-light/ux"))
    ap.add_argument("--fix4-ux-light", type=Path, default=Path("docs/audit-evidence/audit-fixes4-20261228/ux-light/ux"))
    ap.add_argument("--fix4-light-capture", type=Path, default=Path("docs/audit-evidence/audit-fixes4-20261228/light"))
    ap.add_argument("--fix4-dark-capture", type=Path, default=Path("docs/audit-evidence/audit-fixes4-20261228/dark"))
    ap.add_argument("--out", type=Path, default=Path("docs/audit-evidence/audit-fixes4-20261228/contrast-audit.json"))
    args = ap.parse_args()
    static = static_measurements()
    before = measure_listen_button(args.fix3_ux_light / "track-modal-ocr.png")
    after = measure_listen_button(args.fix4_ux_light / "track-modal-ocr.png")
    rendered = []
    if before:
        rendered.append({
            "name": "rendered light modal Listen button (FIX3 before)",
            "status": "BASELINE_FAIL" if before["contrast"] < 4.5 else "PASS",
            "threshold": 4.5, "measured": before,
        })
    if after:
        rendered.append({
            "name": "rendered light modal Listen button (FIX4 after)",
            "status": "PASS" if after["contrast"] >= 4.5 else "FAIL",
            "threshold": 4.5, "measured": after,
        })
    layouts = []
    layouts.extend(layout_checks(args.fix4_light_capture, "light"))
    layouts.extend(layout_checks(args.fix4_dark_capture, "dark"))
    failures = [r for r in static + rendered + layouts if r["status"] == "FAIL"]
    baseline_failures = [r for r in static + rendered if r["status"] == "BASELINE_FAIL"]
    payload = {
        "static_palette": static,
        "rendered": rendered,
        "layout": layouts,
        "summary": {
            "static_pass": sum(r["status"] == "PASS" for r in static),
            "static_total": len(static),
            "rendered_pass": sum(r["status"] == "PASS" for r in rendered),
            "rendered_total": len(rendered),
            "layout_pass": sum(r["status"] == "PASS" for r in layouts),
            "layout_total": len(layouts),
            "baseline_failures": len(baseline_failures),
            "failures": len(failures),
        },
    }
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(payload, ensure_ascii=False, indent=2))
    lines = ["# FIX4 WCAG/layout contrast audit", "",
             f"Static palette: **{payload['summary']['static_pass']}/{len(static)} PASS**  ",
             f"Rendered pixel checks: **{payload['summary']['rendered_pass']}/{len(rendered)} PASS**  ",
             f"Layout/truncation checks: **{payload['summary']['layout_pass']}/{len(layouts)} PASS**  ",
             f"FIX4 failures: **{len(failures)}** (expected FIX3 baseline fails: {len(baseline_failures)})", "",
             "## Source-palette WCAG ratios", "",
             "| Check | Ratio | Threshold | Status | Note |", "|---|---:|---:|---|---|"]
    for row in static:
        lines.append(f"| {row['name']} | {row['ratio']}:1 | {row['threshold']}:1 | {row['status']} | {row['note']} |")
    lines += ["", "## Rendered pixel checks", ""]
    for row in rendered:
        m = row["measured"]
        lines.append(f"- **{row['name']}**: {m['contrast']}:1 (threshold {row['threshold']}:1) — {row['status']}; "
                     f"bg={m['background_rgb']} text={m['text_rgb']} bbox={m['bbox']} pixels={m['pixels_sampled']}")
    lines += ["", "## Layout / truncation checks", "", "| Check | Status | Note |", "|---|---|---|"]
    for row in layouts:
        lines.append(f"| {row['name']} | {row['status']} | {row['note']} |")
    (args.out.with_suffix(".md")).write_text("\n".join(lines) + "\n")
    print(json.dumps(payload["summary"], ensure_ascii=False, indent=2))
    return 0 if not failures else 1


if __name__ == "__main__":
    raise SystemExit(main())
