#!/usr/bin/env python3
"""Read-only real-account navigation probe for YandexFast.

This probe never prints account identifiers, catalog titles, tokens, cookies or
cover URLs. It only clicks navigation/read-only detail UI and records aggregate
counts. It must not be used for playback or mutation testing.
"""

from __future__ import annotations

import argparse
import json
import os
import signal
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ui_fixture_audit as harnesslib  # noqa: E402
import pyatspi  # noqa: E402

SAFE_CONTROLS_RU = {
    "search": "Поиск",
    "wave": "Моя волна",
    "home": "Для вас и Тренды",
    "nonmusic": "Книги и подкасты",
    "library": "Коллекция",
    "tracks": "Треки",
    "playlists": "Плейлисты",
    "albums": "Альбомы",
    "artists": "Артисты",
    "history": "История",
    "podcasts": "Подкасты",
    "stats": "Статистика",
    "settings": "Настройки",
}


def kill_process_group(proc: subprocess.Popen[str]) -> tuple[str, str]:
    if proc.poll() is None:
        try:
            os.killpg(os.getpgid(proc.pid), signal.SIGTERM)
        except ProcessLookupError:
            pass
    try:
        return proc.communicate(timeout=4)
    except subprocess.TimeoutExpired:
        try:
            os.killpg(os.getpgid(proc.pid), signal.SIGKILL)
        except ProcessLookupError:
            pass
        return proc.communicate(timeout=2)


def role_counts(driver: harnesslib.A11yDriver) -> dict[str, int]:
    rows = driver.snapshot()
    counts: dict[str, int] = {}
    clickable = 0
    for row in rows:
        counts[row.role] = counts.get(row.role, 0) + 1
        if "click" in row.actions:
            clickable += 1
    counts["clickable"] = clickable
    counts["total"] = len(rows)
    return counts


def accessible_objects(driver: harnesslib.A11yDriver):
    def visit(obj):
        yield obj
        try:
            count = obj.childCount
        except Exception:
            count = 0
        for index in range(count):
            try:
                yield from visit(obj.getChildAtIndex(index))
            except Exception:
                continue

    root = driver.root()
    for index in range(root.childCount):
        try:
            yield from visit(root.getChildAtIndex(index))
        except Exception:
            continue


def click_first_large_card(driver: harnesslib.A11yDriver) -> bool:
    deadline = time.time() + 4
    while time.time() < deadline:
        for obj in accessible_objects(driver):
            try:
                if obj.getRoleName() != "push button":
                    continue
                component = obj.queryComponent()
                x, y, width, height = component.getExtents(pyatspi.XY_SCREEN) if hasattr(component, "getExtents") else (0, 0, 0, 0)
                if width < 110 or height < 110:
                    continue
                action = obj.queryAction()
                if action.nActions:
                    action.doAction(0)
                    return True
            except Exception:
                continue
        time.sleep(0.15)
    return False


def click_first_list_item(driver: harnesslib.A11yDriver) -> bool:
    deadline = time.time() + 4
    while time.time() < deadline:
        for obj in accessible_objects(driver):  # no accessible names are logged
            try:
                if obj.getRoleName() != "list item":
                    continue
                action = obj.queryAction()
                if any(action.getName(i) == "click" for i in range(action.nActions)):
                    action.doAction(next(i for i in range(action.nActions) if action.getName(i) == "click"))
                    return True
            except Exception:
                continue
        time.sleep(0.15)
    return False


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", default="target/debug/yandexfast")
    parser.add_argument("--out", required=True)
    args = parser.parse_args()
    if os.environ.get("YANDEXFAST_ALLOW_REAL_READONLY_PROBE") != "1":
        raise SystemExit("set YANDEXFAST_ALLOW_REAL_READONLY_PROBE=1 for this explicit read-only probe")
    binary = Path(args.binary).resolve()
    out = Path(args.out).resolve()
    out.mkdir(parents=True, exist_ok=True)

    session_bus = harnesslib.session_bus_address()
    os.environ["DBUS_SESSION_BUS_ADDRESS"] = session_bus
    atspi_bus = harnesslib.ensure_atspi(session_bus)
    initial = harnesslib.a11y_enabled(session_bus)
    env = os.environ.copy()
    env.update(
        {
            "DISPLAY": os.environ.get("DISPLAY", ":0"),
            "DBUS_SESSION_BUS_ADDRESS": session_bus,
            "AT_SPI_BUS_ADDRESS": atspi_bus,
            "YANDEXFAST_ENABLE_UPDATER": "0",
        }
    )
    pulse = harnesslib.pulse_server_address()
    if pulse:
        env["PULSE_SERVER"] = pulse
    harnesslib.set_a11y_enabled(session_bus, False)
    proc = subprocess.Popen(
        [str(binary)],
        cwd=str(binary.parent.parent.parent),
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        preexec_fn=os.setsid,
    )
    events: list[dict[str, object]] = []

    def event(name: str, **fields: object) -> None:
        row: dict[str, object] = {"name": name, **fields}
        events.append(row)
        print(json.dumps(row, ensure_ascii=False), flush=True)

    try:
        time.sleep(1.2)
        harnesslib.set_a11y_enabled(session_bus, True)
        driver = harnesslib.A11yDriver(atspi_bus)
        driver.wait_application(timeout=12)
        deadline = time.time() + 10
        wid = None
        while time.time() < deadline and wid is None:
            found = harnesslib.xdotool(["search", "--onlyvisible", "--pid", str(proc.pid)], timeout=2).stdout.splitlines()
            if found:
                wid = int(found[0])
            time.sleep(0.2)
        if wid is None:
            raise RuntimeError("real app window did not map")
        harnesslib.xdotool(["windowactivate", str(wid)], timeout=2)
        for label in ("Понятно, начать", "Понятно", "Got it"):
            if driver.click(label, timeout=0.4):
                time.sleep(0.4)
        event("launch", window=True)

        def key(key_name: str, settle: float = 0.7) -> None:
            harnesslib.xdotool(["windowactivate", str(wid)], timeout=2)
            harnesslib.xdotool(["key", harnesslib.xdotool_key_name(key_name)], timeout=2)
            time.sleep(settle)

        def click(label: str, settle: float = 0.8) -> bool:
            ok = driver.click(label, timeout=3)
            time.sleep(settle)
            return ok

        # Home/catalog shell.
        key("ctrl+1", 4.0)
        counts = role_counts(driver)
        event("home-navigation", clickable=counts["clickable"], total=counts["total"])

        # Search submission is read-only metadata. Use a generic non-personal query.
        key("ctrl+f", 0.7)
        if not driver.set_first_entry_text("test"):
            harnesslib.xdotool(["type", "--delay", "10", "test"], timeout=4)
        key("enter", 4.0)
        counts = role_counts(driver)
        event("search-submit", list_items=counts.get("list item", 0), clickable=counts["clickable"], total=counts["total"])
        key("ctrl+tab", 1.5)
        filter_counts = role_counts(driver)
        event("search-filter-cycle", list_items=filter_counts.get("list item", 0), clickable=filter_counts["clickable"], total=filter_counts["total"])
        for _ in range(4):
            key("ctrl+tab", 0.35)
        opened = click_first_list_item(driver) if counts.get("list item", 0) else False
        time.sleep(0.8)
        if opened:
            key("escape", 0.4)
        event("search-first-row-single-click", opened=opened)

        # Library tabs and chart rows are read-only metadata. Single-clicking a row
        # opens details only; it does not start playback or mutate the account.
        key("ctrl+3", 1.0)
        for key_name, control in (("tracks", "tracks"), ("playlists", "playlists"), ("albums", "albums"), ("artists", "artists"), ("podcasts", "podcasts"), ("history", "history"), ("stats", "stats")):
            if click(SAFE_CONTROLS_RU[control], 2.2):
                counts = role_counts(driver)
                event(f"library-{key_name}", list_items=counts.get("list item", 0), clickable=counts["clickable"], total=counts["total"])
        for key_name, control in (("playlists", "playlists"), ("albums", "albums"), ("artists", "artists")):
            key("ctrl+3", 0.8)
            if not click(SAFE_CONTROLS_RU[control], 2.0):
                continue
            before_counts = role_counts(driver)
            opened_detail = click_first_large_card(driver)
            time.sleep(2.0)
            detail_counts = role_counts(driver)
            event(
                f"library-{key_name}-large-card-detail",
                opened=opened_detail,
                before_total=before_counts["total"],
                detail_total=detail_counts["total"],
                detail_list_items=detail_counts.get("list item", 0),
            )
            key("escape", 0.7)
            click(SAFE_CONTROLS_RU["library"], 0.7)
        key("ctrl+4", 4.0)
        counts = role_counts(driver)
        event("chart", list_items=counts.get("list item", 0), clickable=counts["clickable"], total=counts["total"])
        opened = click_first_list_item(driver) if counts.get("list item", 0) else False
        time.sleep(0.8)
        if opened:
            key("escape", 0.4)
        event("chart-first-row-single-click", opened=opened)

        key("ctrl+6", 3.0)
        counts = role_counts(driver)
        event("stations", clickable=counts["clickable"], total=counts["total"], list_items=counts.get("list item", 0))

        for page_key, control in (("wave", "wave"), ("nonmusic", "nonmusic"), ("home", "home")):
            if click(SAFE_CONTROLS_RU[control], 2.5):
                counts = role_counts(driver)
                event(f"page-{page_key}", clickable=counts["clickable"], total=counts["total"])

        key("ctrl+5", 1.0)
        counts = role_counts(driver)
        event("settings", clickable=counts["clickable"], total=counts["total"])
        event("completed", status="PASS")
        result = 0
    except Exception as exc:
        event("failed", error=type(exc).__name__)
        result = 1
    finally:
        stdout, stderr = kill_process_group(proc)
        harnesslib.set_a11y_enabled(session_bus, initial)
        manifest = {
            "events": events,
            "exit_code": proc.returncode,
            "stdout_bytes": len(stdout.encode()),
            "stderr_bytes": len(stderr.encode()),
            "stderr_tail": stderr[-1000:],
            "privacy": "aggregate counts only; no account identifiers, catalog titles, tokens, cookies or artwork URLs recorded",
        }
        (out / "real-readonly-probe.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2))
    return result


if __name__ == "__main__":
    raise SystemExit(main())
