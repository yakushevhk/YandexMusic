#!/usr/bin/env python3
"""Build the Blood icon atlas from the official 5.133.2 sprite.svg.

Usage:
  python3 blood/scripts/generate_icon_atlas.py <path-to-official/sprite.svg>

The generated PNG (2048x1024, 16x8 cells of 128px, 96px glyphs) and the
companion Blood lookup table are committed; runtime only loads the PNG via
ImageIO into the Metal icon texture.
"""
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
CELL = 128
GLYPH = 96
COLS = 16
ROWS = 8

ICONS = [
    # navigation & chrome
    "navigationSearch_xs", "navigationMyVibe_xs", "navigationMyVibeNDA_xs",
    "navigationForYouAndTrends_xs", "navigationForYouAndTrends_selected_xs",
    "navigationCollection_xs", "navigationCollection_selected_xs",
    "navigationNonMusic_xs", "navigationNonMusic_selected_xs",
    "navigationPlus_xs",
    "settings_xs", "settings_xxs", "home_m", "home_selected_m",
    "collections_m", "collections_selected_m", "history_m", "search_xs",
    "search_m", "search_selected_m", "vibe_xxs",
    # brand / utility
    "musicLogo", "musicLogoLeftRu", "musicLogoLeftEn", "musicLogoCenterRu",
    "plus", "plusOutlined", "add_xxs", "add_xxxs", "close_xs", "close_xxs",
    "check_xs", "check_xxs", "filter_xs", "info_xxs", "exclamation_xs",
    "exclamation_xxs", "attention_xxl", "arrowLeft_xs", "arrowRight_xs",
    "arrowRight_xxs", "arrowDown_xs", "menuArrow_xxs", "reset_xxs",
    "reset_xxxs", "chain_xs", "share_xxs", "link_xxs", "edit_xxs",
    "pencil_xxs", "gift_xxs", "crown_xxs", "lock_xs", "unpin_xxs",
    "pin_xs", "pin_filled_xs", "pin_xxs", "download_xxs", "download_l",
    "downloaded_xxs", "dragDots_xxs", "fullscreen_xs", "crown_xxs", # player & transport
    "play_xs", "play_xxs", "play_m", "play_filled_xs", "pause_xs", "pause_xxs", "pause_filled_xs", "playVibe_s", "pauseVibe_s",
    "previous_xs", "next_xs", "rewindBackwards_xs", "rewindForward_xs",
    "shuffle_xs", "shuffle_xxs", "repeat_xs", "repeat_one_xs",
    "repeat_infinity_xs", "repeat_infinity_one_xs",
    "like_xs", "like_xxs", "like_m", "liked_xs", "liked_xxs", "liked_m",
    "likeVariant_xxs", "likedVariant_xxs", "dislike_xs", "dislike_xxs",
    "disliked_xs", "disliked_xxs", "thumbUp_xs", "thumbDown_xs",
    "volume_xs", "volumeOff_xs", "playQueue_xs", "playQueue_xxs",
    "playQueue_m", "lyrics_xxs", "syncLyrics_xs", "syncLyrics_xxs",
    "syncLyrics_m", "more_xs", "more_xxs", "more_m", "explicit_xs", "explicit_xxs", "explicit_s", "explicit_xxxs",
    "playNext_xxs", "playLast_xxs", "listen_xxxs",
    # charts / status
    "chartUp_xxs", "chartDown_xxs", "chartNew_xxs", "chartSame_xxs",
    "lightning_xxs", "offline_xxl", "unavailable_xs", "unavailable_xl",
    "note_xs", "note_xxs",
]


def main():
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    sprite = Path(sys.argv[1]).read_text(encoding="utf-8")
    symbols = {m.group(1): m.group(0) for m in re.finditer(r'<symbol\b[^>]*\bid="([^"]+)"[^>]*>.*?</symbol>', sprite, re.S)}
    # de-dup while preserving order
    seen = set()
    names = [n for n in ICONS if n not in seen and not seen.add(n) and n in symbols]
    missing = [n for n in ICONS if n not in symbols]
    if missing:
        print("missing symbols:", missing, file=sys.stderr)
    if len(names) > COLS * ROWS:
        raise SystemExit(f"too many icons: {len(names)}")
    atlas = Image.new("RGBA", (COLS * CELL, ROWS * CELL), (255, 255, 255, 0))
    out_dir = ROOT / "blood" / "assets" / "icons"
    out_dir.mkdir(parents=True, exist_ok=True)
    table = []
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        for idx, name in enumerate(names):
            block = symbols[name]
            attrs = block[block.find("<symbol"):block.find(">") + 1]
            vb = re.search(r'viewBox="([^"]+)"', attrs)
            vb = vb.group(1) if vb else "0 0 24 24"
            body = block[block.find(">") + 1:block.rfind("</symbol>")]
            # symbols use currentColor; render as opaque white alpha mask
            body = body.replace("currentColor", "#ffffff")
            if name == "musicLogo":
                # The symbol has a filled background disc plus the note mark;
                # keep only the note mark so it tints cleanly in the UI.
                body = re.sub(r'<path[^>]*var\(--ym-logo[^>]*/>', '', body)
            svg = (f'<svg xmlns="http://www.w3.org/2000/svg" width="{GLYPH}" height="{GLYPH}" '
                   f'viewBox="{vb}" fill="#ffffff">{body}</svg>')
            svg_path = tmp / f"{name}.svg"
            png_path = tmp / f"{name}.png"
            svg_path.write_text(svg, encoding="utf-8")
            subprocess.run(["sips", "-s", "format", "png", str(svg_path), "--out", str(png_path)],
                           check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            glyph = Image.open(png_path).convert("RGBA")
            alpha = glyph.getchannel("A")
            mask = Image.new("RGBA", glyph.size, (255, 255, 255, 0))
            mask.putalpha(alpha)
            col, row = idx % COLS, idx // COLS
            ox = col * CELL + (CELL - glyph.width) // 2
            oy = row * CELL + (CELL - glyph.height) // 2
            atlas.alpha_composite(mask, (ox, oy))
            table.append((name, col, row))
    atlas.save(out_dir / "icons.png", optimize=True)
    # Blood mapping source
    lines = [
        "/// Generated by blood/scripts/generate_icon_atlas.py from official 5.133.2 sprite.svg.",
        "/// Do not edit by hand; regenerate after changing the curated icon list.",
        "namespace bloodmusic",
        "",
        f"pub const ICON_CELL: f32 = {CELL}.0",
        "",
        "pub struct IconCell {",
        "    pub name: str",
        "    pub col: u64",
        "    pub row: u64",
        "}",
        "",
        f"const ICON_CELLS: [IconCell; {len(table)}] = [",
    ]
    for name, col, row in table:
        lines.append(f'    IconCell {{ name: "{name}", col: {col}u64, row: {row}u64 }},')
    lines += [
        "]",
        "",
        "/// Returns (atlas_u, atlas_v, cell_size) for a symbol id, or None.",
        "pub fn icon_cell(name: str) -> Option<(f32, f32, f32)> {",
        "    for cell in ICON_CELLS {",
        "        if cell.name == name {",
        f"            return Option.Some((cell.col.to_f32() * ICON_CELL, cell.row.to_f32() * ICON_CELL, ICON_CELL))",
        "        }",
        "    }",
        "    Option.None",
        "}",
        "",
    ]
    (ROOT / "blood" / "app" / "icon_atlas.blood").write_text("\n".join(lines), encoding="utf-8")
    print(f"icons: {len(table)} -> {out_dir / 'icons.png'} ({atlas.size[0]}x{atlas.size[1]})")


if __name__ == "__main__":
    main()
