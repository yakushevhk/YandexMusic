#!/usr/bin/env python3
"""Owner acceptance geometry/reference matrix using deterministic synthetic fixtures."""

from __future__ import annotations

import argparse
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from ui_fixture_audit import AppHarness, FakeMetadataServer  # noqa: E402
from ui_polish_audit import has_name, window_geometry  # noqa: E402

SCREENS = [
    ("home", "ctrl+1", "Тренды", None),
    ("wave", "ctrl+2", "Настроить", "Тренды"),
    ("library", "ctrl+3", "Обзор", None),
    ("search", "ctrl+f", "Трек, альбом, исполнитель", None),
    ("chart", "ctrl+4", "Synthetic Fixture — Synthetic Chart Tone", None),
    ("settings", "ctrl+5", "Включить lite-версию", None),
    ("stations", "ctrl+6", "Synthetic Station", None),
]


def click_when_present(h: AppHarness, name: str, occurrence: int = 0, timeout: float = 3.0, settle: float = 0.65) -> bool:
    deadline = time.time() + timeout
    while time.time() < deadline:
        if h.mouse_click_object(name, occurrence=occurrence, settle=settle):
            return True
        time.sleep(0.25)
    return False


def wait_name(h: AppHarness, name: str, timeout: float = 2.5) -> bool:
    deadline = time.time() + timeout
    while time.time() < deadline:
        if has_name(h, name, 0.05):
            return True
        time.sleep(0.15)
    return False


def focused_names(h: AppHarness) -> list[str]:
    assert h.a11y is not None
    return [row.name for row in h.a11y.snapshot() if row.name and "focused" in row.states]


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/yandexfast"))
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    root = args.out.resolve()
    root.mkdir(parents=True, exist_ok=True)
    rows: list[dict[str, object]] = []

    def add(theme: str, width: int, screen: str, check: str, passed: bool, detail: str, capture: Path | None = None) -> None:
        rows.append({
            "theme": theme,
            "width": width,
            "screen": screen,
            "check": check,
            "status": "PASS" if passed else "FAIL",
            "detail": detail,
            "capture": str(capture.relative_to(root)) if capture else "",
        })
        print(("PASS" if passed else "FAIL"), theme, width, screen, check, detail)

    for theme in ("dark", "light"):
        metadata = FakeMetadataServer()
        h = AppHarness(
            args.binary.resolve(), root / theme, 1024, 800, theme, "ru", True,
            metadata_server=metadata, progressive_audio=True,
        )
        try:
            h.launch()
            for width, height, compact in ((1024, 800, False), (1280, 800, False), (1440, 900, False), (600, 520, True)):
                h.resize_to(width, height, settle=0.75)
                geom = window_geometry(h)
                nav_extent = h.object_extents("Коллекция")
                nav_rel = None
                if nav_extent:
                    nav_rel = (nav_extent[0] - geom.get("X", 0), nav_extent[1] - geom.get("Y", 0), nav_extent[2], nav_extent[3])
                # Canonical expanded nav rows are 192x48 inside the intentional 204 px sidebar.
                # Compact widths intentionally collapse the sidebar; the exact extents are still raw evidence.
                if compact:
                    nav_ok = nav_rel is not None and nav_rel[2] <= 192 and geom.get("WIDTH", 0) >= width
                    expected = "compact sidebar/nav geometry remains inside window"
                else:
                    nav_ok = nav_rel is not None and abs(nav_rel[2] - 192) <= 3 and abs(nav_rel[3] - 48) <= 3
                    expected = "canonical expanded nav row 192x48 inside intentional 204 px sidebar"
                add(theme, width, "shell", "sidebar geometry", nav_ok, f"geom={geom.get('WIDTH')}x{geom.get('HEIGHT')} nav={nav_rel}; {expected}")

                for screen, shortcut, marker, forbidden in SCREENS:
                    h.key(shortcut, settle=0.65)
                    cap = h.capture(f"{width}x{height}-{screen}")
                    marker_visible = wait_name(h, marker, 2.5)
                    forbidden_visible = has_name(h, forbidden, 0.05) if forbidden else False
                    nodes = len(h.a11y.names()) if h.a11y else 0
                    route_ok = marker_visible and nodes > 10 and not forbidden_visible
                    add(theme, width, screen, "route renders", route_ok, f"marker={marker!r} visible={marker_visible} forbidden={forbidden!r}:{forbidden_visible} nodes={nodes}", cap)

                # Physical keyboard focus is part of the same scenario rather than a scanner-only claim.
                h.key("ctrl+1", settle=0.35)
                h.key("tab", settle=0.35)
                focus = focused_names(h)
                cap = h.capture(f"{width}x{height}-keyboard-focus")
                add(theme, width, "shell", "keyboard focus visible", bool(focus), f"focused={focus[:3]}", cap)

            # Player and play-queue geometry at canonical 1024 width with local non-musical fixture playback.
            h.resize_to(1024, 800, settle=0.7)
            h.key("ctrl+3", settle=1.0)
            click_when_present(h, "Треки", settle=0.6)
            # A small scroll forces AccessKit to refresh row extents after the compact-to-wide resize;
            # without it AT-SPI can lag the newly laid out library surface even though pixels are correct.
            h.scroll(5, clicks=2, settle=0.4)
            h.scroll(4, clicks=2, settle=0.6)
            row_clicked = click_when_present(h, "Мне нравится", occurrence=1, settle=2.0)
            liked_clicked = row_clicked
            position = h.wait_seek_position_above(1.0, timeout=5.0)
            player_cap = h.capture("1024-player-local-tone")
            next_extent = h.object_extents("Следующий трек")
            geom = window_geometry(h)
            next_rel = None
            player_ok = False
            if next_extent:
                next_rel = (next_extent[0] - geom.get("X", 0), next_extent[1] - geom.get("Y", 0), next_extent[2], next_extent[3])
                # Canonical player strip is 80 px high; transport controls must be inside that bottom strip.
                player_ok = next_rel[1] >= geom.get("HEIGHT", 800) - 96 and next_rel[1] + next_rel[3] <= geom.get("HEIGHT", 800)
            add(theme, 1024, "player", "local tone playback and bottom-strip geometry", liked_clicked and position is not None and position > 1.0 and player_ok, f"liked-hero-click={liked_clicked} position={position} next={next_rel} height={geom.get('HEIGHT')}", player_cap)
            h.key("escape", settle=0.35)
            h.key("ctrl+q", settle=0.7)
            queue_cap = h.capture("1024-play-queue")
            queue_names = h.a11y.names() if h.a11y else []
            queue_rows = [name for name in queue_names if "Synthetic Fixture —" in name]
            queue_visible = bool(queue_rows)
            add(theme, 1024, "play queue", "play queue opens over the same player scenario", queue_visible, f"visible={queue_visible} rows={len(queue_rows)}", queue_cap)
            h.key("escape", settle=0.4)

            # Playlist and artist detail captures use deterministic fixture objects and complete the owner screen list.
            h.key("ctrl+3", settle=0.5)
            click_when_present(h, "Плейлисты", settle=0.5)
            h.scroll(5, clicks=4, settle=0.4)
            card = next((name for name in h.a11y.names() if "Synthetic Fixture Playlist" in name and "7" in name), None) if h.a11y else None
            playlist_clicked = click_when_present(h, card, settle=0.9) if card else False
            playlist_cap = h.capture("1024-playlist-detail")
            playlist_ok = playlist_clicked and has_name(h, "Слушать", 0.6)
            add(theme, 1024, "playlist", "playlist detail route and controls", playlist_ok, f"card={card!r} clicked={playlist_clicked}", playlist_cap)
            click_when_present(h, "Назад", settle=0.5)
            click_when_present(h, "Артисты", settle=0.5)
            artist_card = next((name for name in h.a11y.names() if name.startswith("Synthetic Fixture,")), None) if h.a11y else None
            artist_clicked = click_when_present(h, artist_card, settle=0.8) if artist_card else False
            artist_cap = h.capture("1024-artist-detail")
            artist_ok = artist_clicked and has_name(h, "Слушать", 0.6)
            add(theme, 1024, "artists", "artist detail route and controls", artist_ok, f"card={artist_card!r} clicked={artist_clicked}", artist_cap)
        finally:
            h.finish()

        # Onboarding is a separate first-run fixture scenario in each theme.
        onboarding = AppHarness(args.binary.resolve(), root / f"{theme}-onboarding", 1024, 800, theme, "ru", True, show_onboarding=True)
        try:
            onboarding.launch()
            cap = onboarding.capture(f"{theme}-1024-onboarding")
            visible = has_name(onboarding, "Понятно, начать", 0.8) or has_name(onboarding, "Начать", 0.4)
            from PIL import Image, ImageStat
            modal = Image.open(cap).convert("L").crop((280, 290, 760, 480))
            mean = round(float(ImageStat.Stat(modal).mean[0]), 1)
            theme_ok = mean < 110.0 if theme == "dark" else mean > 145.0
            add(theme, 1024, "onboarding", "first-run onboarding dialog and theme color", visible and theme_ok, f"visible={visible} modal-luminance={mean}", cap)
        finally:
            onboarding.finish()

    counts: dict[str, int] = {}
    for row in rows:
        counts[row["status"]] = counts.get(row["status"], 0) + 1
    payload = {
        "method": "real X11 GPUI app; physical keyboard/mouse; AT-SPI extents/focus; generated non-musical audio and loopback metadata only",
        "canonical_reference": {
            "expanded_sidebar_width_px": 204,
            "expanded_nav_row_px": [192, 48],
            "compact_sidebar_width_px": 72,
            "player_strip_height_px": 80,
            "home_hero": "desktop 56vh/min500; compact 42vh clamp 180-280",
        },
        "counts": counts,
        "rows": rows,
    }
    root.mkdir(parents=True, exist_ok=True)
    (root / "owner-geometry-matrix.json").write_text(json.dumps(payload, ensure_ascii=False, indent=2))
    lines = [
        "# Owner acceptance geometry/reference matrix",
        "",
        "Real Linux X11 GPUI evidence; loopback synthetic fixtures only. Canonical reference: sidebar 204/72, nav row 192×48, player strip 80, home hero desktop 56vh/min500 and compact 42vh clamp 180-280.",
        "",
        "| theme | width | screen | check | status | detail | capture |",
        "|---|---:|---|---|---|---|---|",
    ]
    for row in rows:
        detail = str(row["detail"]).replace("|", "/")
        lines.append(f"| {row['theme']} | {row['width']} | {row['screen']} | {row['check']} | {row['status']} | {detail} | {row['capture']} |")
    lines.append("")
    lines.append(f"Counts: `{json.dumps(counts, sort_keys=True)}`")
    (root / "owner-geometry-matrix.md").write_text("\n".join(lines) + "\n")
    print("COUNTS", counts, "total", len(rows))
    return 1 if counts.get("FAIL") else 0


if __name__ == "__main__":
    raise SystemExit(main())
