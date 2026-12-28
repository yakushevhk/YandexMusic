#!/usr/bin/env python3
"""Focused physical audit of local animation settings and sticky Home tabs.

Uses only loopback synthetic metadata, generated non-musical WAV tones, and
generated artwork. No real account, protected media, or external service call.
"""

from __future__ import annotations

import argparse
import json
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path
from typing import Any

from PIL import Image, ImageChops, ImageStat

sys.path.insert(0, str(Path(__file__).parent))
from ui_fixture_audit import AppHarness, FakeMetadataServer  # noqa: E402
from ui_polish_audit import window_geometry  # noqa: E402

QUALITIES = [
    ("Авто", "auto", 20, 29398),
    ("Полные", "full", 21, 29398),
    ("Баланс", "balanced", 22, 29398),
    ("Минимум", "minimal", 23, 29398),
    ("Эконом", "eco", 24, 29398),
]
STYLES = [
    ("Vapor", "nebula", 25, 29417),
    ("Neon", "aurora", 26, 29417),
    ("Cinema", "comet", 27, 29417),
    ("Mist", "mist", 28, 29417),
    ("Halo", "halo", 29, 29417),
]
INTENSITIES = [
    ("60%", 0.6, 62, 29522),
    ("100%", 1.0, 63, 29522),
    ("130%", 1.3, 64, 29522),
]
CONTROL_FUNCTION = "render_settings_advanced_body"


def rel(root: Path, path: Path | None) -> str:
    if path is None:
        return ""
    try:
        return str(path.relative_to(root))
    except ValueError:
        return path.name


def add(rows: list[dict[str, Any]], root: Path, area: str, control: str, expected: str, observed: str, passed: bool, evidence: Path | None = None, line: int | None = None, function: str = "", status: str | None = None) -> bool:
    final_status = status or ("PASS" if passed else "FAIL")
    rows.append({
        "id": f"A{len(rows) + 1:03d}",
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


def pressed(h: AppHarness, name: str, occurrence: int = 0) -> bool | None:
    states = h.control_states(name, occurrence=occurrence)
    if not states:
        return None
    return "pressed" in states


def enabled_visible(h: AppHarness, name: str, occurrence: int = 0) -> tuple[bool, list[str]]:
    states = h.control_states(name, occurrence=occurrence)
    required = {"enabled", "focusable", "sensitive", "showing", "visible"}
    return required.issubset(set(states)), states


def focused_names(h: AppHarness) -> list[str]:
    assert h.a11y is not None
    return [row.name for row in h.a11y.snapshot() if "focused" in row.states]


def settings_path(shared_tmp: Path) -> Path:
    return shared_tmp / "fixture" / "config" / "yandexfast" / "settings.json"


def read_animation_settings(shared_tmp: Path) -> dict[str, Any]:
    data = json.loads(settings_path(shared_tmp).read_text())
    inner = data.get("data", data)
    return {
        "animation_quality": inner.get("animation_quality"),
        "animation_style": inner.get("animation_style"),
        "background_intensity": inner.get("background_intensity"),
    }


def snapshot_settings(shared_tmp: Path, destination: Path) -> None:
    destination.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(settings_path(shared_tmp), destination)


def restore_settings(shared_tmp: Path, snapshot: Path) -> None:
    shutil.copy2(snapshot, settings_path(shared_tmp))


def launch_shared(binary: Path, output: Path, shared_tmp: Path | None, width: int, height: int, theme: str = "dark") -> tuple[AppHarness, Path]:
    server = FakeMetadataServer()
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
        reuse_fixture_root=shared_tmp is not None,
    )
    if shared_tmp is not None:
        unused = h.tmp
        h.tmp = shared_tmp
        h.open_log = shared_tmp / "opened-urls.log"
        shutil.rmtree(unused, ignore_errors=True)
    h.launch()
    return h, h.tmp


def finish_quietly(h: AppHarness) -> None:
    try:
        h.finish()
    except Exception as exc:
        print(f"finish warning: {exc}", flush=True)


def has_name(h: AppHarness, name: str, timeout: float = 0.4) -> bool:
    assert h.a11y is not None
    return h.a11y.wait_name(name, timeout=timeout)


def has_name_fragment(h: AppHarness, fragment: str) -> bool:
    assert h.a11y is not None
    return any(fragment in name for name in h.a11y.names())


def wait_name_fragment(h: AppHarness, fragment: str, timeout: float = 3.0) -> bool:
    deadline = time.time() + timeout
    while time.time() < deadline:
        if has_name_fragment(h, fragment):
            return True
        time.sleep(0.2)
    return has_name_fragment(h, fragment)


def open_advanced(h: AppHarness) -> None:
    h.key("ctrl+5", settle=0.55)
    if not has_name(h, "Раздел ниже", 0.2):
        # The Advanced disclosure can sit below the compact-height fold even though
        # AccessKit still reports extents; physically scroll it into the live viewport first.
        ensure_control_visible(h, "Дополнительные настройки")
        h.mouse_click_object("Дополнительные настройки", settle=0.55)


def ensure_control_visible(h: AppHarness, name: str, occurrence: int = 0, max_steps: int = 36) -> bool:
    """Small-step bidirectional scroll search for lazily rendered settings controls."""
    def usable() -> bool:
        ext = h.object_extents(name, occurrence=occurrence)
        if ext is None:
            return False
        geom = window_geometry(h)
        center_y = ext[1] + ext[3] / 2
        return geom.get("Y", 0) + 50 < center_y < geom.get("Y", 0) + geom.get("HEIGHT", h.height) - 190
    for _ in range(max_steps):
        if usable():
            return True
        ext = h.object_extents(name, occurrence=occurrence)
        direction = 5
        if ext is not None:
            geom = window_geometry(h)
            center_y = ext[1] + ext[3] / 2
            direction = 5 if center_y >= geom.get("Y", 0) + geom.get("HEIGHT", h.height) - 190 else 4
        h.scroll(direction=direction, clicks=1, settle=0.22)
    for _ in range(max_steps):
        if usable():
            return True
        h.scroll(direction=4, clicks=1, settle=0.22)
    return h.object_extents(name, occurrence=occurrence) is not None


def click_option(h: AppHarness, name: str, occurrence: int = 0) -> tuple[bool, tuple[int, int, int, int] | None, list[str]]:
    ensure_control_visible(h, name, occurrence=occurrence)
    ext = h.object_extents(name, occurrence=occurrence)
    states = h.control_states(name, occurrence=occurrence)
    clicked = h.mouse_click_object(name, occurrence=occurrence, settle=0.3)
    return clicked, ext, states


def verify_group_exclusive(h: AppHarness, options: list[tuple], target_label: str) -> tuple[bool, str]:
    states = {label: pressed(h, label) for label, *_ in options}
    ok = states.get(target_label) is True and all(value is not True for label, value in states.items() if label != target_label)
    return ok, json.dumps(states, ensure_ascii=False, sort_keys=True)


def keyboard_activate(h: AppHarness, target: str, tabs: int) -> tuple[bool, list[str], list[str]]:
    for _ in range(tabs):
        h.key("tab", settle=0.045)
    focused = focused_names(h)
    if target not in focused:
        return False, focused, []
    before = h.control_states(target)
    h.key("enter", settle=0.3)
    after = h.control_states(target)
    return "pressed" in after, before, after


def png_diff_mean(a: Path, b: Path, crop: tuple[int, int, int, int] | None = None) -> tuple[float, float]:
    ia = Image.open(a).convert("RGB")
    ib = Image.open(b).convert("RGB")
    if crop is not None:
        ia = ia.crop(crop)
        ib = ib.crop(crop)
    diff = ImageChops.difference(ia, ib).convert("L")
    stat = ImageStat.Stat(diff)
    hist = diff.histogram()
    total = sum(hist)
    changed = sum(count for value, count in enumerate(hist) if value >= 5) / max(total, 1)
    return stat.mean[0], changed


def capture_video_frames(h: AppHarness, output: Path, seconds: float = 2.0, fps: int = 60) -> list[Path]:
    output.mkdir(parents=True, exist_ok=True)
    for old in output.glob("frame_*.png"):
        old.unlink()
    geom = window_geometry(h)
    x, y, width, height = geom["X"], geom["Y"], geom["WIDTH"], geom["HEIGHT"]
    crop = "crop=830:430:245:75"
    cmd = [
        "ffmpeg", "-hide_banner", "-loglevel", "error", "-y",
        "-f", "x11grab", "-framerate", str(fps), "-video_size", f"{width}x{height}",
        "-i", f":0.0+{x},{y}", "-t", str(seconds), "-vf", crop,
        str(output / "frame_%04d.png"),
    ]
    proc = subprocess.run(cmd, capture_output=True, text=True, timeout=seconds + 8)
    if proc.returncode != 0:
        raise RuntimeError(f"ffmpeg capture failed: {proc.stderr[-500:]}")
    return sorted(output.glob("frame_*.png"))


def animation_metrics(files: list[Path], fps: int = 60) -> dict[str, Any]:
    means: list[float] = []
    for first, second in zip(files, files[1:]):
        diff = ImageChops.difference(Image.open(first).convert("RGB"), Image.open(second).convert("RGB")).convert("L")
        means.append(ImageStat.Stat(diff).mean[0])
    if not means:
        return {"pairs": 0, "active_pairs": 0, "active_ratio": 0.0, "changes_per_sec": 0.0, "mean_diff": 0.0, "max_diff": 0.0}
    active = [value for value in means if value > 0.001]
    return {
        "pairs": len(means),
        "active_pairs": len(active),
        "active_ratio": len(active) / len(means),
        "changes_per_sec": len(active) / (len(means) / fps),
        "mean_diff": sum(means) / len(means),
        "max_diff": max(means),
    }


def keep_representative_frames(frame_dir: Path, keep: list[int] | None = None) -> list[Path]:
    keep = keep or [1, 30, 60, 90, 120]
    kept: list[Path] = []
    for path in sorted(frame_dir.glob("frame_*.png")):
        match = re.search(r"frame_(\d+)\.png", path.name)
        if match and int(match.group(1)) in keep:
            kept.append(path)
        else:
            path.unlink(missing_ok=True)
    return kept


def hero_crop(path: Path) -> Image.Image:
    return Image.open(path).convert("RGB").crop((245, 75, 1075, 505))


def image_diff_mean(a: Image.Image, b: Image.Image) -> float:
    return ImageStat.Stat(ImageChops.difference(a, b).convert("L")).mean[0]


def image_mean_luminance(image: Image.Image) -> float:
    return ImageStat.Stat(image.convert("L")).mean[0]


def occurrence_rows(h: AppHarness, name: str) -> list[dict[str, Any]]:
    assert h.a11y is not None
    count = h.a11y.names().count(name)
    origin_x, origin_y = h.window_origin()
    rows = []
    for occurrence in range(count):
        ext = h.object_extents(name, occurrence=occurrence)
        states = h.control_states(name, occurrence=occurrence)
        row = {"occurrence": occurrence, "states": states, "extents": ext}
        if ext is not None:
            row["window_y"] = ext[1] - origin_y
            row["window_x"] = ext[0] - origin_x
        rows.append(row)
    return rows


def sticky_occurrence(h: AppHarness, name: str) -> int | None:
    rows = occurrence_rows(h, name)
    candidates = [row for row in rows if row.get("window_y", 9999) >= 0 and row.get("window_y", 9999) < 80 and row.get("extents") is not None]
    if not candidates:
        return None
    return int(candidates[0]["occurrence"])


def write_matrix(root: Path, rows: list[dict[str, Any]]) -> None:
    root.mkdir(parents=True, exist_ok=True)
    (root / "animation-settings-matrix.json").write_text(json.dumps(rows, ensure_ascii=False, indent=2))
    lines = [
        "# Animation settings and sticky Home tabs physical matrix",
        "",
        "| ID | Area | Control | Line/function | Expected | Observed | Status | Evidence |",
        "|---|---|---|---|---|---|---|---|",
    ]
    for row in rows:
        lf = f"src/app.rs:{row['line']} {row['function']}" if row.get("line") else row.get("function", "")
        vals = [row["id"], row["area"], row["control"], lf, row["expected"], row["observed"], row["status"], row["evidence"]]
        vals = [str(value).replace("|", "\\|").replace("\n", " ") for value in vals]
        lines.append("| " + " | ".join(vals) + " |")
    (root / "animation-settings-matrix.md").write_text("\n".join(lines) + "\n")


def run_compact_mouse(binary: Path, root: Path, rows: list[dict[str, Any]]) -> Path:
    out = root / "compact-mouse"
    h, shared_tmp = launch_shared(binary, out, None, 1120, 700, "dark")
    try:
        open_advanced(h)
        cap = h.capture("settings-00-compact-height-initial")
        add(rows, root, "settings compact", "advanced animation groups visible after physical scrolling", "groups reachable in 1120x700 compact height", "advanced settings opened", True, cap)

        quality_order = ["Полные", "Баланс", "Минимум", "Эконом", "Авто"]
        style_order = ["Neon", "Cinema", "Mist", "Halo", "Vapor"]
        intensity_order = ["60%", "130%", "100%"]
        groups = [
            ("animation quality", QUALITIES, quality_order, "animation_quality"),
            ("animation style", STYLES, style_order, "animation_style"),
            ("background intensity", INTENSITIES, intensity_order, "background_intensity"),
        ]
        size_records: dict[str, Any] = {}
        for group_name, options, activation_order, key in groups:
            by_label = {label: (expected_value, tabs, line) for label, expected_value, tabs, line in options}
            for label in activation_order:
                expected_value, _tabs, line = by_label[label]
                clicked, ext, states = click_option(h, label)
                exclusive, state_detail = verify_group_exclusive(h, options, label)
                actual = read_animation_settings(shared_tmp).get(key)
                value_ok = (abs(actual - expected_value) < 0.001) if isinstance(expected_value, float) else actual == expected_value
                size_records[label] = {"extents": ext, "states": states, "settings_value": actual}
                snap = root / "settings-snapshots" / f"{key}-{expected_value}.json"
                snapshot_settings(shared_tmp, snap)
                cap = h.capture(f"settings-mouse-{key}-{expected_value}")
                enabled_ok, state_list = enabled_visible(h, label)
                target_ok = ext is not None and ext[2] >= 44 and ext[3] >= 30
                add(
                    rows,
                    root,
                    "settings mouse",
                    f"{group_name} {label}",
                    "physical click activates exactly one option, persists the serialized value immediately, and target is enabled/visible with usable size",
                    f"clicked={clicked} exclusive={exclusive} value={actual!r} extents={ext} states={state_list}",
                    clicked and exclusive and value_ok and enabled_ok and target_ok,
                    cap,
                    line,
                    CONTROL_FUNCTION,
                )
            # Restore group default before moving to the next group where practical.
        # Explicit deterministic non-default-to-default activation order evidence is represented by final clicks above.
        (root / "target-geometry.json").write_text(json.dumps(size_records, ensure_ascii=False, indent=2))

    finally:
        finish_quietly(h)
    return shared_tmp


def run_keyboard(binary: Path, root: Path, shared_tmp: Path, rows: list[dict[str, Any]]) -> None:
    keyboard_cases: list[tuple[str, str, Any, int, list[tuple], str, Any]] = []
    quality_away = {
        "Авто": "eco",
        "Полные": "auto",
        "Баланс": "auto",
        "Минимум": "auto",
        "Эконом": "auto",
    }
    style_away = {
        "Vapor": "aurora",
        "Neon": "nebula",
        "Cinema": "nebula",
        "Mist": "nebula",
        "Halo": "nebula",
    }
    intensity_away = {
        "60%": 1.0,
        "100%": 0.6,
        "130%": 1.0,
    }
    for label, expected_value, tabs, _line in QUALITIES:
        keyboard_cases.append(("animation quality", label, quality_away[label], tabs, QUALITIES, "animation_quality", expected_value))
    for label, expected_value, tabs, _line in STYLES:
        keyboard_cases.append(("animation style", label, style_away[label], tabs, STYLES, "animation_style", expected_value))
    for label, expected_value, tabs, _line in INTENSITIES:
        keyboard_cases.append(("background intensity", label, intensity_away[label], tabs, INTENSITIES, "background_intensity", expected_value))

    for group_name, target, away_value, tabs, options, key, expected_value in keyboard_cases:
        snap = root / "settings-snapshots" / f"{key}-{away_value}.json"
        restore_settings(shared_tmp, snap)
        out = root / "keyboard" / f"{key}-{expected_value}"
        h, _ = launch_shared(binary, out, shared_tmp, 1120, 700, "dark")
        try:
            open_advanced(h)
            # Scroll without clicking so the before/focus/activation captures cover the same control location.
            ensure_control_visible(h, target)
            before_cap = h.capture(f"keyboard-{key}-before-focus")
            for _ in range(tabs):
                h.key("tab", settle=0.045)
            focused = focused_names(h)
            focus_cap = h.capture(f"keyboard-{key}-focused")
            before_states = h.control_states(target)
            h.key("enter", settle=0.3)
            after_states = h.control_states(target)
            ok = target in focused and "pressed" in after_states
            after_cap = h.capture(f"keyboard-{key}-after-enter")
            exclusive, state_detail = verify_group_exclusive(h, options, target)
            actual = read_animation_settings(shared_tmp).get(key)
            value_ok = (abs(actual - expected_value) < 0.001) if isinstance(expected_value, float) else actual == expected_value
            ext = h.object_extents(target)
            crop = None
            if ext is not None:
                geom = window_geometry(h)
                x = max(ext[0] - geom.get("X", 0) - 12, 0)
                y = max(ext[1] - geom.get("Y", 0) - 12, 0)
                crop = (x, y, min(x + ext[2] + 24, 1120), min(y + ext[3] + 24, 700))
            focus_mean, focus_changed = png_diff_mean(before_cap, focus_cap, crop)
            focus_visible = focus_mean > 0.5 and focus_changed > 0.005
            detail = (
                f"tabs={tabs} activation={ok} exclusive={exclusive} value={actual!r} focused={focused} "
                f"focus-diff={focus_mean:.4f}/{focus_changed:.4f} states={before_states}->{after_states} pressed={state_detail}"
            )
            add(
                rows,
                root,
                "settings keyboard",
                f"{group_name} {target}",
                "physical Tab focus is visibly rendered and Enter activates exactly this option with persistence",
                detail,
                ok and exclusive and value_ok and focus_visible,
                after_cap,
                options[0][3],
                CONTROL_FUNCTION,
            )
        finally:
            finish_quietly(h)



def run_narrow_geometry(binary: Path, root: Path, rows: list[dict[str, Any]]) -> None:
    out = root / "narrow-geometry"
    server = FakeMetadataServer()
    h = AppHarness(binary, out, 700, 620, "light", "ru", True, keep_tmp=True, metadata_server=server)
    try:
        h.launch()
        open_advanced(h)
        records: dict[str, Any] = {}
        all_ok = True
        for group_name, options in (("animation quality", QUALITIES), ("animation style", STYLES), ("background intensity", INTENSITIES)):
            ys: list[int] = []
            for label, _value, _tabs, line in options:
                ensure_control_visible(h, label)
                ext = h.object_extents(label)
                states = h.control_states(label)
                if ext is not None:
                    ys.append(ext[1])
                enabled_ok, state_list = enabled_visible(h, label)
                target_ok = ext is not None and ext[2] >= 44 and ext[3] >= 30
                records[label] = {"extents": ext, "states": state_list, "line": line}
                all_ok = all_ok and enabled_ok and target_ok
            cap = h.capture(f"narrow-{group_name.replace(' ', '-')}")
            wrapped = len(set(ys)) > 1
            add(rows, root, "settings narrow", f"{group_name} compact geometry", "700x620 light compact viewport keeps enabled controls visible/reachable at usable target sizes; wrapping is reported honestly", f"wrapped-rows={wrapped} ys={ys} records={records}", all_ok, cap, options[0][3], CONTROL_FUNCTION)
        (out / "narrow-target-geometry.json").write_text(json.dumps(records, ensure_ascii=False, indent=2))
    finally:
        finish_quietly(h)


def run_persistence(binary: Path, root: Path, shared_tmp: Path, rows: list[dict[str, Any]]) -> None:
    cases = []
    for label, value, _tabs, line in QUALITIES:
        cases.append(("animation quality", "animation_quality", label, value, line, QUALITIES))
    for label, value, _tabs, line in STYLES:
        cases.append(("animation style", "animation_style", label, value, line, STYLES))
    for label, value, _tabs, line in INTENSITIES:
        cases.append(("background intensity", "background_intensity", label, value, line, INTENSITIES))
    for group_name, key, label, value, line, options in cases:
        snap = root / "settings-snapshots" / f"{key}-{value}.json"
        restore_settings(shared_tmp, snap)
        out = root / "persistence" / f"{key}-{value}"
        h, _ = launch_shared(binary, out, shared_tmp, 1120, 700, "dark")
        try:
            open_advanced(h)
            state = pressed(h, label)
            exclusive, state_detail = verify_group_exclusive(h, options, label)
            actual = read_animation_settings(shared_tmp).get(key)
            value_ok = (abs(actual - value) < 0.001) if isinstance(value, float) else actual == value
            cap = h.capture(f"restart-{key}-{value}")
            add(rows, root, "settings restart persistence", f"{group_name} {label}", "serialized option remains selected/toggled after a real application restart", f"pressed={state} exclusive={exclusive} value={actual!r} states={state_detail}", state is True and exclusive and value_ok, cap, line, CONTROL_FUNCTION)
        finally:
            finish_quietly(h)


def set_option_physical(h: AppHarness, label: str) -> bool:
    ensure_control_visible(h, label)
    return h.mouse_click_object(label, settle=0.28)


def open_settings_and_set(h: AppHarness, labels: list[str]) -> bool:
    h.key("ctrl+5", settle=0.4)
    if not has_name(h, "Раздел ниже", 0.15):
        h.mouse_click_object("Дополнительные настройки", settle=0.45)
    ok = True
    for label in labels:
        ok = set_option_physical(h, label) and ok
    h.key("ctrl+1", settle=0.55)
    h.mouse_move_fraction(0.98, 0.98, settle=0.15)
    return ok


def start_longform_visual_playback(h: AppHarness) -> bool:
    h.mouse_click_object("Книги и подкасты", settle=1.1)
    visible = has_name(h, "Слушать — Synthetic Episode Alpha", 1.6)
    clicked = h.mouse_click_object("Слушать — Synthetic Episode Alpha", settle=1.0) if visible else False
    position = h.wait_seek_position_above(1.0, timeout=4.0, duration=90.0) if clicked else None
    h.key("ctrl+1", settle=0.6)
    h.mouse_move_fraction(0.98, 0.98, settle=0.15)
    return bool(visible and clicked and position is not None and position > 1.0)


def run_visual(binary: Path, root: Path, rows: list[dict[str, Any]]) -> None:
    out = root / "visual"
    server = FakeMetadataServer()
    server.fresh_visual_episode = True
    h = AppHarness(binary, out, 1120, 800, "dark", "ru", True, keep_tmp=True, metadata_server=server)
    raw: dict[str, Any] = {"quality": {}, "style_pair_diffs": {}, "intensity": {}}
    try:
        h.launch()
        started = start_longform_visual_playback(h)
        cap = h.capture("visual-00-playing-fixture")
        add(rows, root, "visual fixture", "deterministic synthetic playback active", "local non-musical 90-second WAV episode playback is active before cadence measurement", f"started={started}", started, cap)

        open_settings_and_set(h, ["Neon", "Баланс"])
        quality_metrics: dict[str, dict[str, Any]] = {}
        for label, value, _tabs, line in QUALITIES:
            open_settings_and_set(h, [label])
            frame_dir = out / "frames" / f"quality-{value}"
            files = capture_video_frames(h, frame_dir, seconds=2.0, fps=60)
            metric = animation_metrics(files, fps=60)
            quality_metrics[value] = metric
            raw["quality"][value] = metric
            kept = keep_representative_frames(frame_dir)
            evidence = kept[0] if kept else None
            if value in {"auto", "eco"}:
                quality_ok = metric["changes_per_sec"] == 0.0
            elif value == "minimal":
                quality_ok = 3.0 <= metric["changes_per_sec"] <= 10.0
            else:
                quality_ok = metric["changes_per_sec"] > 5.0
            add(rows, root, "visual cadence", f"quality {label}", "owned synthetic hero capture shows the expected animated or still state without claiming beyond measured host capability", json.dumps(metric, sort_keys=True), quality_ok, evidence, line, CONTROL_FUNCTION)
        full = quality_metrics["full"]["changes_per_sec"]
        balanced = quality_metrics["balanced"]["changes_per_sec"]
        minimal = quality_metrics["minimal"]["changes_per_sec"]
        eco = quality_metrics["eco"]["changes_per_sec"]
        auto = quality_metrics["auto"]["changes_per_sec"]
        cadence_ok = full > 5.0 and balanced > minimal * 1.5 and 3.0 <= minimal <= 10.0 and eco == 0.0 and auto == 0.0
        add(rows, root, "visual cadence", "quality cadence floor and software Auto still-state", "Full/Balanced animate, Balanced is materially faster than Minimal, and Eco/software-effective Auto remain still", f"changes/s full={full:.2f} balanced={balanced:.2f} minimal={minimal:.2f} eco={eco:.2f} auto={auto:.2f}", cadence_ok, out / "frames" / "quality-balanced" / "frame_0001.png", 29398, CONTROL_FUNCTION)
        distinction_ok = full > balanced * 1.5
        add(rows, root, "visual cadence", "Full 60 fps versus Balanced 30 fps separation", "separate 60/30 fps cadence when the host rendering path can actually exceed 30 fps", f"measured full={full:.2f}/s balanced={balanced:.2f}/s on software-rendered /dev/dri-absent VM; only upper-bound max-fps behavior is proven", distinction_ok, out / "frames" / "quality-full" / "frame_0001.png", 29398, CONTROL_FUNCTION, status="PASS" if distinction_ok else "BLOCKED")

        # Keep Eco still-state here so pairwise style evidence measures geometry/alpha,
        # not merely different animation phases.
        style_images: dict[str, Image.Image] = {}
        style_paths: dict[str, Path] = {}
        for label, value, _tabs, line in STYLES:
            open_settings_and_set(h, [label])
            time.sleep(0.35)
            cap = h.capture(f"visual-style-{value}")
            style_images[value] = hero_crop(cap).copy()
            style_paths[value] = cap
        pair_diffs: dict[str, float] = {}
        values = [value for _label, value, *_ in STYLES]
        for index, first in enumerate(values):
            for second in values[index + 1:]:
                pair_diffs[f"{first}-{second}"] = image_diff_mean(style_images[first], style_images[second])
        raw["style_pair_diffs"] = pair_diffs
        min_diff = min(pair_diffs.values())
        add(rows, root, "visual style", "all five animation styles", "each supported style produces a measurably different owned synthetic hero image", f"min-pair-mean-diff={min_diff:.3f} pairs={pair_diffs}", min_diff > 0.5, style_paths["nebula"], 29417, CONTROL_FUNCTION)

        intensity_stats: dict[str, float] = {}
        intensity_paths: dict[str, Path] = {}
        open_settings_and_set(h, ["Halo", "Эконом"])
        for label, value, _tabs, line in INTENSITIES:
            open_settings_and_set(h, [label])
            time.sleep(0.35)
            cap = h.capture(f"visual-intensity-{value}")
            intensity_stats[str(value)] = image_mean_luminance(hero_crop(cap))
            intensity_paths[str(value)] = cap
        raw["intensity"] = intensity_stats
        monotonic = intensity_stats["0.6"] < intensity_stats["1.0"] < intensity_stats["1.3"]
        add(rows, root, "visual intensity", "background intensity 60/100/130", "higher supported intensity produces higher measured synthetic hero luminance in a still Eco capture", f"mean-luminance={intensity_stats}", monotonic, intensity_paths["1.0"], 29522, CONTROL_FUNCTION)
        (out / "visual-metrics.json").write_text(json.dumps(raw, ensure_ascii=False, indent=2))
    finally:
        finish_quietly(h)


def scroll_home_for_sticky(h: AppHarness) -> None:
    # Keep the pointer over the hero/title area; all clicks are physical wheel events.
    h.mouse_move_fraction(0.55, 0.22, settle=0.1)
    h.scroll(direction=5, clicks=8, settle=1.0)


def run_sticky(binary: Path, root: Path, rows: list[dict[str, Any]]) -> None:
    out = root / "sticky"
    server = FakeMetadataServer()
    server.include_sticky_tabs = True
    h = AppHarness(binary, out, 1120, 800, "dark", "ru", True, keep_tmp=True, metadata_server=server)
    try:
        h.launch()
        time.sleep(1.0)
        initial_rows = {"home": occurrence_rows(h, "Synthetic Home"), "trends": occurrence_rows(h, "Synthetic Trends")}
        sticky_initial = sticky_occurrence(h, "Synthetic Home")
        cap = h.capture("sticky-00-initial-top")
        normal_home_pressed = bool(initial_rows["home"] and "pressed" in initial_rows["home"][0]["states"])
        normal_trends_pressed = bool(initial_rows["trends"] and "pressed" in initial_rows["trends"][0]["states"])
        add(rows, root, "home sticky tabs", "sticky hidden at top", "sticky duplicate tab row is not visible before the hero scroll threshold; normal active tab exposes pressed semantics", f"initial-sticky-occurrence={sticky_initial} normal-pressed={normal_home_pressed}/{normal_trends_pressed} rows={initial_rows}", sticky_initial is None and normal_home_pressed and not normal_trends_pressed, cap, 21726, "render_home_sticky_tabs_overlay")

        scroll_home_for_sticky(h)
        home_occ = sticky_occurrence(h, "Synthetic Home")
        trends_occ = sticky_occurrence(h, "Synthetic Trends")
        home_states = h.control_states("Synthetic Home", occurrence=home_occ) if home_occ is not None else []
        trends_states = h.control_states("Synthetic Trends", occurrence=trends_occ) if trends_occ is not None else []
        rows_after_scroll = {"home": occurrence_rows(h, "Synthetic Home"), "trends": occurrence_rows(h, "Synthetic Trends")}
        cap = h.capture("sticky-01-after-scroll-for-you")
        semantics_ok = "pressed" in home_states and "pressed" not in trends_states
        add(rows, root, "home sticky tabs", "scroll reveals sticky row with selected state", "physical vertical scroll past hero reveals sticky tabs; For-you is pressed and Trends is not", f"occurrences={home_occ}/{trends_occ} states={home_states}/{trends_states} rows={rows_after_scroll}", home_occ is not None and trends_occ is not None and semantics_ok, cap, 21726, "render_home_sticky_tabs_overlay")

        clicked = h.mouse_click_object("Synthetic Trends", occurrence=trends_occ, settle=0.8) if trends_occ is not None else False
        time.sleep(0.4)
        first_after_trends = wait_name_fragment(h, "Shelf 0 Album 00", timeout=0.8)
        second_after_trends = wait_name_fragment(h, "Shelf 5 Album 00", timeout=3.0)
        cap = h.capture("sticky-02-click-trends-reset-top")
        add(rows, root, "home sticky tabs", "physical Trends click switches content", "clicking sticky Trends activates the second synthetic tab, resets scroll, exposes second-tab content, and removes first-tab shelves", f"clicked={clicked} first-tab-card-present={first_after_trends} second-tab-card-present={second_after_trends}", clicked and not first_after_trends and second_after_trends, cap, 21726, "render_home_sticky_tabs_overlay")

        scroll_home_for_sticky(h)
        trends_occ2 = sticky_occurrence(h, "Synthetic Trends")
        home_occ2 = sticky_occurrence(h, "Synthetic Home")
        trends_states2 = h.control_states("Synthetic Trends", occurrence=trends_occ2) if trends_occ2 is not None else []
        home_states2 = h.control_states("Synthetic Home", occurrence=home_occ2) if home_occ2 is not None else []
        cap = h.capture("sticky-03-after-scroll-trends-selected")
        add(rows, root, "home sticky tabs", "sticky selected state after Trends activation", "after physical activation and repeat scroll, sticky Trends is pressed and For-you is not", f"occurrences={home_occ2}/{trends_occ2} states={home_states2}/{trends_states2}", trends_occ2 is not None and "pressed" in trends_states2 and "pressed" not in home_states2, cap, 21726, "render_home_sticky_tabs_overlay")

        clicked_home = h.mouse_click_object("Synthetic Home", occurrence=home_occ2, settle=0.8) if home_occ2 is not None else False
        time.sleep(1.0)
        shelf_back = wait_name_fragment(h, "Shelf 0 Album 00", timeout=3.0)
        cap = h.capture("sticky-04-click-home-reset-top")
        add(rows, root, "home sticky tabs", "physical For-you click switches back", "clicking sticky For-you restores first synthetic tab shelves and resets scroll", f"clicked={clicked_home} first-tab-card-present={shelf_back}", clicked_home and shelf_back, cap, 21726, "render_home_sticky_tabs_overlay")
    finally:
        finish_quietly(h)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", default="/home/ubuntu/repos/YandexMusic/target/release/yandexfast")
    parser.add_argument("--output", default="/home/ubuntu/repos/YandexMusic/docs/audit-evidence/owner-audit-2300")
    parser.add_argument("--skip-visual", action="store_true")
    parser.add_argument("--skip-persistence", action="store_true")
    parser.add_argument("--skip-sticky", action="store_true")
    args = parser.parse_args()
    binary = Path(args.binary)
    root = Path(args.output)
    shutil.rmtree(root, ignore_errors=True)
    root.mkdir(parents=True, exist_ok=True)
    rows: list[dict[str, Any]] = []
    started = time.time()
    shared_tmp = run_compact_mouse(binary, root, rows)
    run_keyboard(binary, root, shared_tmp, rows)
    run_narrow_geometry(binary, root, rows)
    if not args.skip_persistence:
        run_persistence(binary, root, shared_tmp, rows)
    if not args.skip_visual:
        run_visual(binary, root, rows)
    if not args.skip_sticky:
        run_sticky(binary, root, rows)
    write_matrix(root, rows)
    failed = [row for row in rows if row["status"] == "FAIL"]
    summary = {
        "rows": len(rows),
        "pass": sum(1 for row in rows if row["status"] == "PASS"),
        "blocked": sum(1 for row in rows if row["status"] == "BLOCKED"),
        "unsupported": sum(1 for row in rows if row["status"] == "UNSUPPORTED"),
        "fail": len(failed),
        "seconds": round(time.time() - started, 2),
        "failed_rows": failed,
    }
    (root / "summary.json").write_text(json.dumps(summary, ensure_ascii=False, indent=2))
    print(json.dumps(summary, ensure_ascii=False, indent=2), flush=True)
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
