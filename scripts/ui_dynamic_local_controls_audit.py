#!/usr/bin/env python3
"""Focused physical audit of dynamic local UI controls.

Loopback synthetic metadata and generated local fixtures only. No real account,
protected media, lyrics, artwork, or external provider call is used.
"""

from __future__ import annotations

import argparse
import json
import shutil
import subprocess
import sys
import time
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).parent))
from ui_fixture_audit import AppHarness, FakeMetadataServer  # noqa: E402
from ui_animation_settings_audit import (  # noqa: E402
    ensure_control_visible,
    finish_quietly,
    focused_names,
    has_name,
    settings_path,
    wait_name_fragment,
)

SMART = "Забытые любимые, Лайкнутые треки, которые давно не звучали"
MIX = "Synthetic Grid Mix"
CHART_CARD = "Synthetic Chart Fixture Album, Альбом · Synthetic Fixture"
SHELF = "Synthetic Shelf"
EPISODES = "Synthetic New Episodes"


def rel(root: Path, path: Path | None) -> str:
    if path is None:
        return ""
    try:
        return str(path.relative_to(root))
    except ValueError:
        return path.name


def write_matrix(root: Path, rows: list[dict[str, Any]]) -> None:
    root.mkdir(parents=True, exist_ok=True)
    (root / "dynamic-local-matrix.json").write_text(json.dumps(rows, ensure_ascii=False, indent=2))
    lines = [
        "# OWNER-AUDIT-0035 dynamic local controls matrix",
        "",
        "| ID | Area | Control | Line | Function | Expected | Observed | Status | Evidence |",
        "|---|---|---|---:|---|---|---|---|---|",
    ]
    for row in rows:
        vals = [row["id"], row["area"], row["control"], row.get("line") or "", row.get("function") or "", row["expected"], row["observed"], row["status"], row["evidence"]]
        vals = [str(v).replace("|", "\\|").replace("\n", " ") for v in vals]
        lines.append("| " + " | ".join(vals) + " |")
    (root / "dynamic-local-matrix.md").write_text("\n".join(lines) + "\n")


def add(rows: list[dict[str, Any]], root: Path, area: str, control: str, expected: str, observed: str, passed: bool, evidence: Path | None = None, line: int | None = None, function: str = "", status: str | None = None) -> bool:
    final_status = status or ("PASS" if passed else "FAIL")
    rows.append({
        "id": f"D{len(rows) + 1:03d}",
        "area": area,
        "control": control,
        "line": line,
        "function": function,
        "expected": expected,
        "observed": observed,
        "status": final_status,
        "evidence": rel(root, evidence),
    })
    print(f"MATRIX {final_status} {area}/{control}: {observed}", flush=True)
    write_matrix(root, rows)
    return passed


def states_ok(h: AppHarness, name: str, occurrence: int = 0) -> tuple[bool, list[str]]:
    states = h.control_states(name, occurrence=occurrence)
    required = {"enabled", "focusable", "sensitive", "showing", "visible"}
    return required.issubset(set(states)), states


def pressed(h: AppHarness, name: str, occurrence: int = 0) -> bool:
    return "pressed" in h.control_states(name, occurrence=occurrence)


def ensure(h: AppHarness, name: str, occurrence: int = 0) -> bool:
    return ensure_control_visible(h, name, occurrence=occurrence, max_steps=36)


def click_visible(h: AppHarness, name: str, occurrence: int = 0, settle: float = 0.55, button: int = 1) -> bool:
    ensure(h, name, occurrence=occurrence)
    return h.mouse_click_object(name, occurrence=occurrence, button=button, settle=settle)


def focus_target(h: AppHarness, target: str, max_tabs: int = 100) -> tuple[int | None, list[str]]:
    for index in range(1, max_tabs + 1):
        h.key("tab", settle=0.035)
        focused = focused_names(h)
        if target in focused:
            return index, focused
    return None, focused_names(h)


def keyboard_activate(h: AppHarness, target: str, max_tabs: int = 100, occurrence: int = 0) -> tuple[bool, int | None, list[str]]:
    ensure(h, target, occurrence=occurrence)
    tabs, focused = focus_target(h, target, max_tabs=max_tabs)
    if tabs is None:
        return False, None, focused
    h.key("enter", settle=0.55)
    return True, tabs, focused


def launch_dynamic(binary: Path, output: Path, shared_tmp: Path | None, width: int, height: int, theme: str = "dark") -> tuple[AppHarness, Path, FakeMetadataServer]:
    server = FakeMetadataServer()
    server.canonical_home_enabled = False
    server.include_dynamic_nonmusic_block = True
    h = AppHarness(
        binary,
        output,
        width,
        height,
        theme,
        "ru",
        True,
        keep_tmp=True,
        metadata_server=server,
        fixture_track_limit=32,
        reuse_fixture_root=shared_tmp is not None,
    )
    if shared_tmp is not None:
        unused = h.tmp
        h.tmp = shared_tmp
        h.open_log = shared_tmp / "opened-urls.log"
        shutil.rmtree(unused, ignore_errors=True)
    h.launch()
    return h, h.tmp, server


def read_settings(shared_tmp: Path) -> dict[str, Any]:
    path = settings_path(shared_tmp)
    if not path.exists():
        return {}
    data = json.loads(path.read_text())
    return data.get("data", data)


def open_nonmusic(h: AppHarness) -> None:
    h.mouse_click_object("Книги и подкасты", settle=1.25)
    h.a11y.wait_name(SHELF, timeout=2.5)


def open_library(h: AppHarness) -> None:
    h.mouse_click_object("Коллекция", settle=0.8)


def open_settings_advanced(h: AppHarness) -> None:
    h.key("ctrl+5", settle=0.7)
    if not has_name(h, "Светлая тема", 0.25):
        ensure(h, "Дополнительные настройки")
        h.mouse_click_object("Дополнительные настройки", settle=0.65)


def wait_restart_progress(h: AppHarness, pre: float | None, timeout: float = 5.0, duration: float = 45.0) -> tuple[float | None, bool]:
    deadline = time.time() + timeout
    saw_reset = pre is None or pre < 0.8
    latest = h.seek_position_seconds(duration)
    while time.time() < deadline:
        latest = h.seek_position_seconds(duration)
        if latest is not None:
            if pre is not None and latest < max(0.8, pre - 0.5):
                saw_reset = True
            if saw_reset and latest > 0.7:
                return latest, True
        time.sleep(0.15)
    return latest, bool(saw_reset and latest is not None and latest > 0.7)


def opened_count(h: AppHarness, needle: str) -> int:
    if not h.open_log.exists():
        return 0
    return sum(1 for line in h.open_log.read_text().splitlines() if needle in line)


def wait_opened_count(h: AppHarness, needle: str, count: int, timeout: float = 2.5) -> int:
    deadline = time.time() + timeout
    current = opened_count(h, needle)
    while time.time() < deadline:
        current = opened_count(h, needle)
        if current >= count:
            return current
        time.sleep(0.15)
    return current


def run_primary(binary: Path, root: Path, rows: list[dict[str, Any]]) -> tuple[bool, Path]:
    out = root / "desktop-dark"
    h, shared_tmp, server = launch_dynamic(binary, out, None, 1120, 700, "dark")
    ok = True
    try:
        # Home smart collection: present, mouse activation, keyboard activation.
        wait_name_fragment(h, "Забытые любимые", 3.0)
        state_ok, states = states_ok(h, SMART)
        ext = h.object_extents(SMART)
        shot = h.capture("home-00-smart-collection-desktop-dark")
        ok &= add(rows, root, "home", "smart collection card geometry/state", "smart collection is visible, enabled, focusable and has nonzero card geometry", f"states={states} extents={ext}", state_ok and ext is not None and ext[2] >= 160 and ext[3] >= 200, shot, 18926, "smart_collection_card")

        click_visible(h, SMART)
        pos_mouse = h.wait_seek_position_above(0.7, timeout=4.0, duration=45.0)
        shot = h.capture("home-01-smart-mouse-playing")
        ok &= add(rows, root, "home", "smart collection mouse activation", "physical click starts owned synthetic local tone playback", f"position={pos_mouse}", pos_mouse is not None and pos_mouse > 0.7, shot, 18926, "smart_collection_card")

        time.sleep(1.2)
        pre = h.seek_position_seconds(45.0)
        activated, tabs, focused = keyboard_activate(h, SMART)
        time.sleep(0.35)
        post = h.seek_position_seconds(45.0)
        shot = h.capture("home-02-smart-keyboard-restarted")
        restart_proven = post is not None and (pre is None or post < pre or post < 1.2)
        ok &= add(rows, root, "home", "smart collection keyboard activation", "physical Tab focus is visible and Enter restarts local synthetic playback", f"tabs={tabs} focused={focused} pre={pre} post={post}", activated and restart_proven, shot, 18926, "smart_collection_card")

        # Non-music continue/mix/chart controls.
        open_nonmusic(h)
        state_ok, states = states_ok(h, SHELF)
        shot = h.capture("nonmusic-00-dynamic-controls-desktop-dark")
        ok &= add(rows, root, "nonmusic", "continue base cards visible", "both deterministic continue cards are enabled/focusable/visible", f"Shelf states={states} episodes={h.control_states(EPISODES)}", state_ok and states_ok(h, EPISODES)[0], shot, 3714, "continue_base_card")

        click_visible(h, SHELF)
        shelf_nav = pressed(h, "Подкасты") or wait_name_fragment(h, "Synthetic Podcast", 1.4)
        shot = h.capture("nonmusic-01-continue-shelf-mouse-library-podcasts")
        ok &= add(rows, root, "nonmusic", "continue Shelf mouse navigation", "physical click opens local Library podcasts shelf", f"podcasts_pressed={pressed(h, 'Подкасты')} synthetic_podcast={wait_name_fragment(h, 'Synthetic Podcast', 0.2)}", shelf_nav, shot, 3714, "continue_base_card")

        open_nonmusic(h)
        activated, tabs, focused = keyboard_activate(h, EPISODES)
        episodes_nav = pressed(h, "Подкасты") or wait_name_fragment(h, "Synthetic Podcast", 1.4)
        shot = h.capture("nonmusic-02-continue-episodes-keyboard-library-podcasts")
        ok &= add(rows, root, "nonmusic", "continue New Episodes keyboard navigation", "physical Tab focus plus Enter opens local Library podcasts shelf", f"tabs={tabs} focused={focused} nav={episodes_nav}", activated and episodes_nav, shot, 3714, "continue_base_card")

        open_nonmusic(h)
        before = opened_count(h, "grid-mix-target")
        click_visible(h, MIX)
        after = wait_opened_count(h, "grid-mix-target", before + 1)
        shot = h.capture("nonmusic-03-mix-grid-mouse-open")
        ok &= add(rows, root, "nonmusic", "canonical mix grid mouse activation", "physical click records only the harmless loopback mix target through fake xdg-open", f"open-count={before}->{after}", after == before + 1, shot, 6786, "canonical_mix_grid_card")

        open_nonmusic(h)
        before = opened_count(h, "grid-mix-target")
        activated, tabs, focused = keyboard_activate(h, MIX)
        after = wait_opened_count(h, "grid-mix-target", before + 1)
        shot = h.capture("nonmusic-04-mix-grid-keyboard-open")
        ok &= add(rows, root, "nonmusic", "canonical mix grid keyboard activation", "physical Tab focus plus Enter records the same harmless loopback target", f"tabs={tabs} focused={focused} open-count={before}->{after}", activated and after == before + 1, shot, 6786, "canonical_mix_grid_card")

        open_nonmusic(h)
        click_visible(h, CHART_CARD)
        detail_visible = wait_name_fragment(h, "Synthetic Tone Alpha", 2.0) and has_name(h, "Назад", 0.5)
        shot = h.capture("nonmusic-05-chart-card-mouse-detail")
        ok &= add(rows, root, "nonmusic", "chart-sized card mouse detail navigation", "physical click opens deterministic fixture album detail with Back control", f"detail_visible={detail_visible}", detail_visible, shot, 19335, "card_with_chart_sized")

        pre_play_mouse = h.seek_position_seconds(45.0)
        click_visible(h, "Слушать")
        play_pos, play_restarted = wait_restart_progress(h, pre_play_mouse, timeout=5.0, duration=45.0)
        shot = h.capture("nonmusic-05b-play-all-mouse-playing")
        ok &= add(rows, root, "detail", "play-all mouse activation", "physical click on detail Play resets/starts owned synthetic local tone playback", f"pre={pre_play_mouse} position={play_pos} restarted={play_restarted}", play_restarted and play_pos is not None and play_pos > 0.7, shot, 20298, "play_all_button")
        time.sleep(1.0)
        pre_play = h.seek_position_seconds(45.0)
        activated, tabs, focused = keyboard_activate(h, "Слушать")
        time.sleep(0.35)
        post_play = h.seek_position_seconds(45.0)
        shot = h.capture("nonmusic-05c-play-all-keyboard-restarted")
        restart_play = post_play is not None and (pre_play is None or post_play < pre_play or post_play < 1.2)
        ok &= add(rows, root, "detail", "play-all keyboard activation", "physical Tab focus plus Enter restarts local synthetic detail playback", f"tabs={tabs} focused={focused} pre={pre_play} post={post_play}", activated and restart_play, shot, 20298, "play_all_button")
        h.mouse_click_object("Назад", settle=0.8)
        back_visible = wait_name_fragment(h, "Synthetic Chart Fixture Album", 1.5)
        shot = h.capture("nonmusic-06-chart-card-back")
        ok &= add(rows, root, "nonmusic", "chart-sized card nav-back", "physical Back click returns to the deterministic chart card", f"back_visible={back_visible}", back_visible, shot, 19335, "card_with_chart_sized")

        open_nonmusic(h)
        activated, tabs, focused = keyboard_activate(h, CHART_CARD)
        detail_visible = wait_name_fragment(h, "Synthetic Tone Alpha", 2.0) and has_name(h, "Назад", 0.5)
        shot = h.capture("nonmusic-07-chart-card-keyboard-detail")
        ok &= add(rows, root, "nonmusic", "chart-sized card keyboard detail navigation", "physical Tab focus plus Enter opens deterministic fixture album detail", f"tabs={tabs} focused={focused} detail_visible={detail_visible}", activated and detail_visible, shot, 19335, "card_with_chart_sized")
        h.mouse_click_object("Назад", settle=0.6)

        # Search empty -> populated synthetic data; empty_state itself is a noninteractive list item.
        server.set_scenario("emptyquery", empty=True)
        h.key("ctrl+f", settle=0.5)
        h.type_text("emptyquery", settle=1.8)
        empty_title = "Ничего не найдено"
        empty_present = wait_name_fragment(h, empty_title, 2.5)
        shot = h.capture("search-00-empty-state")
        ok &= add(rows, root, "search", "empty state accessible empty result", "deterministic empty query exposes localized accessible empty state", f"empty_present={empty_present}", empty_present, shot, 5569, "empty_state")
        h.key("ctrl+a", settle=0.1)
        h.type_text("fullquery", settle=1.8)
        populated = wait_name_fragment(h, "Synthetic Search fullquery", 3.0)
        empty_gone = not wait_name_fragment(h, empty_title, 0.25)
        shot = h.capture("search-01-populated-after-empty")
        ok &= add(rows, root, "search", "empty to populated synthetic transition", "changing the query replaces empty state with deterministic synthetic results", f"populated={populated} empty_gone={empty_gone}", populated and empty_gone, shot, 5569, "empty_state")

        # Library dynamic tab and sort controls.
        open_library(h)
        click_visible(h, "Альбомы")
        albums_ok = pressed(h, "Альбомы") and wait_name_fragment(h, "Synthetic Fixture Album", 1.2)
        shot = h.capture("library-00-albums-mouse")
        ok &= add(rows, root, "library", "library Albums tab mouse selection", "physical click selects Albums tab and exposes pressed state", f"pressed={pressed(h, 'Альбомы')} album_visible={wait_name_fragment(h, 'Synthetic Fixture Album', 0.2)}", albums_ok, shot, 23585, "render_library")

        activated, tabs, focused = keyboard_activate(h, "Артисты")
        artists_ok = pressed(h, "Артисты") and wait_name_fragment(h, "Synthetic Fixture", 1.2)
        shot = h.capture("library-01-artists-keyboard")
        ok &= add(rows, root, "library", "library Artists tab keyboard selection", "physical Tab focus plus Enter selects Artists tab and exposes pressed state", f"tabs={tabs} focused={focused} pressed={pressed(h, 'Артисты')}", activated and artists_ok, shot, 23585, "render_library")

        click_visible(h, "Альбомы")
        click_visible(h, "А–Я")
        title_pressed = pressed(h, "А–Я")
        shot = h.capture("library-02-sort-title-mouse")
        ok &= add(rows, root, "library", "library sort title mouse selection", "physical click selects A–Я sort and exposes pressed state", f"pressed={title_pressed} states={h.control_states('А–Я')}", title_pressed, shot, 23778, "render_library")
        activated, tabs, focused = keyboard_activate(h, "сначала старые")
        reverse_pressed = pressed(h, "сначала старые")
        settings = read_settings(shared_tmp)
        shot = h.capture("library-03-sort-reverse-keyboard")
        ok &= add(rows, root, "library", "library sort reverse keyboard and write", "physical Tab+Enter selects reverse sort, exposes pressed state and writes local settings", f"tabs={tabs} pressed={reverse_pressed} settings_sort={settings.get('library_sort')}", activated and reverse_pressed and settings.get("library_sort") in ("reverse_added", "ReverseAdded", "reverseAdded"), shot, 23778, "render_library")

        # Settings disclosure rows and local offline switches/choices.
        open_settings_advanced(h)
        settings_visible = has_name(h, "Светлая тема", 0.8)
        shot = h.capture("settings-00-advanced-desktop-dark")
        ok &= add(rows, root, "settings", "settings disclosure row opens advanced panel", "physical click on Advanced settings disclosure reveals local advanced controls", f"visible={settings_visible}", settings_visible, shot, 29066, "render_settings_body")

        # Representative keyboard activation of the settings row macro.
        h.key("ctrl+5", settle=0.35)
        activated, tabs, focused = keyboard_activate(h, "Горячие клавиши")
        dialog = wait_name_fragment(h, "Включить музыку/поставить на паузу", 1.2)
        shot = h.capture("settings-01-hotkeys-keyboard-dialog")
        ok &= add(rows, root, "settings", "settings row keyboard opens hotkeys", "physical Tab focus plus Enter opens local hotkeys dialog", f"tabs={tabs} focused={focused} dialog={dialog}", activated and dialog, shot, 29066, "render_settings_body")
        h.key("escape", settle=0.5)

        open_settings_advanced(h)
        switch_results: dict[str, tuple[bool, bool]] = {}
        for label in ["Включить lite-версию", "Плавные переходы между треками", "Светлая тема", "Компактная панель", "Компактные треки", "Подсказки клавиш", "Уведомления смены трека"]:
            ensure(h, label)
            before_state = pressed(h, label)
            clicked = h.mouse_click_object(label, settle=0.35)
            after_state = pressed(h, label)
            switch_results[label] = (clicked, before_state != after_state)
            # Restore immediately except compact tracks, which is intentionally kept for restart persistence.
            if label != "Компактные треки":
                h.mouse_click_object(label, settle=0.25)
        shot = h.capture("settings-02-local-switches-mouse")
        switches_ok = all(clicked and changed for clicked, changed in switch_results.values())
        ok &= add(rows, root, "settings", "local offline canonical switches mouse", "pure local switches change pressed state without service calls", json.dumps(switch_results, ensure_ascii=False, sort_keys=True), switches_ok, shot, 4456, "canonical_switch")

        # Physical keyboard proof on compact sidebar switch; restore it afterward.
        open_settings_advanced(h)
        before_state = pressed(h, "Компактная панель")
        activated, tabs, focused = keyboard_activate(h, "Компактная панель")
        after_state = pressed(h, "Компактная панель")
        if after_state != before_state:
            h.mouse_click_object("Компактная панель", settle=0.25)
        shot = h.capture("settings-03-compact-sidebar-keyboard")
        ok &= add(rows, root, "settings", "canonical switch keyboard activation", "physical Tab focus plus Enter toggles compact sidebar pressed state", f"tabs={tabs} focused={focused} pressed={before_state}->{after_state}", activated and after_state != before_state, shot, 4456, "canonical_switch")

        # Language choices: keyboard English activation, mouse Russian restore.
        open_settings_advanced(h)
        activated, tabs, focused = keyboard_activate(h, "English")
        english_active = pressed(h, "English") and wait_name_fragment(h, "Collection", 1.5)
        settings = read_settings(shared_tmp)
        shot = h.capture("settings-04-language-english-keyboard")
        ok &= add(rows, root, "settings", "language English keyboard selection", "physical Tab+Enter selects English, updates visible shell language and writes settings", f"tabs={tabs} pressed={pressed(h, 'English')} collection={wait_name_fragment(h, 'Collection', 0.2)} language={settings.get('interface_language')}", activated and english_active and settings.get("interface_language") == "en", shot, 29238, "render_settings_advanced_body")
        h.mouse_click_object("Русский", settle=0.7)

        # Playback-local choices: speed, crossfade duration, prefetch.
        open_settings_advanced(h)
        choice_results: dict[str, bool] = {}
        for label in ["1.25x", "3с", "Быстрый"]:
            ensure(h, label)
            choice_results[label] = h.mouse_click_object(label, settle=0.3) and pressed(h, label)
        settings = read_settings(shared_tmp)
        shot = h.capture("settings-05-local-playback-choices-mouse")
        choices_ok = all(choice_results.values()) and settings.get("playback_speed") == 1.25 and settings.get("crossfade_seconds") == 3.0 and settings.get("prefetch_mode") in ("eager", "Eager")
        ok &= add(rows, root, "settings", "speed/crossfade/prefetch mouse selection", "local playback choices expose pressed state and write settings", f"choices={choice_results} speed={settings.get('playback_speed')} crossfade={settings.get('crossfade_seconds')} prefetch={settings.get('prefetch_mode')}", choices_ok, shot, 29442, "render_settings_advanced_body")

        activated, tabs, focused = keyboard_activate(h, "Выкл")
        off_pressed = pressed(h, "Выкл")
        settings_after = read_settings(shared_tmp)
        shot = h.capture("settings-06-prefetch-off-keyboard")
        ok &= add(rows, root, "settings", "prefetch off keyboard selection", "physical Tab+Enter selects Off prefetch and writes local settings", f"tabs={tabs} focused={focused} pressed={off_pressed} prefetch={settings_after.get('prefetch_mode')}", activated and off_pressed and settings_after.get("prefetch_mode") in ("off", "Off"), shot, 29511, "render_settings_advanced_body")
        click_visible(h, "Баланс", occurrence=1, settle=0.3)
        # Restore non-default speed/crossfade for later baseline while keeping compact tracks/sort as persistence fixtures.
        for label in ["1x", "1.5с"]:
            click_visible(h, label, settle=0.25)

        # Compact-width physical interaction evidence.
        h.resize_to(700, 700, settle=0.8)
        open_nonmusic(h)
        compact_mix = states_ok(h, MIX)[0] or ensure(h, MIX)
        shot = h.capture("compact-700-nonmusic-dynamic-dark")
        ok &= add(rows, root, "compact 700", "dynamic nonmusic controls remain reachable", "700px compact viewport keeps continue/mix/chart controls reachable through physical scrolling", f"mix_states={h.control_states(MIX)} extents={h.object_extents(MIX)}", compact_mix, shot, 6786, "canonical_mix_grid_card")
        h.resize_to(900, 700, settle=0.8)
        open_library(h)
        click_visible(h, "Альбомы")
        compact_library = pressed(h, "Альбомы")
        shot = h.capture("compact-900-library-albums-dark")
        ok &= add(rows, root, "compact 900", "library tabs and cards remain usable", "900px compact viewport preserves library tab pressed state and synthetic album card access", f"albums_pressed={compact_library} album_visible={wait_name_fragment(h, 'Synthetic Fixture Album', 0.3)}", compact_library and wait_name_fragment(h, "Synthetic Fixture Album", 0.3), shot, 23585, "render_library")
    finally:
        finish_quietly(h)
        server.stop()
    return ok, shared_tmp


def run_restart(binary: Path, root: Path, rows: list[dict[str, Any]], shared_tmp: Path) -> bool:
    out = root / "restart-persistence"
    h, _, server = launch_dynamic(binary, out, shared_tmp, 1120, 700, "dark")
    ok = True
    try:
        open_settings_advanced(h)
        compact_tracks = pressed(h, "Компактные треки")
        speed = pressed(h, "1.25x")
        crossfade = pressed(h, "1.5с")
        prefetch = pressed(h, "Баланс", occurrence=1)
        settings = read_settings(shared_tmp)
        shot = h.capture("restart-00-settings-persistence")
        ok &= add(rows, root, "restart", "local settings choices persist across restart", "compact tracks, selected speed/crossfade/prefetch and library sort survive process restart", f"compact_tracks={compact_tracks} speed1.25={speed} crossfade1.5={crossfade} prefetch_balanced={prefetch} settings_sort={settings.get('library_sort')} compact_setting={settings.get('compact_tracklist')}", compact_tracks and speed and crossfade and prefetch and settings.get("compact_tracklist") is True, shot, 4456, "canonical_switch")
        open_library(h)
        click_visible(h, "Альбомы")
        reverse = pressed(h, "сначала старые")
        shot = h.capture("restart-01-library-sort-persistence")
        ok &= add(rows, root, "restart", "library reverse sort persists across restart", "reverse sort remains pressed after process restart", f"reverse={reverse} settings_sort={settings.get('library_sort')}", reverse, shot, 23778, "render_library")
    finally:
        finish_quietly(h)
        server.stop()
    return ok


def run_visual(binary: Path, root: Path, rows: list[dict[str, Any]]) -> bool:
    ok = True
    for width, height, theme, page in [
        (700, 700, "light", "nonmusic"),
        (900, 700, "light", "library"),
        (1120, 700, "light", "settings"),
    ]:
        out = root / f"visual-{width}-{theme}-{page}"
        h, _, server = launch_dynamic(binary, out, None, width, height, theme)
        try:
            if page == "nonmusic":
                open_nonmusic(h)
                ensure(h, MIX)
            elif page == "library":
                open_library(h)
                click_visible(h, "Альбомы")
            else:
                open_settings_advanced(h)
            shot = h.capture(f"visual-{width}x{height}-{theme}-{page}")
            if page == "nonmusic":
                relevant = states_ok(h, MIX)[0] or h.object_extents(MIX) is not None
            elif page == "library":
                relevant = pressed(h, "Альбомы")
            else:
                relevant = h.object_extents("Светлая тема") is not None or ensure(h, "Светлая тема")
            ok &= add(rows, root, "visual", f"{width}x{height} {theme} {page}", "representative dynamic controls remain visible/reachable in requested compact/desktop light capture", f"relevant={relevant}", relevant, shot, None, "")
        finally:
            finish_quietly(h)
            server.stop()
    return ok


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", default="target/release/yandexfast")
    parser.add_argument("--output", required=True)
    args = parser.parse_args()
    root = Path(args.output)
    shutil.rmtree(root, ignore_errors=True)
    root.mkdir(parents=True, exist_ok=True)
    binary = Path(args.binary).resolve()
    rows: list[dict[str, Any]] = []
    started = time.time()
    ok, shared_tmp = run_primary(binary, root, rows)
    ok = run_restart(binary, root, rows, shared_tmp) and ok
    ok = run_visual(binary, root, rows) and ok
    summary = {
        "rows": len(rows),
        "pass": sum(row["status"] == "PASS" for row in rows),
        "fail": sum(row["status"] == "FAIL" for row in rows),
        "blocked": sum(row["status"] == "BLOCKED" for row in rows),
        "unsupported": sum(row["status"] == "UNSUPPORTED" for row in rows),
        "seconds": round(time.time() - started, 2),
        "failed_rows": [row["id"] for row in rows if row["status"] == "FAIL"],
    }
    (root / "summary.json").write_text(json.dumps(summary, ensure_ascii=False, indent=2))
    write_matrix(root, rows)
    print(json.dumps(summary, ensure_ascii=False, indent=2), flush=True)
    return 0 if summary["fail"] == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
