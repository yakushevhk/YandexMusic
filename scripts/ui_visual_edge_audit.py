#!/usr/bin/env python3
"""Focused visual-edge audit for overlays, sidebar affordances, hero layout, and locales."""

from __future__ import annotations

import argparse
import json
import sys
import time
from pathlib import Path
from typing import Any

from PIL import Image, ImageChops

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ui_fixture_audit import AppHarness  # noqa: E402
from ui_polish_audit import ensure_visible, find_name_containing, has_name, hover_object, mouse, names, window_geometry  # noqa: E402


class VisualMatrix:
    def __init__(self, root: Path):
        self.root = root
        self.rows: list[dict[str, Any]] = []

    def evidence(self, path: Path | None) -> str:
        if path is None:
            return ""
        try:
            return str(path.relative_to(self.root))
        except ValueError:
            return path.name

    def add(self, screen: str, control: str, expected: str, observed: str, status: str, evidence: Path | None = None) -> None:
        row = {
            "id": f"V{len(self.rows) + 1:03d}",
            "screen": screen,
            "control": control,
            "expected": expected,
            "observed": observed,
            "status": status,
            "evidence": self.evidence(evidence),
        }
        self.rows.append(row)
        print(f"VISUAL {status} {screen}/{control}: {observed}")

    def check(self, screen: str, control: str, expected: str, passed: bool, observed: str, evidence: Path | None = None) -> bool:
        self.add(screen, control, expected, observed, "PASS" if passed else "FAIL", evidence)
        return passed

    def write(self) -> None:
        self.root.mkdir(parents=True, exist_ok=True)
        (self.root / "visual-edge-matrix.json").write_text(json.dumps(self.rows, ensure_ascii=False, indent=2))
        lines = [
            "# YandexFast visual edge matrix",
            "",
            "| ID | Screen | Control | Expected | Observed | Status | Evidence |",
            "|---|---|---|---|---|---|---|",
        ]
        for row in self.rows:
            vals = [row["id"], row["screen"], row["control"], row["expected"], row["observed"], row["status"], row["evidence"]]
            vals = [str(v).replace("|", "\\|").replace("\n", " ") for v in vals]
            lines.append("| " + " | ".join(vals) + " |")
        (self.root / "visual-edge-matrix.md").write_text("\n".join(lines) + "\n")


def finish_harness(h: AppHarness) -> None:
    try:
        h.finish()
    except Exception as exc:
        print(f"harness cleanup warning: {exc}")


def changed_pixel_bounds(before: Path, after: Path, box: tuple[int, int, int, int]) -> tuple[int, tuple[int, int, int, int] | None]:
    with Image.open(before) as first_image, Image.open(after) as second_image:
        first = first_image.convert("RGB").crop(box)
        second = second_image.convert("RGB").crop(box)
        diff = ImageChops.difference(first, second)
        significant = 0
        xs: list[int] = []
        ys: list[int] = []
        for y in range(diff.height):
            for x in range(diff.width):
                if max(diff.getpixel((x, y))) > 12:
                    significant += 1
                    xs.append(x)
                    ys.append(y)
        bounds = (min(xs), max(xs), min(ys), max(ys)) if xs else None
        return significant, bounds


def hero_and_sidebar(h: AppHarness, matrix: VisualMatrix, theme: str) -> None:
    sizes = [(600, 480, "600x480-compact"), (900, 620, "900x620-compact"), (1280, 800, "1280x800-desktop")]
    for width, height, label in sizes:
        h.resize_to(width, height, settle=1.0)
        cap = h.capture(f"{theme}-hero-{label}")
        clicked = mouse(h, "Настроить", settle=0.65)
        opened = has_name(h, "Сбросить настройки волны", 0.7)
        if opened:
            mouse(h, "Закрыть", settle=0.4)
        matrix.check(
            "home hero",
            f"{theme} hero controls at {label}",
            "customize control remains inside viewport and physically opens deterministic wave settings",
            clicked and opened,
            f"clicked={clicked} opened={opened}",
            cap,
        )

    mouse(h, "Коллекция", settle=0.8)
    before = h.capture(f"{theme}-sidebar-before-hover")
    label_count_before = names(h).count("Для вас и Тренды")
    hovered = hover_object(h, "Для вас и Тренды", settle=0.55)
    after = h.capture(f"{theme}-sidebar-nav-tooltip-hover")
    label_count_after = names(h).count("Для вас и Тренды")
    diff, diff_bounds = changed_pixel_bounds(before, after, (215, 145, 650, 285))
    diff_width = (diff_bounds[1] - diff_bounds[0] + 1) if diff_bounds else 0
    matrix.check(
        "sidebar",
        f"{theme} truncated nav hover tooltip",
        "hovering clipped canonical 204px nav row reveals full-label visual tooltip over content",
        hovered and diff > 120 and diff_width > 70 and label_count_after > label_count_before,
        f"hovered={hovered} changed-pixels={diff} diff-width={diff_width} bounds={diff_bounds} a11y-count={label_count_before}->{label_count_after}",
        after,
    )
    full_name_present = has_name(h, "Для вас и Тренды", 0.2)
    matrix.check(
        "sidebar",
        f"{theme} truncated nav accessible name",
        "truncated sidebar row retains full accessible object name; keyboard focus-visible behavior remains covered by shell matrix",
        full_name_present,
        f"accessible-name={full_name_present}",
        after,
    )


LOCALE_COPY = {
    "ru": {
        "playlists": "Плейлисты",
        "rename": "Переименовать",
        "new_name": "Новое название",
        "close": "Закрыть",
        "error": "Введите новое название плейлиста перед применением переименования",
        "title": "Очень длинное название синтетического плейлиста для проверки",
    },
    "en": {
        "playlists": "Playlists",
        "rename": "Rename",
        "new_name": "New name",
        "close": "Close",
        "error": "Enter a new playlist name before applying the rename",
        "title": "A very long synthetic playlist title for wrapping",
    },
    "kk": {
        "playlists": "Плейлисттер",
        "rename": "Атын өзгерту",
        "new_name": "Жаңа атау",
        "close": "Жабу",
        "error": "Атауын өзгертуді қолданбас бұрын плейлисттің жаңа атауын енгізіңіз",
        "title": "Хабарламаны тексеруге арналған өте ұзақ плейлист атауы",
    },
    "uz": {
        "playlists": "Pleylistlar",
        "rename": "Nomini o‘zgartirish",
        "new_name": "Yangi nom",
        "close": "Yopish",
        "error": "Nomini o‘zgartirishni qo‘llashdan oldin pleylistning yangi nomini kiriting",
        "title": "Bildirishnomani tekshiruvchi juda uzun pleylist nomi",
    },
}


def expected_rename_notice(language: str, title: str) -> str:
    if language == "ru":
        return f"Плейлист переименован в «{title}»"
    if language == "en":
        return f"Playlist renamed to “{title}”"
    if language == "kk":
        return f"Плейлист атауы «{title}» болып өзгертілді"
    return f"Pleylist nomi “{title}” ga o‘zgartirildi"


def mouse_when_present(h: AppHarness, name: str, timeout: float = 3.0, settle: float = 0.65) -> bool:
    deadline = time.time() + timeout
    while time.time() < deadline:
        if has_name(h, name, 0.05) and mouse(h, name, settle=settle):
            return True
        time.sleep(0.2)
    return False


def wait_extents_for_count(h: AppHarness, name: str, count: int, timeout: float = 2.5) -> list[tuple[int, int, int, int] | None]:
    deadline = time.time() + timeout
    extents: list[tuple[int, int, int, int] | None] = []
    while time.time() < deadline:
        extents = [h.object_extents(name, occurrence=index) for index in range(count)]
        if all(extent is not None for extent in extents):
            return extents
        time.sleep(0.2)
    return extents


def wait_name_count(h: AppHarness, name: str, expected: int, timeout: float = 1.8) -> int:
    deadline = time.time() + timeout
    count = names(h).count(name)
    while time.time() < deadline:
        count = names(h).count(name)
        if count == expected:
            return count
        time.sleep(0.15)
    return count


def notification_locale(h: AppHarness, matrix: VisualMatrix, language: str, theme: str) -> None:
    copy = LOCALE_COPY[language]
    h.key("ctrl+3", settle=0.8)
    playlists_tab_clicked = mouse_when_present(h, copy["playlists"], settle=0.7)
    playlist_candidates = [
        name for name in names(h)
        if "Synthetic Fixture Playlist" in name and "7" in name
    ]
    playlist_card = playlist_candidates[0] if playlist_candidates else (find_name_containing(h, "Synthetic Fixture Playlist") or "Synthetic Fixture Playlist")
    card_visible = ensure_visible(h, playlist_card)
    card_clicked = card_visible and mouse(h, playlist_card, settle=1.0)
    detail_open = has_name(h, copy["new_name"], 0.8)
    input_visible = ensure_visible(h, copy["new_name"])
    input_clicked = input_visible and mouse(h, copy["new_name"], settle=0.25)
    h.type_text(copy["title"], settle=0.4)
    rename_visible = ensure_visible(h, copy["rename"])
    rename_clicked = rename_visible and mouse(h, copy["rename"], settle=1.2)
    notice_close_count = names(h).count(copy["close"])
    notice_visible = has_name(h, expected_rename_notice(language, copy["title"]), 0.7)
    input_clicked_again = mouse(h, copy["new_name"], settle=0.2)
    h.type_text("", settle=0.2)
    empty_error_clicked = input_clicked_again and mouse(h, copy["rename"], settle=0.85)
    error_visible = has_name(h, copy["error"], 0.9)
    close_count = names(h).count(copy["close"])
    h.capture(f"{language}-{theme}-notifications-long-wide")
    h.resize_to(500, 620, settle=1.0)
    cap = h.capture(f"{language}-{theme}-notifications-long-narrow")

    extents = wait_extents_for_count(h, copy["close"], close_count)
    geom = window_geometry(h)
    inside = []
    for ext in extents:
        if ext is None:
            inside.append(False)
            continue
        x, y, width, height = ext
        inside.append(
            width >= 28
            and height >= 28
            and x >= geom.get("X", 0)
            and x + width <= geom.get("X", 0) + geom.get("WIDTH", h.width)
            and y + height <= geom.get("Y", 0) + geom.get("HEIGHT", h.height) - 88
        )

    passed = all([
        playlists_tab_clicked,
        card_visible,
        card_clicked,
        detail_open,
        rename_visible,
        empty_error_clicked,
        error_visible,
        input_visible,
        input_clicked,
        rename_clicked,
        notice_visible,
        close_count >= 2,
        all(inside),
    ])
    matrix.check(
        "notifications",
        f"{language}/{theme} simultaneous long error+notice",
        "truthful localized error plus successful rename notice are theme readable, within min(500, viewport-32), and above navigation/player",
        passed,
        f"tab={playlists_tab_clicked} card-visible={card_visible} card={card_clicked} detail={detail_open} rename-visible={rename_visible} error-click={empty_error_clicked} error={error_visible} input-visible={input_visible} input={input_clicked} rename-visible={rename_visible} rename={rename_clicked} notice-close-count={notice_close_count} notice={notice_visible} close-count={close_count} inside={inside} extents={extents}",
        cap,
    )

    first_close_clicked = mouse(h, copy["close"], settle=0.4) if close_count else False
    remaining = wait_name_count(h, copy["close"], close_count - 1) if close_count else 0
    matrix.check(
        "notifications",
        f"{language}/{theme} notification close control",
        "notification close target is physically clickable and dismisses one overlay without blocking the other",
        first_close_clicked and remaining < close_count,
        f"clicked={first_close_clicked} count={close_count}->{remaining}",
    )


def crop_changed_pixels(before: Path, after: Path, box: tuple[int, int, int, int]) -> int:
    from PIL import Image, ImageChops

    first = Image.open(before).convert("RGB")
    second = Image.open(after).convert("RGB")
    if first.size != second.size:
        return 0
    diff = ImageChops.difference(first.crop(box), second.crop(box))
    data = diff.tobytes()
    return sum(1 for index in range(0, len(data), 3) if data[index] + data[index + 1] + data[index + 2] > 30)


def cover_edges(h: AppHarness, matrix: VisualMatrix, theme: str) -> None:
    h.key("ctrl+3", settle=0.65)
    mouse(h, "Треки", settle=0.55)
    time.sleep(0.7)
    loading_cap = h.capture(f"{theme}-cover-loading-and-missing-early")
    loading_visible = has_name(h, "Synthetic Fixture — Synthetic Loading Cover", 0.5)
    missing_visible = has_name(h, "Synthetic Fixture — Synthetic Missing Cover", 0.5)
    requests = h.cover_server.requests_snapshot() if h.cover_server is not None else []
    slow_requested = any("slow-cover.png" in row.get("path", "") for row in requests)
    missing_requested = any("missing-cover.png" in row.get("path", "") for row in requests)
    matrix.check(
        "covers",
        f"{theme} generated loading/missing cover states",
        "deterministic generated cover fixtures expose separate in-flight loading state and genuine missing/error state",
        loading_visible and missing_visible and slow_requested and missing_requested,
        f"loading-row={loading_visible} missing-row={missing_visible} slow-request={slow_requested} missing-request={missing_requested}",
        loading_cap,
    )
    time.sleep(7.5)
    resolved_cap = h.capture(f"{theme}-cover-missing-after-loading-resolved")
    rows_still_visible = has_name(h, "Synthetic Fixture — Synthetic Missing Cover", 0.4)
    requests = h.cover_server.requests_snapshot() if h.cover_server is not None else []
    slow_changed = crop_changed_pixels(loading_cap, resolved_cap, (285, 335, 322, 375))
    missing_changed = crop_changed_pixels(loading_cap, resolved_cap, (285, 391, 322, 431))
    visual_states_distinct = slow_changed > 500 and missing_changed < 120
    matrix.check(
        "covers",
        f"{theme} missing cover remains distinct after slow image resolves",
        "slow valid image resolves while missing/error fallback remains a genuine error state instead of a blank same-shade square",
        rows_still_visible and visual_states_distinct,
        f"missing-row={rows_still_visible} slow-changed={slow_changed} missing-changed={missing_changed} requests={requests[-6:]}",
        resolved_cap,
    )


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/yandexfast"))
    parser.add_argument("--output", type=Path, default=Path("/tmp/yandexfast-visual-edge"))
    args = parser.parse_args()
    binary = args.binary.resolve()
    root = args.output.resolve()
    root.mkdir(parents=True, exist_ok=True)
    matrix = VisualMatrix(root)

    harnesses: list[AppHarness] = []
    try:
        for theme in ("dark", "light"):
            h = AppHarness(binary, root, 600, 480, theme, "ru", True, cover_edge_cases=False)
            harnesses.append(h)
            h.launch()
            hero_and_sidebar(h, matrix, theme)
            finish_harness(h)
            harnesses.remove(h)

        for language in ("ru", "en", "kk", "uz"):
            for theme in ("dark", "light"):
                h = AppHarness(binary, root, 900, 620, theme, language, True)
                harnesses.append(h)
                h.launch()
                notification_locale(h, matrix, language, theme)
                finish_harness(h)
                harnesses.remove(h)

        for theme in ("dark", "light"):
            h = AppHarness(binary, root, 900, 620, theme, "ru", True, cover_edge_cases=True)
            harnesses.append(h)
            h.launch()
            cover_edges(h, matrix, theme)
            finish_harness(h)
            harnesses.remove(h)
    finally:
        for harness in harnesses:
            finish_harness(harness)
        matrix.write()

    total = len(matrix.rows)
    passed = sum(1 for row in matrix.rows if row["status"] == "PASS")
    print(f"VISUAL-EDGE SUMMARY {passed}/{total} PASS")
    return 0 if passed == total else 1


if __name__ == "__main__":
    raise SystemExit(main())
