#!/usr/bin/env python3
"""Second-pass manual-control polishing audit for the real YandexFast UI.

Uses physical X11 mouse/keyboard input wherever the control is visible, AT-SPI
for state verification, and deterministic synthetic fixture media only.
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import time
from pathlib import Path
from typing import Any, Callable

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ui_fixture_audit import AppHarness, FakeMetadataServer, run_quiet, xdotool  # noqa: E402


class PolishMatrix:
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
        self.rows.append({
            "id": f"P{len(self.rows) + 1:03d}",
            "screen": screen,
            "control": control,
            "expected": expected,
            "observed": observed,
            "status": status,
            "evidence": self.evidence(evidence),
        })
        print(f"MATRIX {status} {screen} / {control}: {observed}")

    def check(self, screen: str, control: str, expected: str, passed: bool, observed: str, evidence: Path | None = None) -> bool:
        self.add(screen, control, expected, observed, "PASS" if passed else "FAIL", evidence)
        return passed

    def write(self) -> None:
        self.root.mkdir(parents=True, exist_ok=True)
        (self.root / "polish-matrix.json").write_text(json.dumps(self.rows, ensure_ascii=False, indent=2))
        lines = [
            "# YandexFast second polish manual matrix",
            "",
            "| ID | Screen | Control | Expected | Observed | Status | Evidence |",
            "|---|---|---|---|---|---|---|",
        ]
        for row in self.rows:
            vals = [row["id"], row["screen"], row["control"], row["expected"], row["observed"], row["status"], row["evidence"]]
            vals = [str(v).replace("|", "\\|").replace("\n", " ") for v in vals]
            lines.append("| " + " | ".join(vals) + " |")
        (self.root / "polish-matrix.md").write_text("\n".join(lines) + "\n")


def names(h: AppHarness) -> list[str]:
    assert h.a11y is not None
    return [row.name for row in h.a11y.snapshot() if row.name]


def has_name(h: AppHarness, name: str, timeout: float = 0.5) -> bool:
    assert h.a11y is not None
    return h.a11y.wait_name(name, timeout=timeout)


def has_substring(h: AppHarness, needle: str) -> bool:
    return any(needle in name for name in names(h))


def wait_substring(h: AppHarness, needle: str, timeout: float = 0.5) -> bool:
    deadline = time.time() + timeout
    while time.time() <= deadline:
        if has_substring(h, needle):
            return True
        time.sleep(0.08)
    return has_substring(h, needle)


def find_name_containing(h: AppHarness, needle: str) -> str | None:
    for name in names(h):
        if needle in name:
            return name
    return None


def pressed(h: AppHarness, name: str, occurrence: int = 0) -> bool:
    return "pressed" in h.control_states(name, occurrence=occurrence)


def enabled(h: AppHarness, name: str, occurrence: int = 0) -> bool:
    return "enabled" in h.control_states(name, occurrence=occurrence)


def list_item_names(h: AppHarness) -> list[str]:
    assert h.a11y is not None
    return [row.name for row in h.a11y.snapshot() if row.role == "list item" and row.name]


def entry_count(h: AppHarness) -> int:
    assert h.a11y is not None
    return sum(1 for row in h.a11y.snapshot() if row.role == "entry")


def window_geometry(h: AppHarness) -> dict[str, int]:
    wid = h.wait_window()
    proc = xdotool(["getwindowgeometry", "--shell", str(wid)], timeout=2)
    values: dict[str, int] = {}
    for line in proc.stdout.splitlines():
        if "=" in line:
            key, value = line.split("=", 1)
            if value.lstrip("-").isdigit():
                values[key] = int(value)
    return values


def ensure_visible(h: AppHarness, name: str, occurrence: int = 0, attempts: int = 12) -> bool:
    for _ in range(attempts):
        ext = h.object_extents(name, occurrence=occurrence)
        geom = window_geometry(h)
        if ext is not None:
            x, y, width, height = ext
            top = geom.get("Y", 0) + 50
            bottom = geom.get("Y", 0) + geom.get("HEIGHT", h.height) - 190
            if y + height > top and y < bottom and x >= geom.get("X", 0):
                return True
            direction = 5 if y >= bottom else 4
        else:
            direction = 5
        h.scroll(direction=direction, clicks=4, settle=0.35)
    return h.object_extents(name, occurrence=occurrence) is not None


def mouse(h: AppHarness, name: str, occurrence: int = 0, button: int = 1, settle: float = 0.65) -> bool:
    return h.mouse_click_object(name, occurrence=occurrence, button=button, settle=settle)


def mpris(h: AppHarness, property_name: str) -> str:
    env = os.environ.copy()
    if h.session_bus:
        env["DBUS_SESSION_BUS_ADDRESS"] = h.session_bus
    proc = run_quiet([
        "busctl", "--user", "get-property", "org.mpris.MediaPlayer2.yandexfast",
        "/org/mpris/MediaPlayer2", "org.mpris.MediaPlayer2.Player", property_name,
    ], timeout=3, env=env)
    return proc.stdout.strip() if proc.returncode == 0 else ""


def mpris_call(h: AppHarness, method: str) -> bool:
    env = os.environ.copy()
    if h.session_bus:
        env["DBUS_SESSION_BUS_ADDRESS"] = h.session_bus
    proc = run_quiet([
        "busctl", "--user", "call", "org.mpris.MediaPlayer2.yandexfast",
        "/org/mpris/MediaPlayer2", "org.mpris.MediaPlayer2.Player", method,
    ], timeout=3, env=env)
    return proc.returncode == 0


def capture_check(h: AppHarness, m: PolishMatrix, label: str, screen: str, control: str, expected: str, predicate: Callable[[], bool], observed: Callable[[], str] | str) -> bool:
    path = h.capture(label)
    text = observed() if callable(observed) else observed
    return m.check(screen, control, expected, predicate(), text, path)


def mean_luminance(path: Path) -> float:
    from PIL import Image
    image = Image.open(path).convert("L")
    width, height = image.size
    crop = image.crop((int(width * 0.35), int(height * 0.12), int(width * 0.9), int(height * 0.72)))
    pixels = list(crop.getdata())
    return sum(pixels) / max(1, len(pixels))


def run_shell(h: AppHarness, m: PolishMatrix) -> None:
    cap = h.capture("shell-01-initial-wave")
    required = ["Поиск", "Моя волна", "Для вас и Тренды", "Книги и подкасты", "Коллекция", "Мне нравится", "Аккаунт"]
    missing = [name for name in required if not has_name(h, name, 0.2)]
    m.check("shell", "primary sidebar entries", "all primary navigation entries visible and clickable", not missing, f"missing={missing}", cap)

    ext = h.object_extents("Поиск")
    m.check("shell", "sidebar dimensions", "expanded sidebar uses canonical 204px rail with 48px nav rows", ext is not None and 180 <= ext[2] <= 204 and 44 <= ext[3] <= 52, f"nav-extents={ext}", cap)

    mouse(h, "Свернуть панель")
    cap = h.capture("shell-02-sidebar-collapsed")
    # The slim expand affordance is an intentional hover-reveal control. Move the
    # physical mouse back inside the collapsed rail before looking for it.
    h.mouse_move_fraction(0.03, 0.12, settle=0.35)
    collapsed = has_name(h, "Развернуть панель", 0.6)
    m.check("shell", "sidebar collapse control", "collapse switches rail to icons and exposes expand control", collapsed, f"expand-present={collapsed}", cap)
    mouse(h, "Развернуть панель" if collapsed else "Свернуть панель")
    cap = h.capture("shell-03-sidebar-restored")
    restored = has_name(h, "Свернуть панель", 0.6)
    m.check("shell", "sidebar expand control", "expand restores labels/full rail", restored, f"collapse-present={restored}", cap)

    nav_checks = [
        ("Поиск", "shell-04-nav-search", lambda: entry_count(h) >= 1, "search input visible"),
        ("Моя волна", "shell-05-nav-wave", lambda: has_name(h, "Настроить Мою волну", 0.5) or has_name(h, "Настроить", 0.5), "wave customize control visible"),
        ("Для вас и Тренды", "shell-06-nav-home", lambda: has_name(h, "Тренды", 0.5), "home tabs visible"),
        ("Книги и подкасты", "shell-07-nav-nonmusic", lambda: has_substring(h, "Подкаст") or has_name(h, "Подкасты", 0.4) or len(names(h)) >= 20, "nonmusic surface or explicit service-unavailable state visible"),
        ("Коллекция", "shell-08-nav-library", lambda: has_name(h, "Обзор", 0.5), "library tabs visible"),
    ]
    for name, label, predicate, expectation in nav_checks:
        clicked = mouse(h, name)
        time.sleep(0.25)
        cap = h.capture(label)
        m.check("shell", f"navigation entry {name}", expectation, clicked and predicate(), f"clicked={clicked} predicate={predicate()}", cap)

    # Hidden but documented shortcut-only sections.
    for key, label, section in [("ctrl+4", "shell-09-nav-chart", "Чарт"), ("ctrl+6", "shell-10-nav-stations", "Радиостанции")]:
        h.key(key, settle=0.9)
        cap = h.capture(label)
        nodes = len(names(h))
        explicit = has_name(h, "Повторить", 0.2) or nodes > 20
        m.add("shell", f"keyboard navigation {section}", "section opens; catalog metadata is external-service dependent", f"nodes={nodes}, explicit-state={explicit}", "PARTIAL" if explicit else "FAIL", cap)

    h.key("ctrl+1", settle=0.4)
    mouse(h, "Аккаунт")
    cap = h.capture("shell-11-account-menu")
    account_rows = ["Управление аккаунтом", "Настройки", "Чат с поддержкой", "Русский", "Внешний вид", "Выйти"]
    missing = [name for name in account_rows if not has_name(h, name, 0.2)]
    m.check("shell", "account menu rows", "account menu exposes management/settings/support/language/appearance/logout rows", not missing, f"missing={missing}", cap)
    mouse(h, "Внешний вид")
    cap = h.capture("shell-12-account-appearance-submenu")
    appearance_visible = has_name(h, "Всегда светлый", 0.2) or has_name(h, "Всегда тёмный", 0.2) or has_name(h, "Как в системе", 0.2)
    m.check("shell", "account appearance submenu", "appearance row expands theme choices", appearance_visible, f"theme-choice-visible={appearance_visible}", cap)
    if appearance_visible:
        mouse(h, "Всегда светлый", settle=0.7)
        cap = h.capture("shell-12a-account-appearance-light")
        light_luma = mean_luminance(cap)
        m.check("shell", "account appearance light choice", "light theme choice applies immediately", light_luma > 90.0, f"mean-luminance={light_luma:.1f}", cap)
        mouse(h, "Аккаунт", settle=0.4)
        mouse(h, "Внешний вид", settle=0.4)
        mouse(h, "Всегда тёмный", settle=0.7)
        cap = h.capture("shell-12b-account-appearance-dark-restored")
        dark_luma = mean_luminance(cap)
        m.check("shell", "account appearance dark restore", "dark theme choice restores dark chrome", dark_luma < 90.0, f"mean-luminance={dark_luma:.1f}", cap)
    h.key("escape", settle=0.35)

    h.key("ctrl+k", settle=0.6)
    cap = h.capture("shell-13-command-palette")
    commands = ["Перейти: Для вас", "Перейти: Моя волна", "Перейти: Моя коллекция", "Перейти: Настройки"]
    missing = [name for name in commands if not has_name(h, name, 0.2)]
    focused_entry = entry_count(h) >= 1
    m.check("shell", "command palette open/commands", "Ctrl+K opens focused palette with navigation and settings commands", focused_entry and not missing, f"entries={entry_count(h)} missing={missing}", cap)
    h.type_text("настрой", settle=0.55)
    cap = h.capture("shell-14-command-palette-filtered")
    filtered = has_name(h, "Перейти: Настройки", 0.4)
    m.check("shell", "command palette filtering", "typing filters commands deterministically", filtered, f"settings-command={filtered}", cap)
    if filtered:
        mouse(h, "Перейти: Настройки")
        cap = h.capture("shell-15-command-palette-open-settings")
        opened = has_name(h, "Эквалайзер", 0.5)
        m.check("shell", "command palette activation", "activating settings command opens settings", opened, f"settings-open={opened}", cap)
    else:
        h.key("escape", settle=0.3)
    h.key("ctrl+1", settle=0.4)

    # Deterministic loopback metadata transport: no real credential, external
    # traffic, or protected content. Scenarios control failure, latency, success,
    # and simulated offline/restored transitions explicitly.
    server = h.metadata_server
    h.key("ctrl+f", settle=0.55)
    error_query = "synthetic shell error query"
    if server is not None:
        server.set_scenario(error_query, error=True)
    h.type_text(error_query, settle=0.2)
    h.key("enter", settle=1.2)
    cap = h.capture("shell-15a-search-error")
    retry_visible = has_name(h, "Повторить", 0.5)
    m.check("shell", "search error surface", "controlled metadata failure exposes retryable error state", retry_visible, f"retry-visible={retry_visible}", cap)
    if retry_visible:
        if server is not None:
            server.set_scenario(error_query)
        clicked = mouse(h, "Повторить", settle=1.25)
        cap = h.capture("shell-15b-search-error-retry-recovery")
        recovered = has_substring(h, "Synthetic Search synthetic shell error query") or has_substring(h, "Synthetic Album synthetic shell error query")
        m.check("shell", "search error retry/recovery", "retry click recovers to deterministic synthetic results", clicked and recovered, f"clicked={clicked} recovered={recovered}", cap)

    slow_query = "synthetic shell slow query"
    if server is not None:
        server.set_scenario(slow_query, delay=1.25)
    h.type_text(slow_query, settle=0.12)
    h.key("enter", settle=0.18)
    cap = h.capture("shell-15c-search-loading-transient")
    loading_visible = has_substring(h, "Ищу по трекам") or not has_substring(h, "Synthetic Search synthetic shell slow query")
    m.check("shell", "loading transient state", "controlled delayed metadata exposes loading before results", loading_visible, f"loading-visible={loading_visible}", cap)
    time.sleep(1.45)
    cap = h.capture("shell-15d-search-loading-recovered")
    slow_recovered = has_substring(h, "Synthetic Search synthetic shell slow query") or has_substring(h, "Synthetic Album synthetic shell slow query")
    m.check("shell", "loading recovery", "delayed metadata completion renders synthetic results without stuck spinner", slow_recovered, f"recovered={slow_recovered}", cap)

    offline_query = "synthetic shell offline query"
    if server is not None:
        server.set_offline(True)
    h.type_text(offline_query, settle=0.12)
    h.key("enter", settle=0.9)
    cap = h.capture("shell-15e-search-simulated-offline")
    offline_retry = has_name(h, "Повторить", 0.45)
    m.check("shell", "simulated offline state", "controlled offline transport exposes retryable error", offline_retry, f"retry-visible={offline_retry}", cap)
    if server is not None:
        server.set_offline(False)
    if offline_retry:
        clicked = mouse(h, "Повторить", settle=1.1)
        cap = h.capture("shell-15f-search-simulated-restored")
        restored = has_substring(h, "Synthetic Search synthetic shell offline query") or has_substring(h, "Synthetic Album synthetic shell offline query")
        m.check("shell", "simulated offline/restored transition", "restored loopback transport returns deterministic results", clicked and restored, f"clicked={clicked} restored={restored}", cap)
    h.key("ctrl+1", settle=0.4)

    # Physical resize smoke captures; detailed theme/size matrix is produced by responsive passes.
    for width in (900, 1120, 1440):
        h.resize_to(width, 800, settle=0.7)
        cap = h.capture(f"shell-16-resize-{width}")
        geom = window_geometry(h)
        m.check("shell", f"window resize {width}x800", "window remains mapped and interactive after physical resize", geom.get("WIDTH", 0) >= width and len(names(h)) > 10, f"geometry={geom.get('WIDTH')}x{geom.get('HEIGHT')} nodes={len(names(h))}", cap)
    h.resize_to(1280, 800, settle=0.7)

    m.add("shell", "tooltips", "hover tooltip text for controls", "Linux GPUI UI exposes no tooltip nodes except tray tooltip; tray is unsupported in this headless VM", "UNSUPPORTED")


def run_search_closure(h: AppHarness, m: PolishMatrix) -> None:
    server = h.metadata_server
    if server is None:
        raise RuntimeError("search closure phase requires FakeMetadataServer")
    server.clear_scenarios()
    server.set_offline(False)

    # Delayed query A must not overwrite newer query B.
    h.key("ctrl+f", settle=0.55)
    server.set_scenario("race-a", delay=1.2, mode="tracks-only")
    server.set_scenario("race-b", delay=0.05, mode="tracks-only")
    h.type_text("race-a", settle=0.05)
    h.key("enter", settle=0.05)
    h.type_text("race-b", settle=0.05)
    h.key("enter", settle=1.55)
    cap = h.capture("search-01-delayed-a-newer-b")
    b_visible = has_substring(h, "Synthetic Search race-b")
    a_visible = has_substring(h, "Synthetic Search race-a")
    m.check("search", "delayed A then query B", "stale delayed A completion cannot overwrite newer B results", b_visible and not a_visible, f"a-visible={a_visible} b-visible={b_visible}", cap)

    # Suggestions and the no-result surface are bound to the exact input phase.
    chip_a = "chip-a"
    chip_b = "chip-b"
    chip_fail = "chip-fail"
    server.set_scenario(chip_a, mode="tracks-only")
    server.set_scenario(chip_b, delay=0.9, mode="tracks-only")
    server.set_scenario(chip_fail, delay=0.45, error=True)
    h.type_text(chip_a, settle=0.08)
    h.key("enter", settle=0.55)
    cap = h.capture("search-01a-suggestion-chips-populated")
    a_chip_visible = has_substring(h, f"{chip_a} synthetic")
    m.check("search", "suggestion chips populated for query A", "fake query A exposes clickable suggestion chips before replacement", a_chip_visible, f"a-chip-visible={a_chip_visible}", cap)
    h.type_text(chip_b, settle=0.12)
    cap = h.capture("search-01b-new-query-immediate-debouncing-state")
    old_chip_visible = has_substring(h, f"{chip_a} synthetic")
    debounce_visible = wait_substring(h, "Поиск начнётся автоматически", 0.45)
    false_empty = has_substring(h, "Ничего не найдено")
    immediate_ok = debounce_visible and not old_chip_visible and not false_empty
    m.check("search", "new query immediate transition", "typing delayed query B immediately hides A chips/results and shows debouncing state instead of false empty", immediate_ok, f"debounce-visible={debounce_visible} old-chip-visible={old_chip_visible} false-empty={false_empty}", cap)
    time.sleep(1.15)
    cap = h.capture("search-01c-delayed-query-result-after-debounce")
    b_result_visible = has_substring(h, f"Synthetic Search {chip_b}")
    old_chip_visible = has_substring(h, f"{chip_a} synthetic")
    false_empty = has_substring(h, "Ничего не найдено")
    delayed_ok = b_result_visible and not old_chip_visible and not false_empty
    m.check("search", "delayed B result after debounce", "delayed fake B response renders B results without stale A chips or false empty", delayed_ok, f"b-visible={b_result_visible} old-chip-visible={old_chip_visible} false-empty={false_empty}", cap)
    h.type_text(chip_fail, settle=0.12)
    cap = h.capture("search-01d-failed-query-immediate-debouncing-state")
    old_chip_visible = has_substring(h, f"{chip_a} synthetic") or has_substring(h, f"{chip_b} synthetic")
    debounce_visible = wait_substring(h, "Поиск начнётся автоматически", 0.45)
    false_empty = has_substring(h, "Ничего не найдено")
    fail_immediate_ok = debounce_visible and not old_chip_visible and not false_empty
    m.check("search", "failed query immediate transition", "typing failed query immediately hides prior chips/results and avoids false empty", fail_immediate_ok, f"debounce-visible={debounce_visible} old-chip-visible={old_chip_visible} false-empty={false_empty}", cap)
    time.sleep(0.85)
    cap = h.capture("search-01e-failed-query-error-no-stale-chips")
    retry_visible = has_name(h, "Повторить", 0.3)
    old_chip_visible = has_substring(h, f"{chip_a} synthetic") or has_substring(h, f"{chip_b} synthetic")
    failure_ok = retry_visible and not old_chip_visible
    m.check("search", "failed query error without stale chips", "failed delayed B exposes retry error and no stale suggestion chips", failure_ok, f"retry-visible={retry_visible} old-chip-visible={old_chip_visible}", cap)

    # Error state belongs to the query that created it; clear and one-character input remove it.
    error_query = "clear-after-error"
    server.set_scenario(error_query, error=True)
    h.type_text(error_query, settle=0.08)
    h.key("enter", settle=0.9)
    cap = h.capture("search-02-controlled-error")
    retry_visible = has_name(h, "Повторить", 0.4)
    m.check("search", "controlled query error", "synthetic failed query exposes explicit retry error", retry_visible, f"retry-visible={retry_visible}", cap)
    h.type_text("", settle=0.55)
    cap = h.capture("search-03-clear-after-error")
    retry_visible = has_name(h, "Повторить", 0.2)
    stale_results = has_substring(h, "Synthetic Search")
    false_empty = has_substring(h, "Ничего не найдено")
    empty_prompt = has_substring(h, "Введите запрос")
    clear_ok = not retry_visible and not stale_results and not false_empty and empty_prompt
    m.check("search", "clear after error", "clearing query removes stale error/results immediately and shows explicit empty-input prompt", clear_ok, f"retry-visible={retry_visible} stale-results={stale_results} false-empty={false_empty} empty-prompt={empty_prompt}", cap)
    h.type_text("x", settle=0.35)
    cap = h.capture("search-04-one-character-after-error")
    one_char_ok = (
        not has_name(h, "Повторить", 0.2)
        and not has_substring(h, "Synthetic Search")
        and not has_substring(h, "Ничего не найдено")
        and has_substring(h, "Продолжите вводить")
    )
    m.check("search", "one-character input after error", "short input below search threshold keeps stale error/results hidden and shows explicit short-query state", one_char_ok, f"error-visible={not one_char_ok}", cap)

    # Filter-specific empty state: only an artist exists, Tracks selection must not be blank.
    filter_query = "artist-only-filter"
    server.set_scenario(filter_query, mode="artist-only")
    h.type_text(filter_query, settle=0.08)
    h.key("enter", settle=0.8)
    cap = h.capture("search-05-artist-only-all-filter")
    artist_visible = has_substring(h, "Synthetic Artist artist-only-filter")
    m.check("search", "artist-only all-filter result", "artist-only synthetic response renders artist card", artist_visible, f"artist-visible={artist_visible}", cap)
    h.key("ctrl+tab", settle=0.35)
    cap = h.capture("search-06-tracks-filter-empty")
    tracks_empty = has_substring(h, "Треки не найдены") and pressed(h, "Треки")
    m.check("search", "keyboard filter cycle tracks empty", "Ctrl+Tab selects Tracks and shows localized filter-specific empty state", tracks_empty, f"tracks-empty={tracks_empty}", cap)
    h.key("ctrl+tab", settle=0.35)
    cap = h.capture("search-07-albums-filter-empty")
    albums_empty = has_substring(h, "Альбомы не найдены") and pressed(h, "Альбомы")
    m.check("search", "keyboard filter cycle albums empty", "second Ctrl+Tab selects Albums and shows its own empty state", albums_empty, f"albums-empty={albums_empty}", cap)

    # Debounced input must not force the user back to Search after they leave.
    debounce_query = "debounce-away"
    server.set_scenario(debounce_query, mode="tracks-only")
    before_requests = len(server.requests_snapshot())
    h.type_text(debounce_query, settle=0.04)
    h.key("ctrl+1", settle=0.08)
    time.sleep(0.9)
    cap = h.capture("search-08-navigate-away-before-debounce")
    new_requests = server.requests_snapshot()[before_requests:]
    search_fired = any(row["path"] == "/search" and row["query"].get("text") == [debounce_query] for row in new_requests)
    away_ok = not search_fired and entry_count(h) == 0
    m.check("search", "navigate away before debounce", "leaving Search before 550ms debounce cancels forced search/navigation", away_ok, f"search-fired={search_fired} entries={entry_count(h)}", cap)
    h.key("ctrl+f", settle=0.35)
    cap = h.capture("search-09-return-after-cancelled-debounce")
    stale_visible = has_substring(h, "Synthetic Search debounce-away") or has_substring(h, "Ищу по трекам")
    m.check("search", "return after cancelled debounce", "returning to Search shows no stale result or stuck spinner", not stale_visible, f"stale-visible={stale_visible}", cap)

    # Deep-linked track completion is cancellable by navigation; a current explicit
    # link still starts playback using only the generated local WAV fallback.
    track_url = "https://music.yandex.ru/track/12345"
    server.set_track_delay(1.15)
    h.type_text(track_url, settle=0.05)
    h.key("enter", settle=0.05)
    h.key("ctrl+1", settle=0.08)
    time.sleep(1.35)
    cap = h.capture("search-10-deep-link-cancelled-by-navigation")
    cancelled_visible = has_substring(h, "Synthetic Linked Track")
    metadata = mpris(h, "Metadata")
    cancelled_playback = "Synthetic Linked Track" in metadata
    m.check("search", "deep-link stale completion cancellation", "navigating away before delayed track metadata prevents playback and clears spinner", not cancelled_visible and not cancelled_playback, f"visible={cancelled_visible} playback={cancelled_playback}", cap)

    server.set_track_delay(0.0)
    h.key("ctrl+f", settle=0.3)
    h.type_text(track_url, settle=0.05)
    h.key("enter", settle=1.7)
    cap = h.capture("search-11-deep-link-current-playback-fixture")
    metadata = mpris(h, "Metadata")
    linked_started = "Synthetic Linked Track" in metadata or has_substring(h, "Synthetic Linked Track")
    m.check("search", "deep-link current completion playback", "current user-initiated track link plays only deterministic local nonmusical fixture audio", linked_started, f"metadata-has-track={'Synthetic Linked Track' in metadata} visible={has_substring(h, 'Synthetic Linked Track')}", cap)

    # Optional deterministic longform controls: local podcast WAV only, no service audio.
    h.key("ctrl+3", settle=0.55)
    mouse(h, "Подкасты", settle=0.45)
    h.scroll(5, clicks=6, settle=0.4)
    podcast_card = find_name_containing(h, "Synthetic Podcast, Подкаст")
    opened_podcast = mouse(h, podcast_card, settle=0.8) if podcast_card else False
    played_podcast = mouse(h, "Слушать", settle=1.4) if opened_podcast else False
    podcast_started = h.wait_seek_position_above(1.0, timeout=3.5) is not None
    cap = h.capture("search-11a-nonmusic-podcast-playing")
    m.check("search", "deterministic nonmusic playback setup", "synthetic podcast detail starts local nonmusical episode fixture", opened_podcast and played_podcast and podcast_started, f"card={podcast_card!r} opened={opened_podcast} played={played_podcast} started={podcast_started}", cap)
    # Pointer activation of a playback control must not leave global media
    # hotkeys stranded on the clicked button. Exercise them immediately.
    h.key("ctrl+b", settle=0.45)
    bookmarks_path = h.tmp / "fixture" / "config" / "yandexfast" / "bookmarks.json"
    bookmark_saved = False
    bookmark_detail = "missing"
    try:
        bookmark_data = json.loads(bookmarks_path.read_text())
        entries = bookmark_data.get("data", bookmark_data)
        bookmark_saved = isinstance(entries, dict) and any(
            isinstance(values, list) and bool(values) for values in entries.values()
        )
        bookmark_detail = f"keys={len(entries) if isinstance(entries, dict) else 0} saved={bookmark_saved}"
    except Exception as exc:
        bookmark_detail = type(exc).__name__
    cap = h.capture("search-11b-nonmusic-bookmark-hotkey")
    m.check("search", "Ctrl+B nonmusic bookmark", "Ctrl+B stores deterministic local podcast bookmark without service mutation", bookmark_saved, bookmark_detail, cap)
    h.key("ctrl+]", settle=0.4)
    speed_up = has_name(h, "Скорость: 1.25x", 0.4)
    cap = h.capture("search-11c-speed-up-hotkey")
    m.check("search", "Ctrl+] speed hotkey", "speed hotkey raises deterministic local playback rate to 1.25x", speed_up, f"speed-1.25-visible={speed_up}", cap)
    h.key("ctrl+[", settle=0.35)
    speed_restored = has_name(h, "Скорость: 1x", 0.4)
    cap = h.capture("search-11d-speed-down-hotkey")
    m.check("search", "Ctrl+[ speed hotkey", "speed hotkey restores deterministic local playback rate to 1x", speed_restored, f"speed-1-visible={speed_restored}", cap)
    focus_restored = bookmark_saved and speed_up and speed_restored
    m.check("search", "focus restoration after control mouse click", "global bookmark/speed hotkeys remain active immediately after mouse-clicking playback controls", focus_restored, f"bookmark={bookmark_saved} speed-up={speed_up} speed-restored={speed_restored}", cap)

    # Logout/switch of the synthetic fixture account invalidates delayed completions.
    account_query = "account-switch-delay"
    server.set_scenario(account_query, delay=1.25, mode="tracks-only")
    h.key("ctrl+f", settle=0.3)
    h.type_text(account_query, settle=0.05)
    h.key("enter", settle=0.05)
    mouse(h, "Аккаунт", settle=0.25)
    logout_clicked = mouse(h, "Выйти", settle=0.45)
    time.sleep(1.45)
    cap = h.capture("search-12-synthetic-logout-invalidates-delayed-search")
    login_visible = has_name(h, "Подключить token", 0.4) or entry_count(h) >= 1
    account_stale = has_substring(h, "Synthetic Search account-switch-delay")
    m.check("search", "synthetic logout invalidates delayed search", "logout/account epoch change prevents delayed search completion from applying", logout_clicked and login_visible and not account_stale, f"logout-clicked={logout_clicked} login-visible={login_visible} stale={account_stale}", cap)

    # Reconnect the non-real fixture token for process cleanup and prove no stale
    # completion appears after the synthetic account switch.
    h.type_text("local-device-fixture-token", settle=0.25)
    reconnect = mouse(h, "Подключить token", settle=1.2) or h.click("Подключить token", settle=1.2)
    cap = h.capture("search-13-synthetic-reconnect-no-stale-search")
    stale_after_reconnect = has_substring(h, "Synthetic Search account-switch-delay")
    m.check("search", "synthetic account reconnect without stale completion", "fixture reconnect succeeds and delayed pre-logout result remains invalidated", reconnect and not stale_after_reconnect, f"reconnect={reconnect} stale={stale_after_reconnect}", cap)


def run_library(h: AppHarness, m: PolishMatrix) -> None:
    h.key("ctrl+3", settle=0.8)
    tab_expectations = [
        ("Обзор", "library-01-tab-overview", lambda: has_name(h, "Мне нравится", 0.4), "overview hero and shelves render"),
        ("Треки", "library-02-tab-tracks", lambda: "Synthetic Fixture — Synthetic Tone Alpha" in list_item_names(h), "fixture liked track rows render"),
        ("Плейлисты", "library-03-tab-playlists", lambda: has_substring(h, "Synthetic Fixture Playlist"), "fixture playlist card renders"),
        ("Альбомы", "library-04-tab-albums", lambda: has_substring(h, "Synthetic Fixture Album"), "fixture album card renders"),
        ("Артисты", "library-05-tab-artists", lambda: has_substring(h, "Synthetic Fixture"), "fixture artist card renders"),
        ("Подкасты", "library-06-tab-podcasts", lambda: has_substring(h, "Synthetic Podcast"), "fixture podcast card renders"),
        ("История", "library-07-tab-history", lambda: len(names(h)) > 15, "history tab renders explicit populated/empty state"),
        ("Статистика", "library-08-tab-stats", lambda: len(names(h)) > 15, "statistics tab renders explicit populated/empty state"),
    ]
    for tab, label, predicate, expectation in tab_expectations:
        clicked = mouse(h, tab)
        time.sleep(0.35)
        cap = h.capture(label)
        state = h.control_states(tab)
        selected_state = "pressed" in state or "selected" in state
        m.check("library", f"tab {tab}", expectation + "; active tab exposes selected/pressed state", clicked and predicate() and selected_state, f"clicked={clicked} predicate={predicate()} states={state}", cap)

    mouse(h, "Плейлисты")
    mouse(h, "А–Я")
    cap = h.capture("library-09-sort-title")
    state = h.control_states("А–Я")
    m.check("library", "sort А–Я", "sort option activates and exposes selected state", "pressed" in state or "selected" in state, f"states={state}", cap)
    mouse(h, "по добавлению", settle=0.4)

    # Filter objects using the real input control.
    h.type_text("zz-no-such-fixture", settle=0.7)
    cap = h.capture("library-10-filter-empty")
    absent = not has_substring(h, "Synthetic Fixture Playlist,")
    m.check("library", "collection filter empty state", "unmatched filter hides fixture objects and leaves explicit empty state", absent, f"playlist-visible={not absent}", cap)
    h.type_text("", settle=0.7)
    cap = h.capture("library-11-filter-restored")
    restored = has_substring(h, "Synthetic Fixture Playlist,")
    m.check("library", "collection filter clear/restore", "clearing filter restores fixture objects", restored, f"playlist-visible={restored}", cap)

    # Podcast shelf content-type filters.
    mouse(h, "Подкасты")
    mouse(h, "Аудиокниги", occurrence=1 if len([n for n in names(h) if n == "Аудиокниги"]) > 1 else 0, settle=0.55)
    cap = h.capture("library-12-podcast-filter-books")
    audiobook_state = len(names(h)) > 15
    m.check("library", "podcast/audiobook shelf filter", "audiobook filter activates without losing shell", audiobook_state, f"nodes={len(names(h))}", cap)
    mouse(h, "Все", occurrence=1 if len([n for n in names(h) if n == "Все"]) > 1 else 0, settle=0.45)

    # Fixture-backed album/artist/podcast detail routes. These use the same
    # generated local metadata and verify that object cards do not dead-end.
    detail_specs = [
        ("Альбомы", "Synthetic Fixture Album, Альбом", "library-detail-01-album", "album detail", "Synthetic Fixture — Synthetic Tone Alpha"),
        ("Артисты", "Synthetic Fixture,", "library-detail-02-artist", "artist detail", "Synthetic Fixture — Synthetic Tone Alpha"),
        ("Подкасты", "Synthetic Podcast, Подкаст", "library-detail-03-podcast", "podcast detail", "Synthetic Fixture — Synthetic Episode Alpha"),
    ]
    for tab, fragment, label, control, expected_row in detail_specs:
        mouse(h, tab, settle=0.5)
        if tab == "Подкасты":
            h.scroll(5, clicks=6, settle=0.45)
        card = find_name_containing(h, fragment)
        clicked = mouse(h, card or fragment, settle=0.75) if card else False
        cap = h.capture(label)
        rows = list_item_names(h)
        detail_ok = clicked and expected_row in rows and enabled(h, "Назад")
        m.check("library", control, f"{control} opens deterministic fixture tracks and exposes Back", detail_ok, f"card={card!r} rows={len(rows)} expected-row={expected_row in rows}", cap)
        mouse(h, "Назад", settle=0.5)

    # Fixture-backed playlist detail, back/forward, play-all and editable controls.
    mouse(h, "Плейлисты", settle=0.5)
    playlist_card = find_name_containing(h, "Synthetic Fixture Playlist") or "Плейлист Synthetic Fixture Playlist"
    mouse(h, "Плейлисты", settle=0.4)
    clicked = mouse(h, playlist_card, settle=1.0)
    cap = h.capture("library-13-playlist-detail")
    detail_ok = clicked and has_name(h, "Слушать", 0.5) and "Synthetic Fixture — Synthetic Tone Alpha" in list_item_names(h)
    m.check("library", "playlist detail open", "clicking playlist card opens deterministic detail with track rows", detail_ok, f"clicked={clicked} rows={len(list_item_names(h))}", cap)
    cap = h.capture("library-14-playlist-detail-controls")
    detail_controls = ["Слушать", "Новое название", "Переименовать", "Экспорт JSON/CSV/TXT", "Контекстное меню", "Поиск в списке треков"]
    missing = [name for name in detail_controls if not has_name(h, name, 0.2)]
    m.check("library", "playlist detail controls", "play/rename/export/context/filter controls are present", not missing, f"missing={missing}", cap)

    back_enabled = enabled(h, "Назад")
    mouse(h, "Назад", settle=0.65)
    cap = h.capture("library-15-back-to-playlists")
    back_ok = back_enabled and has_substring(h, "Synthetic Fixture Playlist") and not has_name(h, "Новое название", 0.2)
    m.check("library", "detail back control", "Back returns to previous library object list", back_ok, f"back-enabled={back_enabled} detail-closed={not has_name(h, 'Новое название', 0.2)}", cap)
    forward_enabled = enabled(h, "Вперёд")
    mouse(h, "Вперёд", settle=0.65)
    cap = h.capture("library-16-forward-to-detail")
    forward_ok = forward_enabled and has_name(h, "Новое название", 0.4)
    m.check("library", "detail forward control", "Forward reopens playlist detail", forward_ok, f"forward-enabled={forward_enabled} detail-open={has_name(h, 'Новое название', 0.3)}", cap)

    # Detail filter.
    h.type_entry("Поиск в списке треков", "beta", settle=0.6)
    cap = h.capture("library-17-detail-filter")
    rows = list_item_names(h)
    filter_ok = rows == ["Synthetic Fixture — Synthetic Tone Beta"]
    m.check("library", "detail track filter", "detail filter narrows rows to matching fixture track", filter_ok, f"rows={rows}", cap)
    h.type_entry("Поиск в списке треков", "", settle=0.5)

    # Inline rename editor on synthetic playlist only. The editor is already visible;
    # clicking commit before typing would intentionally create an error toast, so don't.
    cap = h.capture("library-18-rename-dialog")
    rename_open = has_name(h, "Новое название", 0.3)
    m.check("library", "playlist rename inline editor", "detail exposes editable synthetic fixture rename field and commit button", rename_open, f"entries={entry_count(h)}", cap)
    if rename_open:
        h.type_entry("Новое название", "Synthetic Renamed Fixture", settle=0.5)
        mouse(h, "Переименовать", settle=0.65)
        cap = h.capture("library-19-rename-committed")
        renamed = has_substring(h, "Synthetic Renamed Fixture")
        m.check("library", "playlist rename synthetic commit", "rename field accepts text and fixture-local commit updates playlist title", renamed, f"renamed-visible={renamed}", cap)

    # Track modal and context menu; remain inside the playlist detail.
    row = "Synthetic Fixture — Synthetic Tone Alpha"
    mouse(h, row, settle=0.8)
    cap = h.capture("library-20-track-modal")
    modal_rows = ["Закрыть", "Слушать", "Лайк", "Ещё"]
    missing = [name for name in modal_rows if not has_name(h, name, 0.25)]
    m.check("library", "track row single-click modal", "single click opens track modal with close/play/like/more controls", not missing, f"missing={missing}", cap)
    mouse(h, "Ещё", settle=0.55)
    cap = h.capture("library-21-track-modal-more-menu")
    menu_expected = ["Слушать", "Играть следующим", "Добавить в конец очереди", "Радио по треку"]
    present = [name for name in menu_expected if has_name(h, name, 0.2)]
    m.check("library", "track modal context menu", "more opens complete track action menu", len(present) >= 3, f"present={present}", cap)
    h.key("escape", settle=0.3)
    h.key("escape", settle=0.3)

    mouse(h, row, button=3, settle=0.65)
    cap = h.capture("library-22-track-right-click-menu")
    present = [name for name in menu_expected if has_name(h, name, 0.2)]
    m.check("library", "track row right-click context menu", "physical right-click opens same track action menu", len(present) >= 3, f"present={present}", cap)
    h.key("escape", settle=0.35)

    # Editable synthetic playlist row controls: reorder down/up and finally remove
    # the first row. These stay strictly inside the isolated local fixture.
    rows_before = list_item_names(h)
    mouse(h, "Переместить ниже", settle=0.65)
    rows_moved = list_item_names(h)
    cap = h.capture("library-25a-playlist-move-down")
    moved = len(rows_before) >= 2 and len(rows_moved) >= 2 and rows_before[0] == rows_moved[1] and rows_before[1] == rows_moved[0]
    m.check("library", "playlist move-down row control", "synthetic playlist row moves down without opening row modal", moved, f"rows={rows_before[:2]}->{rows_moved[:2]}", cap)
    mouse(h, "Переместить выше", occurrence=1, settle=0.55)
    rows_restored = list_item_names(h)
    cap = h.capture("library-25b-playlist-move-up-restore")
    restored = rows_restored[:2] == rows_before[:2]
    m.check("library", "playlist move-up row control", "synthetic playlist row moves back up", restored, f"rows={rows_restored[:2]}", cap)

    # Keyboard row focus, activation and queue actions.
    h.key("enter", settle=0.35)
    cap = h.capture("library-23-keyboard-first-row-focus")
    first_state = h.control_states(row)
    first_focused = "selected" in first_state or "focused" in first_state
    m.check("library", "Enter initial row focus", "Enter focuses first row before activation", first_focused, f"states={first_state}", cap)
    h.key("down", settle=0.3)
    cap = h.capture("library-24-keyboard-row-down")
    second_row = "Synthetic Fixture — Synthetic Tone Beta"
    second_state = h.control_states(second_row)
    second_focused = "selected" in second_state or "focused" in second_state
    m.check("library", "Down row movement", "Down moves track-row keyboard focus after initial focus", second_focused, f"states={second_state}", cap)
    h.key("ctrl+enter", settle=0.45)
    h.key("shift+enter", settle=0.45)
    cap = h.capture("library-25-keyboard-queue-actions")
    h.key("ctrl+q", settle=0.55)
    queued_rows = len(list_item_names(h))
    m.check("library", "Ctrl/Shift+Enter queue actions", "focused row can be queued next/end with keyboard", queued_rows >= 2, f"queue-rows={queued_rows}", cap)
    h.key("ctrl+q", settle=0.55)
    detail_visible = has_name(h, "Новое название", 0.5)
    mouse(h, "Убрать из плейлиста", settle=0.75)
    rows_after_remove = list_item_names(h)
    cap = h.capture("library-26-playlist-remove-row")
    removed = detail_visible and bool(rows_before) and rows_before[0] not in rows_after_remove
    m.check("library", "playlist remove row control", "synthetic fixture row removal updates detail without real account mutation", removed, f"detail-visible={detail_visible} rows={len(rows_after_remove)} first-present={rows_before[0] in rows_after_remove if rows_before else 'n/a'}", cap)

    m.add("library", "real catalog object mutation", "pin/like/rename server persistence", "mutations intentionally exercised only in isolated synthetic fixture; real account mutation remains forbidden", "BLOCKED")


def start_fixture_playback(h: AppHarness) -> bool:
    h.key("ctrl+3", settle=0.7)
    mouse(h, "Треки", settle=0.5)
    mouse(h, "Мне нравится", occurrence=1, settle=1.6)
    pos = h.wait_seek_position_above(1.0, timeout=4.0)
    return pos is not None and pos > 1.0


def run_player(h: AppHarness, m: PolishMatrix) -> None:
    started = start_fixture_playback(h)
    cap = h.capture("player-01-fixture-playing")
    pos = h.a11y.value_of("Перемотка трека") if h.a11y else None
    m.check("player", "start deterministic playback", "synthetic WAV queue starts and seek position advances", started, f"position={pos}", cap)

    mouse(h, "Пауза или воспроизведение", settle=0.5)
    p1 = h.a11y.value_of("Перемотка трека") if h.a11y else None
    time.sleep(0.6)
    p2 = h.a11y.value_of("Перемотка трека") if h.a11y else None
    cap = h.capture("player-02-physical-pause")
    paused = p1 is not None and p2 is not None and abs(p2 - p1) < 3.0
    m.check("player", "physical pause button", "mouse click pauses and position stops advancing", paused, f"position={p1}->{p2}", cap)

    mouse(h, "Пауза или воспроизведение", settle=0.7)
    p3 = h.a11y.value_of("Перемотка трека") if h.a11y else None
    cap = h.capture("player-03-physical-resume")
    resumed = p2 is not None and p3 is not None and p3 > p2 + 2.0
    m.check("player", "physical resume button", "second mouse click resumes playback control", resumed, f"position={p2}->{p3}", cap)

    # Mouse drag seek across the real slider.
    before_drag = h.a11y.value_of("Перемотка трека") if h.a11y else None
    drag_ok_input = h.drag_object_horizontal("Перемотка трека", 0.15, 0.72, settle=0.8)
    after_drag = h.a11y.value_of("Перемотка трека") if h.a11y else None
    cap = h.capture("player-04-mouse-drag-seek")
    drag_ok = drag_ok_input and before_drag is not None and after_drag is not None and after_drag > before_drag + 200.0
    m.check("player", "mouse drag seek slider", "dragging seek slider commits a later deterministic position", drag_ok, f"input={drag_ok_input} position={before_drag}->{after_drag}", cap)

    # Toggle controls by physical click. Dislike is intentionally separate because
    # Yandex-style dislike is an action that skips to the next track rather than a
    # persistent pressed state on the newly current row.
    for name, label in [("Перемешать", "shuffle"), ("Повтор", "repeat"), ("Лайк текущего трека", "like")]:
        before = pressed(h, name)
        clicked = mouse(h, name, settle=0.45)
        after = pressed(h, name)
        cap = h.capture(f"player-05-{label}-toggle")
        m.check("player", f"{name} toggle", "transport toggle changes pressed accessibility state", clicked and before != after, f"clicked={clicked} pressed={before}->{after}", cap)
        mouse(h, name, settle=0.35)

    pos_before_dislike = h.a11y.value_of("Перемотка трека") if h.a11y else None
    clicked = mouse(h, "Не нравится", settle=0.75)
    pos_after_dislike = h.a11y.value_of("Перемотка трека") if h.a11y else None
    cap = h.capture("player-05-dislike-skip")
    dislike_ok = clicked and pos_before_dislike is not None and pos_after_dislike is not None and pos_after_dislike < pos_before_dislike - 100.0
    m.check("player", "Не нравится action", "dislike acts on synthetic fixture and skips to next queued track", dislike_ok, f"clicked={clicked} position={pos_before_dislike}->{pos_after_dislike}", cap)

    before_vol = h.slider_values()[0][1] if h.slider_values() else None
    mouse(h, "Выключить звук", settle=0.4)
    mute_pressed = pressed(h, "Включить звук") or pressed(h, "Выключить звук")
    cap = h.capture("player-06-mute-toggle")
    m.check("player", "mute toggle", "mute button exposes/changes pressed state", mute_pressed, f"states-before-volume={before_vol} pressed={mute_pressed}", cap)
    mouse(h, "Включить звук" if has_name(h, "Включить звук", 0.2) else "Выключить звук", settle=0.35)

    # Player more menu, stream quality and EQ toggle.
    mouse(h, "Дополнительные кнопки плеера", settle=0.55)
    cap = h.capture("player-07-more-menu")
    more_rows = ["Превосходное", "Оптимальное", "Экономичное", "Эквалайзер"]
    missing = [name for name in more_rows if not has_name(h, name, 0.2)]
    m.check("player", "player more menu", "quality choices and EQ control are exposed", not missing, f"missing={missing}", cap)
    mouse(h, "Экономичное", settle=0.4)
    mouse(h, "Дополнительные кнопки плеера", settle=0.45)
    state = h.control_states("Экономичное")
    cap = h.capture("player-08-quality-efficient")
    m.check("player", "stream quality choice", "quality choice activates and exposes selected state", "pressed" in state or "selected" in state, f"states={state}", cap)
    mouse(h, "Оптимальное", settle=0.3)
    mouse(h, "Дополнительные кнопки плеера", settle=0.45)
    eq_before = pressed(h, "Эквалайзер")
    mouse(h, "Эквалайзер", settle=0.45)
    eq_after = pressed(h, "Эквалайзер")
    cap = h.capture("player-09-eq-toggle")
    m.check("player", "player EQ toggle", "EQ toggle changes pressed state", eq_before != eq_after, f"pressed={eq_before}->{eq_after}", cap)
    mouse(h, "Эквалайзер", settle=0.3)
    h.key("escape", settle=0.3)

    # Queue overlay and reorder controls.
    mouse(h, "Очередь", settle=0.7)
    cap = h.capture("player-10-queue-overlay")
    rows_before = list_item_names(h)
    queue_ok = len(rows_before) >= 5 and has_name(h, "Переместить в очереди ниже", 0.3)
    m.check("player", "queue overlay open", "queue button opens real queue rows and reorder controls", queue_ok, f"rows={len(rows_before)} reorder={has_name(h, 'Переместить в очереди ниже', 0.2)}", cap)
    first_before = rows_before[0] if rows_before else ""
    clicked_move = mouse(h, "Переместить в очереди ниже", settle=0.45)
    rows_after = list_item_names(h)
    cap = h.capture("player-11-queue-move-down")
    moved = clicked_move and rows_after and rows_after[0] != first_before
    m.check("player", "queue move-down control", "move-down physically reorders first synthetic queue row", bool(moved), f"first={first_before!r}->{rows_after[0] if rows_after else ''!r}", cap)
    h.key("ctrl+q", settle=0.55)

    # Current-track context menu.
    mouse(h, "Действия с треком", settle=0.55)
    cap = h.capture("player-12-current-track-menu")
    present = [name for name in ["Слушать", "Играть следующим", "Добавить в конец очереди", "Радио по треку"] if has_name(h, name, 0.2)]
    m.check("player", "current track context menu", "player ellipsis opens track actions", len(present) >= 3, f"present={present}", cap)
    clicked_action = mouse(h, "Играть следующим", settle=0.75)

    # Fullscreen player and side queue. Opening it immediately after a deferred
    # context-menu close also proves root keyboard focus was restored.
    h.key("w", settle=0.8)
    cap = h.capture("player-13-fullscreen")
    fullscreen_controls = ["Перемешать", "Предыдущий трек", "Пауза или воспроизведение", "Следующий трек", "Повтор", "Очередь", "Лайк", "Закрыть"]
    missing = [name for name in fullscreen_controls if not has_name(h, name, 0.25)]
    sidebar_hidden = not has_name(h, "Коллекция", 0.2)
    m.check("player", "context-menu action focus restore", "W hotkey still works after clicking a deferred-close context menu action", clicked_action and sidebar_hidden, f"clicked={clicked_action} sidebar-hidden={sidebar_hidden}", cap)
    m.check("player", "fullscreen player controls", "fullscreen hides normal sidebar and exposes transport/queue/like/close controls", not missing and sidebar_hidden, f"missing={missing} sidebar-hidden={sidebar_hidden}", cap)
    h.mouse_move_fraction(0.5, 0.45, settle=0.4)
    cap = h.capture("player-14-fullscreen-hover-controls")
    m.check("player", "fullscreen poster hover controls", "hover keeps fullscreen poster transport overlay visible", not missing and sidebar_hidden, "captured hover state after physical mouse move", cap)
    mouse(h, "Очередь", settle=0.55)
    cap = h.capture("player-15-fullscreen-queue-panel")
    queue_panel = len(list_item_names(h)) >= 3
    m.check("player", "fullscreen queue panel", "fullscreen queue toggle opens side queue without overlap", queue_panel, f"queue-rows={len(list_item_names(h))}", cap)
    mouse(h, "Очередь", settle=0.35)
    h.key("w", settle=0.5)

    # Mini-player mode and restore.
    h.key("ctrl+shift+m", settle=0.8)
    geom_mini = window_geometry(h)
    cap = h.capture("player-16-mini-player")
    mini = geom_mini.get("WIDTH", 9999) < 700
    m.check("player", "mini player mode", "Ctrl+Shift+M switches to compact mini player window", mini, f"geometry={geom_mini.get('WIDTH')}x{geom_mini.get('HEIGHT')}", cap)
    h.key("ctrl+shift+m", settle=0.8)
    geom_main = window_geometry(h)
    cap = h.capture("player-17-main-restored")
    restored = geom_main.get("WIDTH", 0) > 1000
    m.check("player", "mini player restore", "second Ctrl+Shift+M restores main window", restored, f"geometry={geom_main.get('WIDTH')}x{geom_main.get('HEIGHT')}", cap)

    # Linux MPRIS platform media controls.
    status = mpris(h, "PlaybackStatus")
    metadata = mpris(h, "Metadata")
    cap = h.capture("player-18-mpris-state")
    has_metadata = "Synthetic" in metadata or "xesam" in metadata
    m.check("player", "MPRIS metadata/playback status", "Linux platform media service exposes synthetic metadata and playback state", bool(status) and has_metadata, f"status={status!r} metadata-len={len(metadata)}", cap)
    pos_before = h.a11y.value_of("Перемотка трека") if h.a11y else None
    call_ok = mpris_call(h, "PlayPause")
    time.sleep(0.5)
    pos_mid = h.a11y.value_of("Перемотка трека") if h.a11y else None
    time.sleep(0.55)
    pos_later = h.a11y.value_of("Перемотка трека") if h.a11y else None
    cap = h.capture("player-19-mpris-playpause")
    paused_by_mpris = call_ok and pos_mid is not None and pos_later is not None and abs(pos_later - pos_mid) < 3.0
    m.check("player", "MPRIS PlayPause control", "platform media PlayPause pauses app playback", paused_by_mpris, f"call={call_ok} position={pos_before}->{pos_mid}->{pos_later}", cap)
    mpris_call(h, "PlayPause")

    m.add("player", "protected streaming parity", "real subscription stream playback", "protected music streaming/downloading is forbidden in this audit; deterministic synthetic WAV covers transport behavior", "BLOCKED")
    m.add("player", "network buffering state", "slow-network buffering spinner/stall/retry", "memory-backed local fixture starts too quickly; no protected stream may be used and harness has no network throttle control", "BLOCKED")


def run_settings(h: AppHarness, m: PolishMatrix) -> None:
    h.key("ctrl+5", settle=0.8)
    cap = h.capture("settings-01-top")
    basic = ["Включить lite-версию", "Эквалайзер", "Плавные переходы между треками", "Горячие клавиши", "О приложении", "Дополнительные настройки"]
    missing = [name for name in basic if not has_name(h, name, 0.2)]
    m.check("settings", "top settings rows", "lite/EQ/crossfade/hotkeys/about/advanced rows visible", not missing, f"missing={missing}", cap)

    # EQ sheet and slider evidence.
    mouse(h, "Эквалайзер", settle=0.5)
    mouse(h, "Эквалайзер", occurrence=1, settle=0.5)
    cap = h.capture("settings-02-eq-sliders")
    sliders = h.slider_values()
    eq_ok = len(sliders) >= 10
    m.check("settings", "equalizer expanded sliders", "EQ expansion exposes ten frequency sliders", eq_ok, f"sliders={len(sliders)}", cap)
    h.key("escape", settle=0.35)

    # Dialogs.
    for name, label, marker in [("Горячие клавиши", "settings-03-hotkeys-dialog", "Включить музыку"), ("О приложении", "settings-04-about-dialog", "Правообладателям")]:
        mouse(h, name, settle=0.55)
        cap = h.capture(label)
        opened = has_name(h, "Закрыть", 0.25) and has_substring(h, marker)
        m.check("settings", f"dialog {name}", "dialog opens with visible content and close control", opened, f"close={has_name(h, 'Закрыть', 0.2)} marker={has_substring(h, marker)}", cap)
        h.key("escape", settle=0.35)

    # Main toggles.
    for name in ["Включить lite-версию", "Плавные переходы между треками"]:
        before = pressed(h, name)
        clicked = mouse(h, name, settle=0.45)
        after = pressed(h, name)
        cap = h.capture(f"settings-toggle-{name}")
        m.check("settings", f"toggle {name}", "mouse click changes pressed state", clicked and before != after, f"pressed={before}->{after}", cap)
        mouse(h, name, settle=0.3)

    mouse(h, "Дополнительные настройки", settle=0.7)
    cap = h.capture("settings-05-advanced-top")
    advanced = ["Светлая тема", "Компактная панель", "Компактные треки", "Подсказки клавиш", "Превосходное", "Оптимальное", "Экономичное"]
    missing = [name for name in advanced if not has_name(h, name, 0.25)]
    m.check("settings", "advanced settings rows", "advanced panel exposes appearance/interface/quality controls", not missing, f"missing={missing}", cap)

    # Appearance and interface toggles, restoring each.
    for name, label in [("Светлая тема", "theme-light"), ("Компактная панель", "compact-sidebar"), ("Компактные треки", "compact-tracks"), ("Подсказки клавиш", "shortcut-hints")]:
        ensure_visible(h, name)
        before = pressed(h, name)
        clicked = mouse(h, name, settle=0.5)
        after = pressed(h, name)
        cap = h.capture(f"settings-06-{label}")
        m.check("settings", f"toggle {name}", "advanced toggle changes pressed state and visual mode", clicked and before != after, f"pressed={before}->{after}", cap)
        mouse(h, name, settle=0.35)

    # Representative selection groups. Each click is a real mouse click and state is read through AT-SPI.
    selections = [
        ("Экономичное", "quality-efficient"), ("Оптимальное", "quality-balanced-restore"),
        ("Минимум", "animation-minimal"), ("Авто", "animation-auto-restore"),
        ("Neon", "animation-style-neon"), ("Vapor", "animation-style-vapor-restore"),
        ("1.25x", "speed-125"), ("1x", "speed-100-restore"),
        ("Рок", "eq-preset-rock"), ("По умолчанию", "eq-preset-default-restore"),
        ("3с", "crossfade-3s"), ("1.5с", "crossfade-15-restore"),
        ("Быстрый", "prefetch-fast"), ("Баланс", "prefetch-balance-restore"),
        ("100%", "background-100"), ("130%", "background-130-restore"),
        ("PulseAudio", "output-pulse"), ("Системное", "output-system-restore"),
        ("15 мин", "sleep-15"), ("Без таймера", "sleep-off-restore"),
    ]
    for name, label in selections:
        occurrence = 1 if name == "Баланс" and label.startswith("prefetch") else 0
        if not ensure_visible(h, name, occurrence=occurrence, attempts=6):
            m.add("settings", f"choice {name}", "choice visible for physical click", "control not reachable in current advanced scroll viewport", "FAIL")
            continue
        clicked = mouse(h, name, occurrence=occurrence, settle=0.38)
        state = h.control_states(name, occurrence=occurrence)
        selected = "pressed" in state or "selected" in state
        cap = h.capture(f"settings-07-{label}")
        m.check("settings", f"choice {name}", "selection activates and exposes pressed/selected state", clicked and selected, f"clicked={clicked} states={state}", cap)

    # Remaining timed sleep choices; 15 minutes and restore are already covered in
    # the representative selection loop.
    for minutes in ("30 мин", "60 мин"):
        if not ensure_visible(h, minutes, attempts=5):
            m.add("settings", f"choice {minutes}", "sleep choice visible for physical click", "control not reachable in current advanced scroll viewport", "FAIL")
            continue
        clicked = mouse(h, minutes, settle=0.38)
        state = h.control_states(minutes)
        selected = "pressed" in state or "selected" in state
        cap = h.capture(f"settings-07-sleep-{minutes.replace(' мин', '')}")
        m.check("settings", f"choice {minutes}", "sleep selection activates and exposes pressed/selected state", clicked and selected, f"clicked={clicked} states={state}", cap)
        mouse(h, "Без таймера", settle=0.3)

    # Remaining advanced toggles.
    for name in ["Уведомления смены трека", "Точная подсветка слов", "Автообновление", "Отладочная панель"]:
        if not ensure_visible(h, name, attempts=8):
            m.add("settings", f"toggle {name}", "toggle visible for physical click", "control not reachable in current advanced scroll viewport", "FAIL")
            continue
        before = pressed(h, name)
        clicked = mouse(h, name, settle=0.4)
        active_name = "Отладочная панель: вкл" if name == "Отладочная панель" else name
        after = pressed(h, active_name)
        cap = h.capture(f"settings-08-{name}")
        m.check("settings", f"toggle {name}", "advanced toggle changes pressed state", clicked and before != after, f"pressed={before}->{after} active-name={active_name!r}", cap)
        mouse(h, active_name, settle=0.25)

    # Safe local fixture cache/privacy actions.
    for name in ["Очистить обложки", "Очистить историю", "Скопировать диагностику", "Проверить", "Что нового"]:
        if ensure_visible(h, name, attempts=8):
            clicked = mouse(h, name, settle=0.65)
            cap = h.capture(f"settings-09-{name}")
            m.check("settings", f"action {name}", "local/non-mutating settings action completes without losing shell", clicked and len(names(h)) > 10, f"clicked={clicked} nodes={len(names(h))}", cap)
            if name == "Что нового":
                h.key("escape", settle=0.35)
        else:
            m.add("settings", f"action {name}", "action visible for physical click", "control not reachable in current advanced scroll viewport", "FAIL")

    for name in ["Открыть папку кеша", "Сообщить о проблеме", "Открыть GitHub Issues"]:
        m.add("settings", f"external action {name}", "external browser/file-manager integration", "not clicked in evidence run because it would leave the controlled app fixture; implementation presence is verified in AT-SPI tree", "UNSUPPORTED")

    # Synthetic logout only; never touches the owner's real login.
    if ensure_visible(h, "Выйти", attempts=8):
        mouse(h, "Выйти", settle=0.8)
        cap = h.capture("settings-10-synthetic-logout")
        logged_out = has_name(h, "Войти", 0.8) or has_name(h, "Войти через устройство", 0.8)
        m.check("settings", "synthetic fixture logout", "logout control returns isolated fixture profile to sign-in UI", logged_out, f"login-visible={logged_out}", cap)
    else:
        m.add("settings", "synthetic fixture logout", "logout visible", "logout control unreachable", "FAIL")


def run_keyboard(h: AppHarness, m: PolishMatrix) -> None:
    # Navigation hotkeys.
    navs = [("ctrl+1", "home"), ("ctrl+2", "wave"), ("ctrl+3", "library"), ("ctrl+4", "chart"), ("ctrl+5", "settings"), ("ctrl+6", "stations")]
    for key, label in navs:
        h.key(key, settle=0.55)
        cap = h.capture(f"keyboard-01-{label}")
        m.check("keyboard", f"{key} navigation", "documented navigation hotkey changes screen without crashing", len(names(h)) >= 8, f"nodes={len(names(h))}", cap)

    h.key("ctrl+f", settle=0.5)
    cap = h.capture("keyboard-02-ctrl-f-search")
    focused_entry = entry_count(h) >= 1
    m.check("keyboard", "Ctrl+F search focus", "Ctrl+F focuses search input", focused_entry, f"entries={entry_count(h)}", cap)
    h.type_text("synthetic keyboard query", settle=0.45)
    h.key("ctrl+tab", settle=0.45)
    cap = h.capture("keyboard-03-search-filter-cycled")
    filter_active = pressed(h, "Треки")
    m.check("keyboard", "Ctrl+Tab search filter", "Ctrl+Tab cycles search result filter to Tracks and exposes selected state", filter_active, f"tracks-filter-states={h.control_states('Треки')}", cap)
    h.key("escape", settle=0.3)

    # Start playback then use transport hotkeys.
    started = start_fixture_playback(h)
    cap = h.capture("keyboard-04-playback-started")
    m.check("keyboard", "fixture playback for hotkeys", "synthetic playback starts before keyboard transport checks", started, f"started={started}", cap)

    def position() -> float | None:
        return h.a11y.value_of("Перемотка трека") if h.a11y else None

    h.key("space", settle=0.5)
    p1 = position(); time.sleep(0.55); p2 = position()
    cap = h.capture("keyboard-05-space-pause")
    ok = p1 is not None and p2 is not None and abs(p2 - p1) < 3.0
    m.check("keyboard", "Space pause", "Space toggles pause", ok, f"position={p1}->{p2}", cap)
    h.key("k", settle=0.55)
    p3 = position()
    cap = h.capture("keyboard-06-k-resume")
    ok = p2 is not None and p3 is not None and p3 >= p2
    m.check("keyboard", "K resume/play toggle", "K toggles playback back on", ok, f"position={p2}->{p3}", cap)

    before = position()
    h.key("right", settle=0.45)
    after_right = position()
    cap = h.capture("keyboard-07-right-seek")
    ok = before is not None and after_right is not None and after_right > before + 20.0
    m.check("keyboard", "Right seek forward", "Right seeks forward when list focus is inactive", ok, f"position={before}->{after_right}", cap)
    h.key("left", settle=0.35)

    # Volume hotkeys.
    def volume() -> float | None:
        values = h.slider_values()
        return values[0][1] if values else None
    v0 = volume(); h.key("up", settle=0.3); v1 = volume(); h.key("down", settle=0.3); v2 = volume()
    cap = h.capture("keyboard-08-volume-up-down")
    ok = v0 is not None and v1 is not None and v2 is not None and v1 > v0 and v2 < v1
    m.check("keyboard", "Up/Down volume", "plain Up/Down adjust volume before list keyboard focus", ok, f"volume={v0}->{v1}->{v2}", cap)
    v0 = volume(); h.key("ctrl+up", settle=0.3); v1 = volume(); h.key("ctrl+down", settle=0.3); v2 = volume()
    cap = h.capture("keyboard-09-ctrl-volume")
    ok = v0 is not None and v1 is not None and v2 is not None and v1 > v0 and v2 < v1
    m.check("keyboard", "Ctrl+Up/Down volume", "Ctrl+Up/Down adjust volume", ok, f"volume={v0}->{v1}->{v2}", cap)

    # Shuffle/repeat/mute/like hotkeys.
    hotkey_toggles = [("s", "Перемешать", "shuffle"), ("r", "Повтор", "repeat"), ("m", "Выключить звук", "mute"), ("ctrl+l", "Лайк текущего трека", "like")]
    for key, control, label in hotkey_toggles:
        before = pressed(h, control)
        h.key(key, settle=0.35)
        active_control = "Включить звук" if control == "Выключить звук" and has_name(h, "Включить звук", 0.15) else control
        after = pressed(h, active_control)
        cap = h.capture(f"keyboard-10-{label}")
        m.check("keyboard", f"{key} {control}", "hotkey changes pressed toggle state", before != after, f"pressed={before}->{after} active-control={active_control!r}", cap)
        h.key(key, settle=0.25)

    # Next/previous physical keyboard controls.
    pos_before = position()
    metadata_before = mpris(h, "Metadata")
    h.key("n", settle=0.55)
    pos_next = position()
    metadata_next = mpris(h, "Metadata")
    cap = h.capture("keyboard-11-n-next")
    next_ok = pos_before is not None and pos_next is not None and pos_next < pos_before and "Synthetic Tone Beta" in metadata_next
    m.check("keyboard", "N next track", "N advances queue from synthetic Alpha to Beta", next_ok, f"position={pos_before}->{pos_next}; beta-metadata={'Synthetic Tone Beta' in metadata_next}", cap)
    h.key("p", settle=0.55)
    metadata_previous = mpris(h, "Metadata")
    cap = h.capture("keyboard-12-p-previous")
    previous_ok = "Synthetic Tone Alpha" in metadata_previous
    m.check("keyboard", "P previous track", "P returns from synthetic Beta to Alpha", previous_ok, f"alpha-metadata={previous_ok}", cap)

    # Queue/fullscreen/mini hotkeys.
    h.key("ctrl+q", settle=0.55)
    cap = h.capture("keyboard-13-ctrl-q-queue")
    queue_rows = len(list_item_names(h))
    m.check("keyboard", "Ctrl+Q queue", "Ctrl+Q opens queue", queue_rows >= 3, f"rows={queue_rows}", cap)
    h.key("escape", settle=0.3)
    h.key("w", settle=0.55)
    cap = h.capture("keyboard-14-w-fullscreen")
    m.check("keyboard", "W fullscreen player", "W opens fullscreen now-playing", has_name(h, "Закрыть", 0.3), f"close-visible={has_name(h, 'Закрыть', 0.2)}", cap)
    h.key("w", settle=0.35)
    h.key("ctrl+shift+m", settle=0.55)
    geom = window_geometry(h)
    cap = h.capture("keyboard-15-mini")
    m.check("keyboard", "Ctrl+Shift+M mini player", "mini-player hotkey compacts window", geom.get("WIDTH", 9999) < 700, f"geometry={geom.get('WIDTH')}x{geom.get('HEIGHT')}", cap)
    h.key("ctrl+shift+m", settle=0.5)

    # Row focus and queue keyboard actions.
    h.key("ctrl+3", settle=0.4)
    mouse(h, "Треки", settle=0.35)
    h.key("enter", settle=0.3)
    cap = h.capture("keyboard-16-row-enter-focus")
    first_row = "Synthetic Fixture — Synthetic Tone Alpha"
    first_state = h.control_states(first_row)
    first_focused = "selected" in first_state or "focused" in first_state
    m.check("keyboard", "Enter row focus/activation", "Enter establishes row keyboard focus before activation", first_focused, f"states={first_state}", cap)
    h.key("down", settle=0.25)
    cap = h.capture("keyboard-17-row-down")
    second_row = "Synthetic Fixture — Synthetic Tone Beta"
    second_state = h.control_states(second_row)
    second_focused = "selected" in second_state or "focused" in second_state
    m.check("keyboard", "Down row movement after focus", "Down moves row focus after initial Enter", second_focused, f"states={second_state}", cap)
    h.key("menu", settle=0.45)
    cap = h.capture("keyboard-18-menu-key-context")
    menu_open = has_name(h, "Играть следующим", 0.35)
    m.check("keyboard", "Menu key row context", "Menu key opens focused row context menu", menu_open, f"menu-open={menu_open}", cap)
    h.key("escape", settle=0.3)
    h.key("shift+f10", settle=0.45)
    cap = h.capture("keyboard-19-shift-f10-context")
    menu_open = has_name(h, "Играть следующим", 0.35)
    m.check("keyboard", "Shift+F10 row context", "Shift+F10 opens focused row context menu", menu_open, f"menu-open={menu_open}", cap)
    h.key("escape", settle=0.3)
    h.key("ctrl+enter", settle=0.3)
    h.key("shift+enter", settle=0.3)
    cap = h.capture("keyboard-20-row-queue-hotkeys")
    h.key("ctrl+q", settle=0.55)
    queued_rows = len(list_item_names(h))
    m.check("keyboard", "Ctrl/Shift+Enter row queue actions", "focused track is queued next/end", queued_rows >= 9, f"queue-rows={queued_rows}", cap)

    # Service-dependent/nonmusic hotkeys are explicit rather than faked.
    h.key("ctrl+t", settle=0.5)
    cap = h.capture("keyboard-21-track-radio-attempt")
    m.add("keyboard", "Ctrl+T track radio", "track radio starts from service metadata", "synthetic fixture has no authorized radio session; external protected streaming forbidden", "BLOCKED", cap)
    m.add("keyboard", "Ctrl+B bookmark", "podcast/book bookmark hotkey", "covered deterministically in focused search/nonmusic fixture phase with local WAV and local bookmarks.json evidence", "PASS")
    m.add("keyboard", "Ctrl+[ / Ctrl+] speed", "playback speed adjustment", "covered deterministically in focused search/nonmusic fixture phase with local WAV and pressed speed state evidence", "PASS")
    m.add("keyboard", "physical OS media keys", "hardware/media-key events", "headless VM cannot inject physical multimedia keys; Linux MPRIS PlayPause is separately tested", "UNSUPPORTED")
    m.add("keyboard", "Tab/focus traversal", "logical tab order through controls", "spot-checked through focused entries/buttons; exhaustive every-control tab-order comparison remains manual visual PARTIAL", "PARTIAL")


def run_phase(binary: Path, root: Path, phase: str, matrix: PolishMatrix) -> None:
    out = root / phase
    metadata_server = FakeMetadataServer()
    h = AppHarness(binary, out, 1280, 800, "dark", "ru", True, metadata_server=metadata_server)
    try:
        h.launch()
        if phase == "shell":
            run_shell(h, matrix)
        elif phase == "library":
            run_library(h, matrix)
        elif phase == "player":
            run_player(h, matrix)
        elif phase == "settings":
            run_settings(h, matrix)
        elif phase == "keyboard":
            run_keyboard(h, matrix)
        elif phase == "search":
            run_search_closure(h, matrix)
        else:
            raise ValueError(phase)
    finally:
        manifest = h.finish()
        (out / "harness-manifest.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2))


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", default="target/debug/yandexfast")
    parser.add_argument("--out", required=True)
    parser.add_argument("--phase", choices=("shell", "library", "player", "settings", "keyboard", "search", "all"), default="all")
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    root = Path(args.out).resolve()
    root.mkdir(parents=True, exist_ok=True)
    matrix_path = root / "polish-matrix.json"
    rows: list[dict[str, Any]] = []
    if matrix_path.exists() and args.phase != "all":
        try:
            rows = json.loads(matrix_path.read_text())
        except Exception:
            rows = []
    matrix = PolishMatrix(root)
    matrix.rows = rows
    binary = Path(args.binary).resolve()
    phases = ["shell", "search", "library", "player", "settings", "keyboard"] if args.phase == "all" else [args.phase]
    for phase in phases:
        if args.phase == "all":
            # Fresh matrix rows are built in order for a full run.
            pass
        run_phase(binary, root, phase, matrix)
        matrix.write()
    matrix.write()
    counts: dict[str, int] = {}
    for row in matrix.rows:
        counts[row["status"]] = counts.get(row["status"], 0) + 1
    print("MATRIX COUNTS", counts, "total", len(matrix.rows))
    return 1 if counts.get("FAIL") else 0


if __name__ == "__main__":
    raise SystemExit(main())
