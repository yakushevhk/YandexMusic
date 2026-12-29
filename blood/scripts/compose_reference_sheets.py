#!/usr/bin/env python3
"""Compose redacted Blood/reference visual contact sheets using repository evidence only."""
from __future__ import annotations
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[1]
REPO = ROOT.parent
BLOOD = ROOT / "docs/evidence/live-parity-20261229/after/visual-final/blood"
REF = REPO / "docs/screenshots/v1"
OUT = ROOT / "docs/evidence/live-parity-20261229/after/visual-final/reference-sheets"
FONT_REG = ROOT / "fonts/Inter-Regular.ttf"
FONT_MED = ROOT / "fonts/Inter-Medium.ttf"


def font(path: Path, size: int) -> ImageFont.FreeTypeFont:
    return ImageFont.truetype(str(path), size)


def load_ref(name: str) -> Image.Image:
    im = Image.open(REF / name).convert("RGB")
    # Reference captures include the 20px client-side shadow frame; compare logical content.
    if im.size[0] >= 1280 + 40 and im.size[1] >= 800 + 40:
        im = im.crop((20, 20, im.size[0] - 20, im.size[1] - 20))
    return im


def fit(im: Image.Image, width: int = 560) -> Image.Image:
    h = round(im.height * width / im.width)
    return im.resize((width, h), Image.Resampling.LANCZOS)


def sheet(title: str, pairs: list[tuple[str, str, str]], out_name: str) -> Path:
    pad, gap, label_gap = 40, 24, 12
    w = 560
    f_title = font(FONT_MED, 20)
    f_label = font(FONT_REG, 14)
    rows = []
    for label, blood_name, ref_name in pairs:
        b = fit(Image.open(BLOOD / blood_name).convert("RGB"), w)
        r = fit(load_ref(ref_name), w)
        h = max(b.height, r.height)
        rows.append((label, b, r, h))
    height = pad + 24 + sum(20 + label_gap + h + gap for _l, _b, _r, h in rows) + pad - gap
    width = pad * 2 + w * 2 + gap
    canvas = Image.new("RGB", (width, height), "white")
    d = ImageDraw.Draw(canvas)
    y = pad
    d.text((pad, y), title, fill="black", font=f_title)
    y += 24 + 18
    hair = (217, 217, 217)
    for label, b, r, h in rows:
        x1, x2 = pad, pad + w + gap
        d.text((x1, y), f"Blood after — {label}", fill="black", font=f_label)
        d.text((x2, y), "Rust reference — prior authorized synthetic capture", fill="black", font=f_label)
        y_img = y + 20 + label_gap
        for x, im in ((x1, b), (x2, r)):
            canvas.paste(im, (x, y_img))
            d.rectangle((x, y_img, x + im.width - 1, y_img + im.height - 1), outline=hair, width=1)
        y = y_img + h + gap
    OUT.mkdir(parents=True, exist_ok=True)
    path = OUT / out_name
    canvas.save(path, optimize=True)
    return path


def main() -> None:
    made = [
        sheet("Dark theme — key surfaces, logical 1280×800", [
            ("Home / For you", "dark/1280x800-home.png", "11-home-for-you-1280x800.png"),
            ("Collection overview", "dark/1280x800-library.png", "20-1280x800-library-playing-nohover.png"),
            ("Search empty state", "dark/1280x800-search.png", "12-search-empty-1280x800.png"),
            ("Settings", "dark/1280x800-settings.png", "13-settings-1280x800.png"),
            ("Wave", "dark/1280x800-wave.png", "09-wave-playing-1280x800.png"),
        ], "dark-reference-contact-sheet.png"),
        sheet("Light theme — key surfaces, logical 1280×800", [
            ("Home / For you", "light/1280x800-home.png", "40-home-light-ru-1280x800.png"),
            ("Collection overview", "light/1280x800-library.png", "41-library-light-ru-1280x800.png"),
        ], "light-reference-contact-sheet.png"),
    ]
    for p in made:
        print(p)


if __name__ == "__main__":
    main()
