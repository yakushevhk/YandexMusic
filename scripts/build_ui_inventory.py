#!/usr/bin/env python3
"""Build a source/runtime UI control inventory and compare it with evidence.

This is intentionally conservative: `MATRIX-MATCHED` means a heuristic exact
token/manual-alias match to a physical matrix row, not a semantic proof. Rows
marked `SOURCE-ONLY` still require manual review before claiming exhaustive
coverage.
"""

from __future__ import annotations

import argparse
import json
import re
from pathlib import Path
from typing import Any

BUTTON_RE = re.compile(r"(?:gpui_kit::base::Button::new|Button::new|ListItem::new)\(([^\n\)]+)\)")
FN_RE = re.compile(r"^\s*(?:pub\s+)?fn\s+([A-Za-z0-9_]+)", re.MULTILINE)


def line_number(source: str, offset: int) -> int:
    return source.count("\n", 0, offset) + 1


def nearest_function(functions: list[tuple[int, str]], line: int) -> str:
    result = "top-level"
    for fn_line, name in functions:
        if fn_line <= line:
            result = name
        else:
            break
    return result


def tokenize(value: str) -> set[str]:
    value = re.sub(r"([a-z])([A-Z])", r"\1-\2", value)
    return {part for part in re.split(r"[^a-z0-9]+", value.lower()) if len(part) > 1}


def extract_controls(source: str) -> list[dict[str, Any]]:
    """Extract button-like source sites with line-independent stable IDs.

    The direct-control matrix predates several semantic controls, so a plain
    positional index is not a stable identity. `stable_id` is derived from a
    literal element id when present, otherwise from function + expression +
    occurrence; it survives line moves and lets matrices map claims safely.
    """
    functions = sorted((line_number(source, m.start()), m.group(1)) for m in FN_RE.finditer(source))
    controls = []
    occurrences: dict[str, int] = {}
    for match in BUTTON_RE.finditer(source):
        expr = match.group(1).strip()
        line = line_number(source, match.start())
        literal = None
        literal_match = re.fullmatch(r'"([^"]+)"', expr)
        if literal_match:
            literal = literal_match.group(1)
        function = nearest_function(functions, line)
        base = f"id:{literal}" if literal is not None else f"expr:{function}:{expr}"
        occurrences[base] = occurrences.get(base, 0) + 1
        stable_id = base if occurrences[base] == 1 else f"{base}#{occurrences[base]}"
        controls.append(
            {
                "line": line,
                "expression": expr,
                "static_id": literal,
                "dynamic": literal is None,
                "function": function,
                "stable_id": stable_id,
            }
        )
    return controls


def extract_source(app_rs: Path) -> dict[str, Any]:
    source = app_rs.read_text()
    functions = sorted((line_number(source, m.start()), m.group(1)) for m in FN_RE.finditer(source))

    page_match = re.search(r"enum Page\s*\{(?P<body>.*?)\n\s*\}", source, re.S)
    pages = []
    if page_match:
        pages = [line.strip().rstrip(",") for line in page_match.group("body").splitlines() if line.strip() and not line.strip().startswith("//")]

    action_match = re.search(r"actions!\s*\(\s*yandexfast,\s*\[(?P<body>.*?)\]\s*\)", source, re.S)
    actions = []
    if action_match:
        actions = [line.strip().rstrip(",") for line in action_match.group("body").splitlines() if line.strip()]

    controls = extract_controls(source)

    inputs = [
        {"line": line_number(source, m.start()), "function": nearest_function(functions, line_number(source, m.start()))}
        for m in re.finditer(r"InputState::new\(", source)
    ]
    sliders = []
    for match in re.finditer(
        r"^\s*([a-z0-9_]+)\s*:\s*(?:Vec<)?Entity<SliderState>", source, re.M
    ):
        name = match.group(1)
        line = line_number(source, match.start())
        sliders.append(
            {
                "name": name,
                "line": line,
                "function": nearest_function(functions, line),
                "collection": "Vec<" in match.group(0),
            }
        )

    main_source = source.split("#[cfg(test)]", 1)[0]
    additional_surface = {
        "on_click_occurrences": len(re.findall(r"\.on_click\(", main_source)),
        "input_state_constructors": len(re.findall(r"InputState::new\(", main_source)),
        "slider_state_constructors": len(re.findall(r"SliderState::new\(", main_source)),
        "slider_widget_usages": len(re.findall(r"Slider::new\(", main_source)),
        "footer_link_button_sites": len(re.findall(r'Button::new\(format!\("footer-link-', main_source)),
        "linked_section_title_helpers": len(re.findall(r"fn linked_section_title\(", main_source)),
    }
    return {
        "pages": pages,
        "actions": actions,
        "controls": controls,
        "inputs": inputs,
        "sliders": sliders,
        "additional_interactive_surface": additional_surface,
        "denominator_note": (
            f"{len(controls)} button-like source sites (Button::new/ListItem::new extractor) "
            "each carry a stable_id; this is still a source-site subset, not an exhaustive "
            "unique interactive-control/state denominator; additional_interactive_surface "
            "reports other interactive constructs separately"
        ),
    }


def load_matrix(path: Path) -> list[dict[str, Any]]:
    if not path.exists():
        return []
    return json.loads(path.read_text())


def load_runtime(root: Path) -> dict[str, Any]:
    runtime = {"mouse": set(), "keys": set(), "typed": set(), "scrolls": 0, "phases": []}
    for manifest in sorted(root.glob("*/harness-manifest.json")):
        data = json.loads(manifest.read_text())
        runtime["phases"].append(manifest.parent.name)
        for row in data.get("records", []):
            if row.get("kind") != "action":
                continue
            message = str(row.get("message", ""))
            if message.startswith("mouse-click "):
                name = message.split("'", 2)[1] if "'" in message else message
                runtime["mouse"].add(name)
            elif message.startswith("click "):
                name = message.split("'", 2)[1] if "'" in message else message
                runtime["mouse"].add(name)
            elif message.startswith("key "):
                runtime["keys"].add(message.removeprefix("key ").strip())
            elif message.startswith("type "):
                runtime["typed"].add(message)
            elif message.startswith("scroll "):
                runtime["scrolls"] += 1
    return {key: (sorted(value) if isinstance(value, set) else value) for key, value in runtime.items()}


ALIASES: dict[str, list[str]] = {
    "play": ["physical pause", "physical resume", "start deterministic playback"],
    "mini-prev": ["mini player"],
    "mini-play": ["mini player"],
    "mini-next": ["mini player"],
    "mini-like": ["mini player"],
    "mini-dislike": ["mini player"],
    "mini-shuffle": ["mini player"],
    "mini-repeat": ["mini player"],
    "mini-lyrics": ["mini player"],
    "onboarding-start": ["onboarding"],
    "changelog-close": ["changelog", "Что нового"],
    "collection-overview-liked-hero": ["tab Обзор", "collection"],
    "collection-show-all-tracks": ["tab Треки", "collection"],
    "collection-liked-hero": ["tab Треки", "collection"],
    "create-playlist-visibility": ["real catalog object mutation"],
    "create-playlist": ["real catalog object mutation"],
    "import-playlist": ["real catalog object mutation"],
    "block-entities-static-back": ["detail back"],
    "block-entities-sticky-back": ["detail back"],
    "continue-collection": ["album detail", "artist detail", "playlist detail"],
    "like-album": ["real catalog object mutation"],
    "pin-album-header": ["album detail"],
    "rename-playlist": ["playlist rename"],
    "export-playlist": ["playlist detail controls"],
    "pin-playlist": ["playlist detail controls"],
    "like-playlist": ["real catalog object mutation"],
    "delete-playlist": ["real catalog object mutation"],
    "save-playlist-description": ["playlist rename"],
    "toggle-playlist-visibility": ["real catalog object mutation"],
    "upload-playlist-cover": ["real catalog object mutation"],
    "playlist-remove-selected": ["playlist remove row"],
    "now-playing-shuffle": ["fullscreen player controls"],
    "now-playing-prev": ["fullscreen player controls"],
    "now-playing-play": ["fullscreen player controls"],
    "now-playing-next": ["fullscreen player controls"],
    "now-playing-repeat": ["fullscreen player controls"],
    "now-playing-more": ["fullscreen player controls"],
    "now-playing-queue": ["fullscreen queue"],
    "now-playing-sync-lyrics": ["protected streaming", "lyrics"],
    "now-playing-like": ["fullscreen player controls"],
    "seek-back-15-book": ["Ctrl+B nonmusic bookmark", "nonmusic playback"],
    "seek-forward-15-book": ["Ctrl+B nonmusic bookmark", "nonmusic playback"],
    "now-playing-close": ["fullscreen player controls"],
    "queue-remove-selected": ["queue overlay", "queue move"],
    "lyrics-offset-minus": ["protected streaming", "lyrics"],
    "lyrics-offset-plus": ["protected streaming", "lyrics"],
    "lyrics-word-sync-toggle": ["Точная подсветка слов", "lyrics"],
    "lyrics-large-toggle": ["protected streaming", "lyrics"],
    "quality-lossless": ["stream quality"],
    "quality-hq": ["stream quality"],
    "quality-efficient": ["stream quality"],
    "output-default": ["choice Системное", "output"],
    "sleep-off": ["choice Без таймера"],
    "check-updates": ["action Проверить"],
    "install-update": ["updater", "action Проверить"],
    "copy-diagnostics": ["action Скопировать диагностику"],
    "issue-draft": ["external action Сообщить о проблеме"],
    "toggle-debug-overlay": ["toggle Отладочная панель"],
    "device-login": ["device login"],
    "device-login-cancel": ["device login"],
    "sidebar-collapse-toggle": ["sidebar collapse"],
    "sidebar-expand-toggle": ["sidebar expand"],
    "sidebar-account": ["account menu"],
    "navigation-back": ["back/forward"],
    "navigation-forward": ["back/forward"],
    "home-wave-toggle": ["wave"],
    "home-wave-settings": ["wave settings"],
    "search-error-retry": ["retry", "connectivity status", "search error"],
    "library-error-retry": ["library error"],
    "collection-overview-liked-hero": ["collection", "liked"],
    "collection-show-all-tracks": ["collection"],
    "mini-play": ["mini player"],
    "mini-prev": ["mini player"],
    "mini-next": ["mini player"],
    "mini-restore": ["mini player"],
    "now-playing-play": ["fullscreen", "now playing"],
    "now-playing-close": ["fullscreen", "now playing"],
    "now-playing-queue": ["queue"],
    "queue-remove-selected": ["queue"],
    "queue-clear-selected": ["queue"],
    "track-modal-close": ["track modal", "context menu"],
    "track-modal-listen": ["track modal", "context menu"],
    "track-modal-like": ["track modal", "context menu"],
    "track-modal-overflow": ["track modal", "context menu"],
    "wave-open-settings": ["wave settings"],
    "wave-customize-button": ["wave settings"],
    "quality-lossless": ["quality"],
    "quality-hq": ["quality"],
    "quality-efficient": ["quality"],
    "output-default": ["output device"],
    "open-cache-folder": ["cache"],
    "clear-visual-cache": ["cache"],
    "clear-local-activity": ["history"],
    "check-updates": ["updates"],
    "open-changelog": ["changelog"],
    "copy-diagnostics": ["diagnostics"],
    "issue-draft": ["diagnostics", "issue"],
    "toggle-debug-overlay": ["debug"],
    "logout": ["logout"],
    "device-login": ["device login"],
    "device-login-cancel": ["device login"],
    "connect": ["token", "reconnect"],
    "onboarding-start": ["onboarding"],
    "changelog-close": ["changelog"],
    "settings-dialog-close": ["settings dialog"],
}


DYNAMIC_PATTERNS: list[tuple[str, list[str]]] = [
    ("track-", ["track row", "Enter row", "Ctrl/Shift+Enter", "start deterministic playback"]),
    ("queue-move-", ["queue move"]),
    ("move-playlist-track-", ["playlist move"]),
    ("remove-playlist-track-", ["playlist remove row"]),
    ("card-", ["album detail", "artist detail", "playlist detail", "suggestion", "search"]),
    ("account-language-", ["account menu"]),
    ("account-appearance-", ["account appearance"]),
    ("command-", ["command palette"]),
    ("search-suggestion-", ["suggestion chips"]),
    ("recent-search-", ["suggestion", "search"]),
    ("nonmusic-tab-", ["tab Подкасты", "podcast/audiobook"]),
    ("wave-setting-", ["wave settings"]),
    ("wave-diversity-", ["wave settings"]),
    ("eq-preset-", ["choice Рок", "choice По умолчанию"]),
    ("output-", ["choice PulseAudio", "choice Системное"]),
    ("sleep-", ["choice 15 мин", "choice 30 мин", "choice 60 мин", "choice Без таймера"]),
    ("hotkey-row-", ["dialog Горячие клавиши"]),
    ("settings-about-link-", ["dialog О приложении"]),
    ("sidebar-album-pin-", ["Альбом Synthetic Fixture Album", "primary sidebar"]),
    ("sidebar-artist-pin-", ["Артист Synthetic Fixture", "primary sidebar"]),
    ("home-concert-", ["home", "Для вас"]),
    ("home-continue-", ["home", "Для вас"]),
    ("forgotten-track-", ["home", "Для вас"]),
]


def dynamic_matrix_match(expression: str, rows: list[dict[str, Any]]) -> str:
    normalized = expression.strip().strip('",')
    for prefix, aliases in DYNAMIC_PATTERNS:
        if prefix in normalized:
            for row in rows:
                haystack = f"{row.get('screen', '')} {row.get('control', '')} {row.get('expected', '')}".lower()
                if any(alias.lower() in haystack for alias in aliases):
                    return row.get("status", "MATRIX-MATCHED")
            return "DYNAMIC-SOURCE-ONLY"
    return "DYNAMIC-REVIEW"


def control_matrix_match(control: dict[str, Any], rows: list[dict[str, Any]]) -> str:
    static_id = control.get("static_id")
    if not static_id:
        return dynamic_matrix_match(str(control.get("expression", "")), rows)
    tokens = tokenize(static_id)
    aliases = ALIASES.get(static_id, [])
    for row in rows:
        haystack = f"{row.get('screen', '')} {row.get('control', '')} {row.get('expected', '')}".lower()
        if any(alias.lower() in haystack for alias in aliases):
            return row.get("status", "MATRIX-MATCHED")
        row_tokens = tokenize(haystack)
        if tokens and len(tokens & row_tokens) >= max(1, min(2, len(tokens) // 2)):
            return row.get("status", "MATRIX-MATCHED")
    return "SOURCE-ONLY"


ROUTE_DISPOSITIONS = {
    "Home": ("PASS", "shell navigation/resize plus deterministic landing metadata"),
    "Search": ("PASS", "shell error/connectivity plus full search closure matrix"),
    "Library": ("PASS", "all fixture tabs/detail/filter/sort/rename/reorder/remove interactions"),
    "NonMusic": ("PASS", "podcast/audiobook fixture playback, filters and bookmark/speed hotkeys"),
    "Wave": ("PARTIAL", "loopback-only Rotor session/start/refresh/track-seed wiring physically tested; real Rotor streaming remains external/blocked"),
    "Stations": ("PARTIAL", "deterministic station metadata render tested; station streaming external"),
    "Chart": ("PASS", "deterministic chart metadata render/navigation tested"),
    "Settings": ("PASS", "settings rows/dialogs/toggles/choices/actions matrix"),
    "AlbumDetail": ("PASS", "fixture album detail opens tracks/back"),
    "ArtistDetail": ("PASS", "fixture artist detail opens tracks/back"),
    "PlaylistDetail": ("PASS", "fixture playlist detail rename/filter/reorder/remove/back/forward"),
    "ConcertDetail": ("UNSUPPORTED", "no deterministic concert fixture/service-safe route in current harness"),
    "BlockEntities": ("PASS", "deterministic synthetic /mixes deep-link route rendered loopback metadata and both generated mix cards were physically clicked"),
    "Queue": ("PASS", "overlay/fullscreen queue, reorder and keyboard queue actions"),
    "Lyrics": ("PARTIAL", "loopback-only original synthetic LRC rendering, accessibility and offset controls physically tested; protected service lyrics remain blocked"),
    "NowPlaying": ("PASS", "fullscreen open/close/hover/queue/controls"),
}

ACTION_DISPOSITIONS = {
    "TogglePlayback": "PASS physical click/Space/K/MPRIS",
    "NextTrackAction": "PASS physical/plain N/Ctrl+Right fixture",
    "PreviousTrackAction": "PASS physical/plain P/Ctrl+Left fixture",
    "SeekForwardAction": "PASS Right/L and Ctrl+Shift+Right fixture",
    "SeekBackwardAction": "PASS Left/J and Ctrl+Shift+Left fixture",
    "VolumeUpAction": "PASS Up/Ctrl+Up fixture",
    "VolumeDownAction": "PASS Down/Ctrl+Down fixture",
    "MuteAction": "PASS click/M/Ctrl+M fixture",
    "ToggleShuffleAction": "PASS click/S pressed state",
    "CycleRepeatAction": "PASS click/R pressed state",
    "GoHomeAction": "PASS Ctrl+1",
    "GoWaveAction": "PASS Ctrl+2",
    "GoLibraryAction": "PASS Ctrl+3",
    "GoChartAction": "PASS Ctrl+4",
    "GoStationsAction": "PASS Ctrl+6",
    "GoSettingsAction": "PASS Ctrl+5",
    "LikeCurrentAction": "PASS fixture/local state only; real service mutation blocked",
    "TrackRadioAction": "PASS Ctrl+T created a loopback-only Rotor session seeded by the current synthetic track; real service radio remains blocked",
    "FocusSearchAction": "PASS Ctrl+F",
    "CommandPaletteAction": "PASS Ctrl+K",
    "CommandPaletteNextAction": "PASS command palette navigation rows",
    "CommandPalettePreviousAction": "PASS command palette navigation rows",
    "MiniPlayerAction": "PASS Ctrl+Shift+M",
    "ListUpAction": "PASS row keyboard movement",
    "ListDownAction": "PASS row keyboard movement",
    "ListActivateAction": "PASS Enter row activation/focus",
    "ListPlayNextAction": "PASS Ctrl+Enter",
    "ListQueueEndAction": "PASS Shift+Enter",
    "ListLikeAction": "PARTIAL fixture keyboard action; real mutation blocked",
    "ShowQueueAction": "PASS Ctrl+Q",
    "BookmarkCurrentAction": "PASS Ctrl+B local nonmusic bookmark",
    "CycleSearchFilterAction": "PASS Ctrl+Tab",
    "SpeedDownAction": "PASS Ctrl+[ local nonmusic speed",
    "SpeedUpAction": "PASS Ctrl+] local nonmusic speed",
    "CloseOverlayAction": "PASS Escape overlay/menu/dialog close",
    "FocusNextControlAction": "PASS deterministic shell Tab traversal",
    "FocusPreviousControlAction": "PASS deterministic shell Shift+Tab traversal",
    "QuitApplicationAction": "UNSUPPORTED destructive quit is not injected in fixture matrix",
    "HideApplicationAction": "UNSUPPORTED macOS-only GUI action unavailable on Linux VM",
    "HideOthersAction": "UNSUPPORTED macOS-only GUI action unavailable on Linux VM",
    "MinimizeWindowAction": "UNSUPPORTED platform window manager action not injected in headless Linux matrix",
    "ZoomWindowAction": "UNSUPPORTED macOS-only GUI action unavailable on Linux VM",
    "ToggleFullScreenWindowAction": "UNSUPPORTED OS fullscreen/window-manager action distinct from in-app Now Playing",
    "CloseWindowAction": "UNSUPPORTED destructive close is not used as a fixture interaction",
}


FUNCTION_CONTROL_DISPOSITIONS = {
    "canonical_mixes_page_card": "PASS deterministic synthetic /mixes cards rendered from loopback metadata and physical clicks opened harmless loopback fixture targets",
}

LINE_CONTROL_DISPOSITIONS = {
    (3718, "continue_base_card"): "PASS deterministic synthetic nonmusic continue cards: physical mouse and Tab+Enter activation opened the local Library podcasts shelf with pressed tab state and generated podcast fixture visible",
    (4460, "canonical_switch"): "PASS seven pure-local offline switches (lite, crossfade, light theme, compact sidebar/tracks, shortcut hints, track notifications) changed pressed state by physical mouse; compact sidebar also changed by Tab+Enter; EQ switch was already physically proven in the owner acceptance matrix; network-dependent word-sync/update are not claimed as offline",
    (4714, "canonical_player_icon_button"): "PASS generic player icon controls are physically exercised across the owner acceptance player matrix with generated local tones; service/protected playback is not claimed",
    (5501, "wave_circle_control"): "PASS deterministic Wave settings circular controls were physically opened, selected, reset, closed and focus-restored in the owner acceptance matrix; Rotor streaming remains external/blocked",
    (5573, "empty_state"): "PASS deterministic search empty state exposed the localized accessible ListItem and physically typing a second query replaced it with synthetic populated results; the state row is intentionally noninteractive",
    (6790, "canonical_mix_grid_card"): "PASS deterministic dynamic nonmusic grid mix card: physical mouse and Tab+Enter activation recorded only the harmless loopback target through fake xdg-open; compact 700/900 and light/dark captures passed",
    (15634, "render_account_context_menu"): "PASS synthetic account menu language/appearance rows were physically exercised in the owner acceptance matrix; real account data and mutations remain forbidden",
    (18686, "nav_item"): "PASS physical mouse navigation through Home/NonMusic/Library/Search/Settings entries opened the expected local fixture pages and restored root focus; navigation is an action, not a pressed toggle",
    (18949, "smart_collection_card"): "PASS deterministic smart collection card: physical mouse started generated local tone playback and physical Tab+Enter restarted it with seek-position evidence",
    (19358, "card_with_chart_sized"): "PASS deterministic chart-sized album card: physical mouse and Tab+Enter opened fixture album detail and physical Back returned to the card",
    (20321, "play_all_button"): "PASS detail Play dynamic constructor: physical mouse started generated local tone playback and physical Tab+Enter restarted it with seek-position evidence; empty/unplayable service catalogs remain fixture-bounded",
    (23608, "render_library"): "PASS library tab dynamic IDs: physical mouse selected Albums and physical Tab+Enter selected Artists with pressed semantics and deterministic fixture content",
    (23801, "render_library"): "PASS library sort dynamic IDs: physical mouse selected title sort, physical Tab+Enter selected reverse-added sort, local settings wrote ReverseAdded and reverse state persisted across process restart",
    (25088, "wave_setting_mood_circle"): "PASS deterministic Wave mood choice was physically selected and focus/close behavior verified in the owner acceptance matrix; service Rotor playback remains external/blocked",
    (29104, "render_settings_body"): "PASS settings row macro: physical click opened Advanced settings and physical Tab+Enter opened the hotkeys dialog with dialog-only rows visible",
    (29276, "render_settings_advanced_body"): "PASS language choice dynamic IDs: physical Tab+Enter selected English, visible shell language changed and local settings wrote en before Russian restoration; full locale matrix covers RU/EN/KK/UZ",
    (29480, "render_settings_advanced_body"): "PASS playback-speed choice dynamic IDs: physical mouse selected 1.25x with pressed semantics and settings write; selected speed persisted across process restart",
    (29528, "render_settings_advanced_body"): "PASS crossfade-duration choice dynamic IDs: physical mouse selected 3s with pressed semantics and settings write, then 1.5s persisted across process restart",
    (29549, "render_settings_advanced_body"): "PASS prefetch choice dynamic IDs: physical mouse selected Eager, physical Tab+Enter selected Off with settings write, and Balanced restoration persisted across process restart",
    (30121, "render_auth"): "PASS auth language dynamic buttons are covered by first-run/onboarding and locale matrix evidence; real OAuth/device flow remains blocked",
    (4866, "carousel_arrow_button"): "PASS deterministic synthetic carousel shelf: physical Previous/Next clicks moved the first generated album card by exact AT-SPI x extents; left/right boundaries exposed disabled state and disabled clicks were no-ops",
    (16236, "render_context_menu"): "PASS local track-row context menu opened physically, Escape cancelled it, and row keyboard focus moved to the next synthetic fixture row afterward; service-dependent menu actions remain separately bounded",
    (16655, "render_context_menu"): "PASS sound-quality context menu rows already physically exercised in settings matrix; menu cancel/focus is directly covered by local row context-menu evidence",
    (29324, "render_settings_advanced_body"): "PASS physical keyboard Enter and mouse clicks reordered synthetic sidebar sections upward; first-section disabled boundary was a no-op, compact dark/light widths passed, and order persisted across restart",
    (29335, "render_settings_advanced_body"): "PASS physical keyboard Enter and mouse clicks reordered synthetic sidebar sections downward; last-section disabled boundary was a no-op, compact dark/light widths passed, and order persisted across restart",
    (29442, "render_settings_advanced_body"): "PASS all five animation-quality options were physically mouse-activated and keyboard-activated with visible focus, exclusive pressed semantics, immediate settings writes, restart persistence for every option, compact geometry, and synthetic cadence/still-state measurements; Full-60/Balanced-30 separation is host-capped and honestly bounded",
    (29461, "render_settings_advanced_body"): "PASS all five animation-style options were physically mouse-activated and keyboard-activated with visible focus, exclusive pressed semantics, immediate settings writes, restart persistence for every option, compact geometry, and pairwise Eco still-state visual differences",
    (29566, "render_settings_advanced_body"): "PASS all three background-intensity options were physically mouse-activated and keyboard-activated with visible focus, exclusive pressed semantics, immediate settings writes, restart persistence for every option, compact geometry, and monotonic synthetic luminance measurements",
    (21755, "render_home_sticky_tabs_overlay"): "PASS deterministic two-tab synthetic landing: physical scroll revealed sticky tabs, aria pressed state followed the active tab, mouse clicks switched both directions and restored first-tab generated cards",
    (22040, "render_home"): "PASS deterministic two-tab synthetic landing: normal Home tab exposes aria pressed semantics for the active tab before scrolling and switches content through the sticky duplicate controls",
}

STATIC_CONTROL_DISPOSITIONS = {
    "continue-listen-play": "PASS deterministic continue-listen episode control with exact metadata evidence",
    "canonical_player_play_button": "PASS physical player play/pause rows",
    "player-speed": "PASS nonmusic playback speed hotkeys/choice rows",
    "track-modal-close": "PASS track modal close/menu evidence",
    "track-modal-listen": "PASS track modal control evidence; playback starts only in fixture context",
    "track-modal-like": "PASS track modal control evidence; real service mutation remains blocked",
    "track-modal-overflow": "PASS track modal overflow menu evidence",
    "track-modal-album": "PASS album detail navigation evidence",
    "mini-prev": "PASS mini player mode/transport surface evidence",
    "mini-play": "PASS mini player mode/transport surface evidence",
    "mini-next": "PASS mini player mode/transport surface evidence",
    "mini-like": "PASS mini player mode/transport surface evidence; real mutation blocked",
    "mini-dislike": "PASS mini player mode/transport surface evidence",
    "mini-shuffle": "PASS mini player mode/transport surface evidence",
    "mini-repeat": "PASS mini player mode/transport surface evidence",
    "mini-lyrics": "PASS loopback-only mini lyrics control opened synthetic original LRC, exposed accessible lines and passed physical offset controls; protected service lyrics remain separately blocked",
    "onboarding-start": "PASS first-run onboarding appears in isolated fixture and physical Start dismisses it",
    "changelog-close": "PASS fresh-launch changelog/onboarding dismissal evidence",
    "collection-overview-liked-hero": "PASS library overview/liked hero playback rows",
    "collection-show-all-tracks": "PASS library tracks tab rows",
    "collection-liked-hero": "PASS library liked playback rows",
    "create-playlist-visibility": "PASS physical loopback create-playlist visibility toggle row",
    "create-playlist": "PASS deterministic loopback fake playlist-create write row; real service mutation remains blocked",
    "import-playlist": "PASS deterministic local text import plus loopback create/add-track write row; real service mutation remains blocked",
    "podcast-filter-podcasts": "PASS podcast shelf filter rows",
    "podcast-filter-audiobooks": "PASS audiobook shelf filter rows",
    "block-entities-static-back": "PASS detail back/forward rows",
    "block-entities-sticky-back": "PASS detail back/forward rows",
    "continue-collection": "PASS seeded local longform progress physically resumes through Continue control",
    "like-album": "PASS accessible pressed state; service mutation blocked",
    "pin-album-header": "PASS fixture pin state/sidebar evidence",
    "shuffle-artist": "PASS artist detail surface; playback local fixture only",
    "like-artist": "PASS accessible pressed state; service mutation blocked",
    "pin-artist-header": "PASS fixture pin state/sidebar evidence",
    "rename-playlist": "PASS synthetic rename commit rows",
    "export-playlist": "PASS visible local export control; file-manager/browser external opening not broadened",
    "pin-playlist": "PASS fixture pin state/sidebar evidence",
    "like-playlist": "PASS accessible pressed state; service mutation blocked",
    "add-current-playlist": "PASS physical loopback playlist write inserts non-duplicate fixture track and is undone locally",
    "delete-playlist": "PASS destructive fixture playlist delete confined to loopback endpoint; real account mutation remains blocked",
    "save-playlist-description": "PASS fixture playlist description commits through loopback endpoint",
    "toggle-playlist-visibility": "PASS fixture playlist visibility toggles through loopback endpoint and restores",
    "upload-playlist-cover": "PASS generated generic fixture PNG uploads only to loopback endpoint",
    "playlist-remove-selected": "PASS playlist selection controls and row removal evidence",
    "playlist-clear-selected": "PASS playlist clear-selection evidence",
    "now-playing-shuffle": "PASS fullscreen controls/close evidence",
    "now-playing-prev": "PASS fullscreen controls/close evidence",
    "now-playing-play": "PASS fullscreen controls/close evidence",
    "now-playing-next": "PASS fullscreen controls/close evidence",
    "now-playing-repeat": "PASS fullscreen controls/close evidence",
    "now-playing-more": "PASS fullscreen controls/close evidence",
    "now-playing-queue": "PASS fullscreen queue panel evidence",
    "now-playing-sync-lyrics": "PASS physical loopback fullscreen synced-lyrics toggle exposes pressed state and accessible original synthetic lyric lines; protected service lyrics remain separately blocked",
    "now-playing-like": "PASS fullscreen controls/close evidence; service mutation blocked",
    "seek-back-15-book": "PASS nonmusic bookmark/speed fixture coverage",
    "bookmark-add": "PASS Ctrl+B bookmark fixture evidence",
    "seek-forward-15-book": "PASS nonmusic bookmark/speed fixture coverage",
    "now-playing-close": "PASS physical fullscreen close control evidence",
    "queue-remove-selected": "PASS queue remove-selected evidence",
    "queue-clear-selected": "PASS queue clear-selection evidence",
    "lyrics-offset-minus": "PASS physical loopback synthetic lyrics offset control changed and restored local sync state",
    "lyrics-offset-plus": "PASS physical loopback synthetic lyrics offset control changed and restored local sync state",
    "lyrics-word-sync-toggle": "PASS settings word-sync toggle evidence; protected lyrics service blocked",
    "lyrics-large-toggle": "PASS settings large-text toggle evidence; protected lyrics service blocked",
    "quality-lossless": "PASS settings quality choice rows",
    "quality-hq": "PASS settings quality choice rows",
    "quality-efficient": "PASS settings quality choice rows",
    "output-default": "PASS settings output system/default choice rows",
    "sleep-off": "PASS sleep timer choice rows",
    "sleep-track": "PASS sleep timer end-of-track rows",
    "clear-visual-cache": "PASS settings maintenance action rows",
    "clear-local-activity": "PASS settings maintenance action rows",
    "check-updates": "PASS settings updater check rows",
    "install-update": "UNSUPPORTED no update artifact in fixture; updater installation not claimed",
    "copy-diagnostics": "PASS settings action row; diagnostics redaction reviewed",
    "issue-draft": "BLOCKED external browser/service write not broadened",
    "toggle-debug-overlay": "PASS settings debug overlay action row",
    "device-login": "BLOCKED — real OAuth device flow is not loopback-mocked and external service traffic is forbidden",
    "device-login-cancel": "BLOCKED — real OAuth device flow is not loopback-mocked and external service traffic is forbidden",
    "mini-expand-mode": "PASS physical compact/expanded mini geometry and control rows",
    "home-wave-settings": "PASS physical wave settings open/reset/close/mood rows",
    "search-empty-input-status": "PASS deterministic input-state matrix",
    "search-error-status": "PASS deterministic connectivity/search error matrix",
    "search-error-retry": "PASS physical retry matrix",
    "open-cache-folder": "PASS physical click through isolated fake xdg-open records local fixture cache path without external traffic",
    "issue-draft": "PASS physical click through isolated fake xdg-open records GitHub issue-draft URL without external traffic",
    "open-github-issues": "PASS physical click through isolated fake xdg-open records GitHub issues URL without external traffic",
    "logout": "PASS synthetic logout/reconnect invalidation evidence",
    "device-login-settings": "BLOCKED real OAuth device flow not loopback-mocked",
    "token-delete-retry": "PASS isolated filesystem failure physically rendered the auth retry control; keyboard retry preserved the truthful blocked state while token was a directory, and mouse retry cleared it after local recovery",
    "connect": "PASS token connect fixture/auth evidence",
}



def disposition_status(value: str) -> str:
    for status in ("PASS", "PARTIAL", "BLOCKED", "UNSUPPORTED", "SOURCE-ONLY", "DYNAMIC-REVIEW", "DYNAMIC-SOURCE-ONLY", "UNMAPPED"):
        if value == status or value.startswith(status + " ") or value.startswith(status + " —"):
            return status
    if value in {"MATRIX-MATCHED", "DYNAMIC-REVIEW"}:
        return value
    return value.split(None, 1)[0] if value else "UNKNOWN"


def build(app_rs: Path, matrix_path: Path, runtime_root: Path) -> dict[str, Any]:
    source = extract_source(app_rs)
    rows = load_matrix(matrix_path)
    runtime = load_runtime(runtime_root)
    controls = []
    for control in source["controls"]:
        row = dict(control)
        row["evidence_match"] = LINE_CONTROL_DISPOSITIONS.get(
            (control["line"], control["function"]),
            FUNCTION_CONTROL_DISPOSITIONS.get(
                control["function"],
                STATIC_CONTROL_DISPOSITIONS.get(control["static_id"] or "", control_matrix_match(control, rows)),
            ),
        )
        controls.append(row)
    counts: dict[str, int] = {}
    for row in rows:
        counts[row.get("status", "UNKNOWN")] = counts.get(row.get("status", "UNKNOWN"), 0) + 1
    match_counts: dict[str, int] = {}
    for control in controls:
        status = disposition_status(control["evidence_match"])
        control["evidence_status"] = status
        match_counts[status] = match_counts.get(status, 0) + 1
    return {
        "warning": "Heuristic inventory; SOURCE-ONLY and DYNAMIC-REVIEW are explicit gaps, not hidden passes.",
        "source_counts": {
            "pages": len(source["pages"]),
            "actions": len(source["actions"]),
            "button_like_sites": len(controls),
            "input_states": len(source["inputs"]),
            "slider_states": len(source["sliders"]),
        },
        "matrix_counts": counts,
        "matrix_rows": len(rows),
        "control_match_counts": match_counts,
        "pages": source["pages"],
        "actions": source["actions"],
        "inputs": source["inputs"],
        "sliders": source["sliders"],
        "controls": controls,
        "route_dispositions": {page: ROUTE_DISPOSITIONS.get(page, ("UNMAPPED", "no manual route disposition")) for page in source["pages"]},
        "action_dispositions": {action: ACTION_DISPOSITIONS.get(action, "UNMAPPED — requires manual disposition") for action in source["actions"]},
        "runtime_interactions": runtime,
    }


def write_markdown(data: dict[str, Any], path: Path) -> None:
    lines = [
        "# UI control inventory coverage",
        "",
        data["warning"],
        "",
        "## Counts",
        "",
        "| Kind | Count |",
        "|---|---:|",
    ]
    for key, value in data["source_counts"].items():
        lines.append(f"| source {key} | {value} |")
    lines.append(f"| behavioral matrix rows | {data['matrix_rows']} |")
    for key, value in sorted(data["control_match_counts"].items()):
        lines.append(f"| control evidence `{key}` | {value} |")
    lines += ["", "## Matrix status counts", "", "| Status | Count |", "|---|---:|"]
    for key, value in sorted(data["matrix_counts"].items()):
        lines.append(f"| {key} | {value} |")
    lines += ["", "## Runtime interaction inventory", ""]
    runtime = data["runtime_interactions"]
    lines.append(f"Phases: {', '.join(runtime.get('phases', []))}")
    lines.append(f"Unique clicked/accessibility-activated names: {len(runtime.get('mouse', []))}; unique keys/chords: {len(runtime.get('keys', []))}; scroll actions: {runtime.get('scrolls', 0)}")
    lines += ["", "## Route dispositions", "", "| Route | Status | Evidence/limit |", "|---|---|---|"]
    for route, (status, note) in data["route_dispositions"].items():
        lines.append(f"| {route} | {status} | {note} |")
    lines += ["", "## Keyboard action dispositions", "", "| Action | Disposition |", "|---|---|"]
    for action, note in data["action_dispositions"].items():
        lines.append(f"| {action} | {note} |")
    lines += ["", "## Source-only or dynamic controls requiring manual disposition", "", "| Line | ID/expression | Function | Match |", "|---:|---|---|---|"]
    for row in data["controls"]:
        if row["evidence_status"] in {"SOURCE-ONLY", "DYNAMIC-REVIEW", "DYNAMIC-SOURCE-ONLY"}:
            expr = row["static_id"] or row["expression"]
            lines.append(f"| {row['line']} | `{expr}` | `{row['function']}` | {row['evidence_match']} |")
    path.write_text("\n".join(lines) + "\n")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--app", default="src/app.rs")
    parser.add_argument("--matrix", required=True)
    parser.add_argument("--runtime-root", required=True)
    parser.add_argument("--out", required=True)
    args = parser.parse_args()
    data = build(Path(args.app), Path(args.matrix), Path(args.runtime_root))
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(data, ensure_ascii=False, indent=2))
    write_markdown(data, out.with_suffix(".md"))
    print(json.dumps({"source_counts": data["source_counts"], "matrix_counts": data["matrix_counts"], "control_match_counts": data["control_match_counts"]}, ensure_ascii=False, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
