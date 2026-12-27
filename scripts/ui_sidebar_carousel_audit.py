#!/usr/bin/env python3
"""Focused local sidebar-reorder, context-menu-cancel and carousel-boundary audit."""

from __future__ import annotations

import argparse
import json
import shutil
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from ui_fixture_audit import AppHarness, FakeMetadataServer  # noqa: E402
from ui_polish_audit import ensure_visible  # noqa: E402

NAV_LABELS = ["Поиск", "Моя волна", "Для вас и Тренды", "Книги и подкасты", "Коллекция"]
KEY_BY_LABEL = {
    "Поиск": "search",
    "Моя волна": "wave",
    "Для вас и Тренды": "home",
    "Книги и подкасты": "nonmusic",
    "Коллекция": "library",
}
DEFAULT_ORDER = ["search", "wave", "home", "nonmusic", "library"]


def has_name(h: AppHarness, name: str, timeout: float = 0.5) -> bool:
    deadline = time.time() + timeout
    while time.time() < deadline:
        if name in h.a11y.names():  # type: ignore[union-attr]
            return True
        time.sleep(0.1)
    return name in h.a11y.names()  # type: ignore[union-attr]


def sidebar_order(h: AppHarness) -> list[str]:
    order: list[str] = []
    for row in h.a11y.snapshot():  # type: ignore[union-attr]
        key = KEY_BY_LABEL.get(row.name)
        if key and key not in order:
            order.append(key)
    return order


def enabled(h: AppHarness, name: str, occurrence: int = 0) -> bool:
    states = h.control_states(name, occurrence=occurrence)
    return "enabled" in states and "sensitive" in states


def open_advanced(h: AppHarness) -> None:
    h.key("ctrl+5", settle=0.7)
    if not has_name(h, "Раздел ниже", 0.2):
        h.mouse_click_object("Дополнительные настройки", settle=0.7)


def keyboard_activate_first_sidebar_down(h: AppHarness) -> tuple[bool, str]:
    for _ in range(18):
        h.key("tab", settle=0.08)
        focused = [row for row in h.a11y.snapshot() if "focused" in row.states]  # type: ignore[union-attr]
        if any(row.name == "Раздел ниже" for row in focused):
            before = sidebar_order(h)
            h.key("enter", settle=0.35)
            if sidebar_order(h) != before:
                return True, "enter"
            h.key("space", settle=0.35)
            return sidebar_order(h) != before, "space"
    return False, "not-focused"


def read_sidebar_settings(h: AppHarness) -> list[str]:
    path = h.tmp / "fixture" / "config" / "yandexfast" / "settings.json"
    data = json.loads(path.read_text())
    return list(data.get("data", {}).get("sidebar_order", []))


def run_sidebar_restart(binary: Path, out: Path, rows: list[dict[str, object]], check) -> None:
    server1 = FakeMetadataServer()
    wide_out = out / "sidebar-wide-dark"
    h1 = AppHarness(binary, wide_out, 1120, 800, "dark", "ru", True, keep_tmp=True, metadata_server=server1)
    shared_tmp: Path | None = None
    try:
        h1.launch()
        open_advanced(h1)
        cap = h1.capture("sidebar-01-wide-dark-initial")
        initial = sidebar_order(h1)
        check("sidebar initial order", initial == DEFAULT_ORDER, f"order={initial}", cap, rows)

        first_up_enabled = enabled(h1, "Раздел выше", occurrence=0)
        last_down_enabled = enabled(h1, "Раздел ниже", occurrence=len(DEFAULT_ORDER) - 1)
        before = sidebar_order(h1)
        up_visible = ensure_visible(h1, "Раздел выше", occurrence=0, attempts=10)
        down_visible = ensure_visible(h1, "Раздел ниже", occurrence=len(DEFAULT_ORDER) - 1, attempts=10)
        up_click = h1.mouse_click_object("Раздел выше", occurrence=0, settle=0.35)
        down_click = h1.mouse_click_object("Раздел ниже", occurrence=len(DEFAULT_ORDER) - 1, settle=0.35)
        unchanged = sidebar_order(h1) == before
        cap = h1.capture("sidebar-02-wide-dark-disabled-boundaries")
        check(
            "sidebar min/max disabled boundaries",
            not first_up_enabled and not last_down_enabled and unchanged,
            f"first-up-enabled={first_up_enabled} last-down-enabled={last_down_enabled} visible={up_visible}/{down_visible} clicks={up_click}/{down_click} unchanged={unchanged}",
            cap,
            rows,
        )

        keyboard_ok, activation_key = keyboard_activate_first_sidebar_down(h1)
        after_keyboard = sidebar_order(h1)
        expected_keyboard = ["wave", "search", "home", "nonmusic", "library"]
        cap = h1.capture("sidebar-03-wide-dark-keyboard-reorder")
        check("sidebar keyboard reorder", keyboard_ok and after_keyboard == expected_keyboard, f"key={activation_key} order={after_keyboard}", cap, rows)

        occurrence = after_keyboard.index("search") if "search" in after_keyboard else 99
        mouse_visible = ensure_visible(h1, "Раздел ниже", occurrence=occurrence, attempts=10)
        mouse_clicked = h1.mouse_click_object("Раздел ниже", occurrence=occurrence, settle=0.45)
        after_mouse = sidebar_order(h1)
        expected_mouse = ["wave", "home", "search", "nonmusic", "library"]
        cap = h1.capture("sidebar-04-wide-dark-mouse-reorder")
        check("sidebar mouse reorder", mouse_visible and mouse_clicked and after_mouse == expected_mouse, f"visible={mouse_visible} clicked={mouse_clicked} order={after_mouse}", cap, rows)
        time.sleep(0.35)
        persisted = read_sidebar_settings(h1)
        check("sidebar order written locally", persisted == expected_mouse, f"settings={persisted}", cap, rows)
        shared_tmp = h1.tmp
    finally:
        h1.finish()

    if shared_tmp is None:
        check("sidebar restart fixture reuse", False, "first harness did not expose retained fixture root", None, rows)
        return

    server2 = FakeMetadataServer()
    compact_out = out / "sidebar-restart-compact"
    h2 = AppHarness(binary, compact_out, 700, 800, "dark", "ru", True, keep_tmp=True, metadata_server=server2, reuse_fixture_root=True)
    unused_tmp = h2.tmp
    h2.tmp = shared_tmp
    h2.open_log = shared_tmp / "opened-urls.log"
    shutil.rmtree(unused_tmp, ignore_errors=True)
    try:
        h2.launch()
        h2.resize_to(700, 800, settle=0.9)
        restarted_order = sidebar_order(h2)
        expected_mouse = ["wave", "home", "search", "nonmusic", "library"]
        cap = h2.capture("sidebar-05-restart-compact-dark-persisted")
        check("sidebar order persists across restart", restarted_order == expected_mouse, f"order={restarted_order}", cap, rows)

        open_advanced(h2)
        occurrence = restarted_order.index("search") if "search" in restarted_order else 99
        compact_visible = ensure_visible(h2, "Раздел выше", occurrence=occurrence, attempts=10)
        compact_clicked = h2.mouse_click_object("Раздел выше", occurrence=occurrence, settle=0.45)
        compact_order = sidebar_order(h2)
        expected_compact = ["wave", "search", "home", "nonmusic", "library"]
        cap = h2.capture("sidebar-06-compact-dark-reorder")
        check("sidebar compact-width dark reorder", compact_visible and compact_clicked and compact_order == expected_compact, f"visible={compact_visible} clicked={compact_clicked} order={compact_order}", cap, rows)

        theme_before = h2.control_states("Светлая тема")
        theme_visible = ensure_visible(h2, "Светлая тема", attempts=10)
        theme_clicked = h2.mouse_click_object("Светлая тема", settle=0.55)
        theme_after = h2.control_states("Светлая тема")
        occurrence = compact_order.index("search") if "search" in compact_order else 99
        light_visible = ensure_visible(h2, "Раздел ниже", occurrence=occurrence, attempts=10)
        light_clicked = h2.mouse_click_object("Раздел ниже", occurrence=occurrence, settle=0.45)
        light_order = sidebar_order(h2)
        cap = h2.capture("sidebar-07-compact-light-reorder")
        check(
            "sidebar compact-width light reorder",
            theme_visible and theme_clicked and light_visible and light_clicked and light_order == expected_mouse,
            f"theme-visible={theme_visible} light-visible={light_visible} theme={theme_before}->{theme_after} clicked={light_clicked} order={light_order}",
            cap,
            rows,
        )

        h2.resize_to(1120, 800, settle=0.8)
        h2.key("ctrl+3", settle=0.55)
        h2.mouse_click_object("Треки", settle=0.35)
        h2.key("enter", settle=0.3)
        h2.key("menu", settle=0.45)
        menu_open = has_name(h2, "Играть следующим", 0.5)
        cap = h2.capture("context-01-menu-open")
        check("context menu opens from local row", menu_open, f"open={menu_open}", cap, rows)
        h2.key("escape", settle=0.35)
        menu_closed = not has_name(h2, "Играть следующим", 0.2)
        h2.key("down", settle=0.3)
        second_row = "Synthetic Fixture — Synthetic Tone Beta"
        second_states = h2.control_states(second_row)
        focus_moved = "selected" in second_states or "focused" in second_states
        cap = h2.capture("context-02-escape-cancel-focus")
        check("context menu escape cancel preserves row focus", menu_closed and focus_moved, f"closed={menu_closed} next-row-states={second_states}", cap, rows)
    finally:
        h2.finish()


def run_carousel(binary: Path, out: Path, rows: list[dict[str, object]], check) -> None:
    server = FakeMetadataServer()
    server.include_carousel = True
    carousel_out = out / "carousel"
    h = AppHarness(binary, carousel_out, 1120, 1100, "dark", "ru", True, metadata_server=server)
    try:
        h.launch()
        # Use a tall real viewport rather than scrolling the page: vertical wheel
        # input over the shelf is intentionally interpreted by the horizontal carousel.
        first_card = "Synthetic Carousel Album 00, Synthetic Fixture"
        deadline = time.time() + 4.0
        while time.time() < deadline and h.object_extents(first_card) is None:
            time.sleep(0.15)
        loaded = h.object_extents(first_card) is not None and h.object_extents("Next items") is not None and h.object_extents("Previous items") is not None
        cap = h.capture("carousel-01-initial-left-boundary")
        previous_enabled = enabled(h, "Previous items")
        next_enabled = enabled(h, "Next items")
        before = h.object_extents("Synthetic Carousel Album 00, Synthetic Fixture")
        previous_clicked = h.mouse_click_object("Previous items", settle=0.45)
        after_disabled_click = h.object_extents("Synthetic Carousel Album 00, Synthetic Fixture")
        boundary_unchanged = before == after_disabled_click
        check(
            "carousel left boundary disabled/no-op",
            loaded and not previous_enabled and next_enabled and boundary_unchanged,
            f"loaded={loaded} prev-enabled={previous_enabled} next-enabled={next_enabled} x={before}->{after_disabled_click} clicked={previous_clicked}",
            cap,
            rows,
        )

        next_clicked = h.mouse_click_object("Next items", settle=0.7)
        after_forward = h.object_extents("Synthetic Carousel Album 00, Synthetic Fixture")
        moved_forward = bool(before and after_forward and after_forward[0] < before[0])
        cap = h.capture("carousel-02-forward-scroll")
        check("carousel forward arrow scrolls synthetic cards", next_clicked and moved_forward, f"clicked={next_clicked} x={before}->{after_forward}", cap, rows)

        # Move to the right edge. The implementation throttles repeated clicks, so wait
        # slightly longer than its 420ms throttle between physical clicks.
        end_states = []
        for _ in range(8):
            end_states.append(enabled(h, "Next items"))
            if not end_states[-1]:
                break
            time.sleep(0.48)
            h.mouse_click_object("Next items", settle=0.45)
        time.sleep(0.3)
        next_at_end_enabled = enabled(h, "Next items")
        end_pos = h.object_extents("Synthetic Carousel Album 00, Synthetic Fixture")
        h.mouse_click_object("Next items", settle=0.35)
        end_noop = h.object_extents("Synthetic Carousel Album 00, Synthetic Fixture") == end_pos
        cap = h.capture("carousel-03-right-boundary")
        check("carousel right boundary disabled/no-op", not next_at_end_enabled and end_noop, f"next-enabled={next_at_end_enabled} end-pos={end_pos} noop={end_noop}", cap, rows)

        previous_end = h.object_extents("Synthetic Carousel Album 00, Synthetic Fixture")
        back_clicked = h.mouse_click_object("Previous items", settle=0.7)
        after_back = h.object_extents("Synthetic Carousel Album 00, Synthetic Fixture")
        moved_back = bool(previous_end and after_back and after_back[0] > previous_end[0])
        cap = h.capture("carousel-04-backward-scroll")
        check("carousel backward arrow scrolls back", back_clicked and moved_back, f"clicked={back_clicked} x={previous_end}->{after_back}", cap, rows)
    finally:
        h.finish()


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--only", choices=["sidebar", "carousel"], default=None)
    args = parser.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    rows: list[dict[str, object]] = []

    def check(name: str, passed: bool, detail: str, capture: Path | None, target_rows: list[dict[str, object]]) -> None:
        row = {"name": name, "status": "PASS" if passed else "FAIL", "detail": detail, "capture": capture.name if capture else ""}
        target_rows.append(row)
        print(row["status"], name, detail)

    binary = args.binary.resolve()
    if args.only in (None, "sidebar"):
        run_sidebar_restart(binary, out, rows, check)
    if args.only in (None, "carousel"):
        run_carousel(binary, out, rows, check)
    counts: dict[str, int] = {}
    for row in rows:
        counts[row["status"]] = counts.get(row["status"], 0) + 1
    for manifest in out.glob("*/manifest.json"):
        shutil.copyfile(manifest, manifest.with_name("harness-manifest.json"))
    payload = {
        "method": "real X11 GPUI app; physical mouse/keyboard; loopback-only synthetic metadata; restart persistence through retained isolated fixture config",
        "control_mapping": {
            "src/app.rs:29278": "sidebar-up-{key}; runtime accessibility label Раздел выше",
            "src/app.rs:29289": "sidebar-down-{key}; runtime accessibility label Раздел ниже",
            "src/app.rs:4862": "{key}-carousel-backward/forward; runtime labels Previous items/Next items; synthetic key home-synthetic-carousel",
            "src/app.rs:16225,16644": "render_context_menu row/id; runtime row context item Играть следующим cancelled by Escape",
        },
        "counts": counts,
        "rows": rows,
    }
    (out / "sidebar-carousel-matrix.json").write_text(json.dumps(payload, ensure_ascii=False, indent=2))
    lines = ["# Sidebar/context/carousel local-control matrix", "", "| check | status | detail | capture |", "|---|---|---|---|"]
    for row in rows:
        lines.append(f"| {row['name']} | {row['status']} | {str(row['detail']).replace('|','/')} | {row['capture']} |")
    lines.append(f"\nCounts: `{json.dumps(counts, sort_keys=True)}`")
    (out / "sidebar-carousel-matrix.md").write_text("\n".join(lines) + "\n")
    print("COUNTS", counts)
    return 1 if counts.get("FAIL") else 0


if __name__ == "__main__":
    raise SystemExit(main())
