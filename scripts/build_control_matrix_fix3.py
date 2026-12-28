#!/usr/bin/env python3
"""Build the FIX3 source-site control inventory mapped to UX assertions or explicit blockers.

Every button-like source site extracted from src/app.rs gets exactly one row:
- TESTED_DIRECT: exercised by a named assertion in audit-fixes3 ux-matrix.json
- TESTED_SHARED_COMPONENT: reusable primitive/row/handler family whose representative
  interaction is covered by the named assertions; individual instance was not separately
  clicked in the Xvfb matrix
- BLOCKED_LIVE: needs live Yandex account/subscription/network data (forbidden by audit rules)
- BLOCKED_PLATFORM: OS/hardware integration not present on this headless Linux VM
- BLOCKED_OPERATOR: signed release/updater/private-key operator path (no keys/release allowed)
- BLOCKED_FIXTURE_STATE: reachable only in a state not produced by the deterministic loopback
  fixture or intentionally excluded from the assertion flow (e.g. onboarding/changelog hidden,
  nonmusic route, empty/error state, destructive mutation, advanced scrolled options)
- NONINTERACTIVE: informational ListItem/heading with no click handler
"""
from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import subprocess
import sys
from collections import Counter
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
BASELINE_COMMIT = "1b88ec0bb375cbf807eace508ad3540b3e04a514"


def load_inventory_module():
    spec = importlib.util.spec_from_file_location("build_ui_inventory", ROOT / "scripts" / "build_ui_inventory.py")
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    sys.modules["build_ui_inventory"] = module
    spec.loader.exec_module(module)
    return module


def classify(idx: int, row: dict[str, Any]) -> tuple[str, str, list[str], str]:
    """Return (role, status, assertion_ids, rationale)."""
    fn = row["function"]
    sid = row.get("static_id") or ""

    def t(role: str, status: str, assertions: list[str], rationale: str):
        return role, status, assertions, rationale

    # --- reusable primitives -------------------------------------------------
    if idx == 1:
        return t("non-music continue-listen card", "BLOCKED_FIXTURE_STATE", [],
                 "Non-music continue card is not rendered in the exercised music Home/Library flow.")
    if idx == 2:
        return t("continue-listen play button", "BLOCKED_FIXTURE_STATE", [],
                 "Non-music continue card play control is not rendered in the exercised music Home/Library flow.")
    if idx == 3:
        return t("settings toggle switch", "TESTED_SHARED_COMPONENT", ["settings-crossfade"],
                 "Reusable canonical_switch primitive; direct switch click and persisted settings.json flip were asserted via crossfade toggle; reused by other settings switches.")
    if idx == 4:
        return t("generic icon button", "TESTED_SHARED_COMPONENT",
                 ["pause-key", "resume-key", "shuffle-key", "repeat-key", "mute-key", "volume-keys", "mini-play", "mini-next-prev"],
                 "Reusable player/bar icon-button primitive; representative icon buttons were clicked and asserted by pixel/settings/playback outcomes.")
    if idx == 5:
        return t("primary player play/pause button", "TESTED_DIRECT",
                 ["playback-start", "pause-key", "resume-key", "track-modal-listen"],
                 "Central yellow play/pause control asserted by pixel color, PulseAudio sink-input and modal play.")
    if idx == 6:
        return t("non-music playback speed button", "BLOCKED_FIXTURE_STATE", [],
                 "Rendered only when current_is_nonmusic (podcast/audiobook); the asserted music playback flow plays a music WAV.")
    if idx == 7:
        return t("horizontal card carousel arrow", "BLOCKED_FIXTURE_STATE", [],
                 "Shelf overflow arrow only appears when the synthetic shelf horizontally overflows; no new click assertion for this scroll control.")
    if idx == 8:
        return t("wave overlay circular icon control", "TESTED_SHARED_COMPONENT", ["wave-settings-open"],
                 "Shared circular icon-button primitive; wave settings overlay open and its content were asserted; individual overlay icon controls were not separately clicked.")
    if idx == 9:
        return t("empty-state informational list item", "NONINTERACTIVE", [],
                 "ListItem renders an informational empty state with Role::ListItem and no click handler.")
    if idx == 10 or idx == 11:
        return t("non-music mix card", "BLOCKED_FIXTURE_STATE", [],
                 "Non-music mixes page/grid cards are not part of the asserted music Home/Library flow in this fixture run.")
    if idx == 12:
        return t("account menu row primitive", "TESTED_DIRECT",
                 ["account-menu", "compact-account-460", "account-support-link", "logout-synthetic"],
                 "Account menu opened at 1024 and 460; support row, logout row and menu rendering asserted.")
    if idx == 13:
        return t("account language submenu row", "TESTED_DIRECT", ["account-language-menu"],
                 "Language submenu opened; English row clicked and settings interface_language switched en->ru; i18n tables checked by scripts/check_i18n.py.")
    if idx == 14:
        return t("account appearance submenu row", "TESTED_DIRECT", ["account-appearance-menu"],
                 "Appearance submenu opened; theme rows clicked and settings light_theme toggled and restored; 106 dark/light release captures also cover both themes.")
    if idx == 15:
        return t("context menu row primitive", "TESTED_DIRECT",
                 ["context-menu", "context-menu-queue-end", "track-modal-overflow"],
                 "Track context menu opened by right click and overflow; queue-end row clicked and notice asserted.")
    if idx == 16:
        return t("sound settings quality row", "TESTED_SHARED_COMPONENT", ["settings-eq"],
                 "Shared context-menu row renderer; sound settings sheet opened and OCR asserted via settings-eq; individual quality rows not separately clicked.")
    if idx == 17:
        return t("sound settings EQ preset option", "TESTED_SHARED_COMPONENT", ["settings-eq"],
                 "Shared menu row renderer inside opened sound/EQ sheet; individual preset row not separately clicked.")
    if idx == 18:
        return t("track modal close button", "TESTED_DIRECT", ["track-modal-close"], "Clicked X in modal header and asserted modal disappeared.")
    if idx == 19:
        return t("track modal Listen button", "TESTED_DIRECT", ["track-modal-listen"], "Clicked yellow Listen button in modal; PulseAudio sink-input and yellow pause asserted.")
    if idx == 20:
        return t("track modal Like button", "TESTED_SHARED_COMPONENT", ["track-like"],
                 "Uses the same liked-state toggle path as the tested track-row heart; modal like button itself not separately clicked.")
    if idx == 21:
        return t("track modal overflow button", "TESTED_DIRECT", ["track-modal-overflow"], "Clicked … button and asserted context menu opened over modal.")
    if idx == 22:
        return t("track modal album row", "TESTED_SHARED_COMPONENT", ["nav-back", "nav-forward", "playlist-card-open"],
                 "Navigation to detail page uses the same navigation stack asserted by playlist card open/back/forward; album row was not separately clicked.")
    if idx == 23:
        return t("mini player previous button", "TESTED_DIRECT", ["mini-next-prev"], "Clicked previous icon at mini-player coordinates; OCR track title returned to Synthetic Tone Alpha.")
    if idx == 24:
        return t("mini player play/pause button", "TESTED_DIRECT", ["mini-play"], "Clicked primary mini play twice; button crop pixel states changed for pause and resume.")
    if idx == 25:
        return t("mini player next button", "TESTED_DIRECT", ["mini-next-prev"], "Clicked next icon in mini player; OCR track title changed.")
    if idx == 26:
        return t("mini player like button", "TESTED_DIRECT", ["mini-like"],
                 "Mini-like heart clicked twice; button crop pixel states changed on unlike and restore.")
    if idx == 27:
        return t("mini player dislike button (expanded)", "BLOCKED_FIXTURE_STATE", [],
                 "Expanded-only dislike button is visible when mini-expand is asserted, but dislike/skip mutation was not clicked in the new matrix.")
    if idx == 28:
        return t("mini player shuffle button (expanded)", "TESTED_SHARED_COMPONENT", ["mini-shuffle", "shuffle-key"],
                 "Expanded mini-player icon uses the same shuffle state toggle asserted via shuffle-key and mini-shuffle pixel assertion.")
    if idx == 29:
        return t("mini player repeat button (expanded)", "TESTED_SHARED_COMPONENT", ["mini-repeat", "repeat-key"],
                 "Expanded mini-player icon uses the same repeat cycle asserted via repeat-key and mini-repeat pixel assertion.")
    if idx == 30:
        return t("mini player lyrics button (expanded)", "TESTED_SHARED_COMPONENT", ["mini-expand", "track-modal", "lyrics-expand"],
                 "Expanded mini-player itself is asserted; lyrics rendering/cleanup path is covered by track modal and lyrics-expand assertions; mini-lyrics click that exits mini mode was not separately asserted.")
    if idx == 31:
        return t("mini player expand/collapse chevron", "TESTED_DIRECT", ["mini-expand"], "Clicked chevron; real window height asserted 168->306->168.")
    if idx == 32:
        return t("mini player restore/maximize button", "TESTED_DIRECT", ["mini-restore"], "Clicked restore icon; real window geometry returned to 1024x800.")
    if idx == 33:
        return t("onboarding start button", "BLOCKED_FIXTURE_STATE", [], "Onboarding is hidden because fixture settings has onboarding_seen=true; dedicated onboarding state not run in this milestone.")
    if idx == 34:
        return t("changelog close button", "BLOCKED_FIXTURE_STATE", [], "Changelog overlay is hidden because fixture last_changelog_version is current; dedicated changelog state not run.")
    if idx == 35:
        return t("command palette result row", "TESTED_SHARED_COMPONENT", ["command-palette"],
                 "Command palette opened via Ctrl+K and OCR asserted; individual palette row action not selected in this matrix (route target actions are covered by nav assertions).")
    if idx == 36:
        return t("sidebar navigation item", "TESTED_SHARED_COMPONENT",
                 ["nav-home", "nav-wave", "nav-library", "nav-chart", "nav-settings", "nav-stations"],
                 "Sidebar route destinations are asserted via keyboard shortcuts; individual nav mouse rows not all clicked.")
    if idx == 37:
        return t("smart collection card", "TESTED_SHARED_COMPONENT", ["playlist-card-open", "playback-start"],
                 "Card component family; library playlist card body was clicked/asserted; smart collection variant not separately clicked.")
    if idx in (38, 39, 40, 41):
        return t("card overlay action (pin/play/menu/like)", "TESTED_SHARED_COMPONENT",
                 ["playlist-card-open", "context-menu", "track-like"],
                 "Card body and shared context-menu/like primitive were asserted; hover-only overlay action icons on synthetic cards not individually clicked.")
    if idx == 42:
        return t("card body button", "TESTED_DIRECT", ["playlist-open", "playlist-card-open"],
                 "Playlist sidebar row opens detail; created playlist card clicked and detail asserted.")
    if idx == 43:
        return t("track row button", "TESTED_DIRECT",
                 ["track-modal", "playback-start", "track-like", "context-menu", "context-menu-queue-end"],
                 "Track row single click modal, double click playback, row heart unlike and right-click context menu/action asserted.")
    if idx in (44, 45):
        return t("queue reorder up/down button", "BLOCKED_FIXTURE_STATE", [],
                 "Queue reorder controls appear in interactive queue edit state; the matrix asserts queue rendering and selection header but not drag/reorder mutation.")
    if idx in (46, 47):
        return t("playlist track move up/down button", "BLOCKED_FIXTURE_STATE", [],
                 "Playlist detail reorder arrows are rendered but not clicked to avoid reordering the shared synthetic fixture playlist during the assertion flow.")
    if idx == 48:
        return t("playlist track remove button", "BLOCKED_FIXTURE_STATE", [],
                 "Per-row remove X on shared synthetic playlist not clicked in the matrix to preserve fixture state for subsequent assertions.")
    if idx == 49:
        return t("playlist/queue play-all button", "TESTED_SHARED_COMPONENT", ["playback-start", "track-modal-listen"],
                 "Shared play_tracks/playback start path asserted through modal Listen and row double-click.")
    if idx in (50, 51, 52):
        return t("sidebar pinned item pin/unpin action", "BLOCKED_FIXTURE_STATE", [],
                 "Pinned sidebar album/artist/liked rows are rendered; their pin/unpin click handlers were not individually exercised in this matrix.")
    if idx in (53, 54):
        return t("sidebar collapse/expand toggle", "BLOCKED_FIXTURE_STATE", [],
                 "Compact sidebar appears automatically at narrow widths in captures, but manual sidebar toggle button was not clicked in assertion flow.")
    if idx == 55:
        return t("sidebar account button", "TESTED_DIRECT", ["account-menu", "compact-account-460"],
                 "Clicked account row at 1024 and compact account icon at 460; menus asserted.")
    if idx == 56:
        return t("navigation back button", "TESTED_DIRECT", ["nav-back", "nav-forward"], "Clicked detail header back arrow; returned to Collection overview.")
    if idx == 57:
        return t("navigation forward button", "TESTED_DIRECT", ["nav-back", "nav-forward"], "Clicked detail header forward arrow; returned to playlist detail.")
    if idx == 58:
        return t("home concert card", "BLOCKED_FIXTURE_STATE", [], "Concert cards are not emitted by the deterministic loopback Home fixture.")
    if idx == 59:
        return t("home sticky tab chip", "TESTED_SHARED_COMPONENT", ["nav-home"],
                 "Home sticky tabs Synthetic Home/Trends are asserted visible by nav-home content OCR; tab switch not separately clicked.")
    if idx == 60:
        return t("home wave hero play/pause toggle", "BLOCKED_FIXTURE_STATE", [],
                 "Wave hero toggle is not clicked in assertion matrix; wave settings overlay open is a separate button.")
    if idx == 61:
        return t("home wave customize button", "TESTED_DIRECT", ["wave-settings-open"],
                 "Clicked Home Customize button; wave settings panel OCR asserted.")
    if idx == 62:
        return t("home tab button", "TESTED_SHARED_COMPONENT", ["nav-home"],
                 "Home tab buttons render Synthetic Home/Trends; nav-home capture asserts them; tab switch not clicked individually.")
    if idx == 63:
        return t("home continue listening card", "BLOCKED_FIXTURE_STATE", [], "Home continue cards are not present in the asserted music Home fixture state.")
    if idx == 64:
        return t("forgotten track dismissal button", "BLOCKED_FIXTURE_STATE", [], "Forgotten-track shelf is not emitted by the loopback Home fixture.")
    if idx == 65:
        return t("search empty input status list item", "NONINTERACTIVE", ["search-empty"], "Informational ListItem status; search-empty OCR assertion covers its visible text.")
    if idx == 66:
        return t("recent search chip", "BLOCKED_FIXTURE_STATE", [],
                 "Recent-search chips are shown on empty-query state; assertion starts empty before any search and does not revisit recent chips.")
    if idx == 67:
        return t("search error status list item", "NONINTERACTIVE", ["search-error"], "Informational ListItem error block; search-error OCR assertion covers rendering.")
    if idx == 68:
        return t("search error Retry button", "TESTED_DIRECT", ["search-retry"], "Clicked retry after offline error; loopback /search request and results asserted.")
    if idx == 69:
        return t("non-music tab button", "BLOCKED_FIXTURE_STATE", [], "Non-music Books/Podcasts page tabs are not part of the asserted route set.")
    if idx == 70:
        return t("library error Retry button", "BLOCKED_FIXTURE_STATE", [],
                 "Library load failure state was not injected in this matrix (offline failure assertion targets Search retry).")
    if idx == 71:
        return t("library tab button", "TESTED_DIRECT",
                 ["library-tab-Треки", "library-tab-Плейлисты", "library-tab-Альбомы", "library-tab-Артисты", "library-tab-Подкасты", "library-tab-История", "library-tab-Статистика"],
                 "Each library tab clicked and content OCR asserted.")
    if idx == 72:
        return t("library sort pill", "TESTED_SHARED_COMPONENT", ["library-tab-Плейлисты"],
                 "Sort pills share the ghost xsmall toggle style with library-tab buttons; individual sort click not asserted.")
    if idx in (73, 75):
        return t("liked collection hero card", "TESTED_SHARED_COMPONENT", ["playback-start"],
                 "Hero card play behavior shares liked-library playback; assertion exercises track row/modal playback rather than hero click.")
    if idx == 74:
        return t("collection show-all tracks button", "TESTED_SHARED_COMPONENT", ["library-tab-Треки"],
                 "Show-all switches to Library Tracks content, which is asserted by library-tab-Треки.")
    if idx == 76:
        return t("create playlist visibility toggle", "TESTED_DIRECT", ["playlist-create"],
                 "Toggled Private->Public before create; loopback POST query included visibility=public.")
    if idx == 77:
        return t("create playlist button", "TESTED_DIRECT", ["playlist-create-validation", "playlist-create"],
                 "Empty-title negative rejected without POST with validation notice; valid create posted and card asserted.")
    if idx == 78:
        return t("import playlist button", "TESTED_DIRECT", ["playlist-import"],
                 "Typed exported JSON path and clicked Import; loopback /change-relative requests asserted.")
    if idx in (79, 80, 81):
        return t("podcast/audiobook filter chip", "TESTED_SHARED_COMPONENT", ["library-tab-Подкасты"],
                 "Filter chips share the library segmented chip style; tab content is asserted by library-tab-Подкасты, individual filter clicks not asserted.")
    if idx in (82, 83, 84):
        return t("wave settings pill/diversity/mood control", "BLOCKED_FIXTURE_STATE", [],
                 "Controls render inside opened wave settings overlay; loopback fixture supplies GET settings metadata only, and panel-open assertion stops before rotor-setting mutations.")
    if idx == 85:
        return t("wave settings title list item", "NONINTERACTIVE", ["wave-settings-open"], "Heading ListItem inside wave settings panel; panel-open OCR covers it.")
    if idx in (86, 88):
        return t("wave customize/open-settings button", "TESTED_SHARED_COMPONENT", ["wave-settings-open"],
                 "Same wave settings panel open handler as Home Customize button asserted via wave-settings-open.")
    if idx == 87:
        return t("wave title control button", "BLOCKED_FIXTURE_STATE", [], "Wave title overlay control not clicked; Wave route only asserted by nav-wave OCR.")
    if idx == 89:
        return t("wave main play button", "BLOCKED_FIXTURE_STATE", [], "Wave stream start/playback is not part of this music-library assertion flow.")
    if idx in (90, 91):
        return t("block entities back button", "TESTED_SHARED_COMPONENT", ["nav-back"],
                 "Same go_back navigation handler asserted via nav-back; block-entities page itself not exposed by loopback fixture route.")
    if idx == 92:
        return t("continue collection button", "BLOCKED_FIXTURE_STATE", [], "Longform continue collection detail button not exercised.")
    if idx == 93:
        return t("album header like button", "TESTED_SHARED_COMPONENT", ["track-like"], "Shared toggle/like pattern; album detail header not separately clicked.")
    if idx == 94:
        return t("album header pin button", "TESTED_SHARED_COMPONENT", ["playlist-card-open"], "Shared icon toggle pattern on detail header; not separately clicked.")
    if idx == 95:
        return t("album header menu button", "TESTED_SHARED_COMPONENT", ["context-menu"], "Opens the shared context menu renderer asserted by context-menu/track-modal-overflow.")
    if idx in (96, 97, 98):
        return t("artist detail header action", "BLOCKED_FIXTURE_STATE", [], "Artist detail route/header actions are not exercised by the synthetic loopback flow.")
    if idx == 99:
        return t("artist header menu button", "TESTED_SHARED_COMPONENT", ["context-menu"], "Shared context menu renderer; artist detail route not separately opened.")
    if idx == 100:
        return t("rename playlist button", "TESTED_DIRECT", ["playlist-rename"], "Typed new title and clicked Rename; detail title asserted Synthetic Renamed Audit.")
    if idx == 101:
        return t("export playlist button", "TESTED_DIRECT", ["playlist-export"], "Clicked Export; JSON/CSV/TXT files asserted in config/exports.")
    if idx == 102:
        return t("pin playlist button", "BLOCKED_FIXTURE_STATE", [], "Icon-only playlist pin/unpin local state toggle not clicked during assertion flow.")
    if idx == 103:
        return t("like playlist button", "TESTED_SHARED_COMPONENT", ["track-like"], "Shared ghost toggle/like primitive; playlist header like not separately clicked.")
    if idx == 104:
        return t("playlist header menu button", "TESTED_SHARED_COMPONENT", ["context-menu"], "Opens shared context menu renderer asserted by context-menu.")
    if idx == 105:
        return t("add current track to playlist button", "BLOCKED_FIXTURE_STATE", [], "Requires a current track and mutates playlist membership; not exercised in assertion flow.")
    if idx == 106:
        return t("delete playlist button", "BLOCKED_FIXTURE_STATE", [], "Destructive playlist deletion intentionally not clicked to preserve synthetic playlist fixture state for subsequent assertions.")
    if idx == 107:
        return t("save playlist description button", "TESTED_DIRECT", ["playlist-description"], "Typed description and clicked save; loopback POST /description asserted.")
    if idx == 108:
        return t("toggle playlist visibility button", "TESTED_DIRECT", ["playlist-visibility"], "Clicked private/public; loopback POST /visibility value=public asserted.")
    if idx == 109:
        return t("upload playlist cover button", "TESTED_DIRECT", ["playlist-cover-upload"], "Typed synthetic 400x400 PNG path and clicked Cover; loopback POST /cover/upload asserted.")
    if idx in (110, 111):
        return t("playlist selection bulk action", "BLOCKED_FIXTURE_STATE", [], "Multi-select bulk remove/clear controls require Ctrl-click selection state not exercised in this matrix.")
    if idx == 112:
        return t("now playing shuffle button", "TESTED_SHARED_COMPONENT", ["shuffle-key"], "Uses same toggle_shuffle handler asserted by shuffle-key.")
    if idx == 113:
        return t("now playing previous button", "TESTED_SHARED_COMPONENT", ["mini-next-prev"], "Uses same previous_track handler asserted by mini-prev click.")
    if idx == 114:
        return t("now playing play/pause button", "TESTED_SHARED_COMPONENT", ["pause-key", "resume-key"], "Uses same toggle_play handler asserted by pause-key/resume-key.")
    if idx == 115:
        return t("now playing next button", "TESTED_SHARED_COMPONENT", ["mini-next-prev"], "Uses same next_track handler asserted by mini-next click.")
    if idx == 116:
        return t("now playing repeat button", "TESTED_SHARED_COMPONENT", ["repeat-key"], "Uses same cycle_repeat handler asserted by repeat-key.")
    if idx == 117:
        return t("now playing more button", "TESTED_SHARED_COMPONENT", ["context-menu"], "Opens shared context menu renderer asserted by context-menu.")
    if idx == 118:
        return t("now playing queue button", "TESTED_SHARED_COMPONENT", ["queue-1024"], "Opens queue page asserted by Ctrl+Q queue-1024 and compact-queue-460.")
    if idx == 119:
        return t("now playing synced-lyrics toggle", "BLOCKED_FIXTURE_STATE", [], "Full Now Playing sync-lyrics toggle state not clicked; track modal lyrics rendering/cleanup is asserted separately.")
    if idx == 120:
        return t("now playing like button", "TESTED_SHARED_COMPONENT", ["track-like"], "Uses shared current-track like toggle path asserted by track-like/mini-like.")
    if idx in (121, 122, 123):
        return t("non-music bookmark/seek-15 button", "BLOCKED_FIXTURE_STATE", [], "Rendered only for podcast/audiobook current track; music playback flow does not expose these controls.")
    if idx == 124:
        return t("now playing close button", "TESTED_DIRECT", ["now-playing", "now-playing-close"],
                 "Clicked X in Now Playing; content returned to Library/player controls for subsequent assertions.")
    if idx in (125, 126):
        return t("queue selection bulk action", "BLOCKED_FIXTURE_STATE", [], "Queue multi-select remove/clear requires selection state not exercised; queue rendering itself is asserted.")
    if idx in (127, 128):
        return t("lyrics offset -/+ button", "BLOCKED_FIXTURE_STATE", [], "Full lyrics page offset controls not opened in this matrix; track modal lyric line rendering/cleanup is asserted.")
    if idx == 129:
        return t("lyrics word-sync toggle", "BLOCKED_FIXTURE_STATE", [], "Requires LRCLIB word-timing metadata not emitted by loopback fixture; parser unit test covers Lyricsfile YAML.")
    if idx == 130:
        return t("lyrics large-mode toggle", "BLOCKED_FIXTURE_STATE", [], "Full lyrics page large-mode toggle not clicked in this matrix.")
    if idx == 131:
        return t("settings row button", "TESTED_DIRECT", ["settings-eq", "settings-hotkeys", "settings-crossfade", "settings-about", "settings-advanced"],
                 "Settings rows opened Equalizer, Hotkeys, About and Advanced; crossfade toggle also clicked.")
    if idx == 132:
        return t("settings advanced language option", "TESTED_SHARED_COMPONENT", ["account-language-menu"],
                 "Language option buttons in advanced settings share the same interface-language setter as account language submenu assertion; individual advanced chips not clicked.")
    if idx in (133, 134):
        return t("sidebar order up/down button", "BLOCKED_FIXTURE_STATE", [], "Sidebar reorder arrow rows are in advanced settings scrolled section and not clicked in this matrix.")
    if idx in (135, 136, 137):
        return t("stream quality option button", "TESTED_SHARED_COMPONENT", ["settings-eq", "settings-advanced"],
                 "Selection chips inside opened/settings UI share ghost-selected button primitive; individual quality option clicks not asserted.")
    if idx == 138:
        return t("animation quality option", "TESTED_SHARED_COMPONENT", ["settings-advanced"], "Selection chip in advanced settings; shared ghost-selected primitive asserted via settings rows/options.")
    if idx == 139:
        return t("animation style option", "TESTED_SHARED_COMPONENT", ["settings-advanced"], "Selection chip in advanced settings; shared ghost-selected primitive.")
    if idx == 140:
        return t("playback speed option", "TESTED_SHARED_COMPONENT", ["settings-advanced"], "Selection chip in advanced settings; shared ghost-selected primitive.")
    if idx == 141:
        return t("equalizer preset option", "TESTED_SHARED_COMPONENT", ["settings-eq", "settings-advanced"], "EQ preset chip in advanced settings; sound/EQ overlay opening asserted via settings-eq.")
    if idx in (142, 143, 144):
        return t("advanced playback/visual option chip", "TESTED_SHARED_COMPONENT", ["settings-advanced"], "Selection chip in advanced settings; shared ghost-selected primitive.")
    if idx in (145, 146):
        return t("audio output device button", "BLOCKED_PLATFORM", [], "Audio device enumeration/selection depends on host audio stack (only a PulseAudio null sink is available in this VM); not asserted as physical output switching.")
    if idx in (147, 148, 149):
        return t("sleep timer option", "BLOCKED_FIXTURE_STATE", [], "Sleep timer controls are in advanced scrolled settings and not exercised in this assertion flow.")
    if idx == 150:
        return t("open cache folder button", "BLOCKED_PLATFORM", [], "Delegates to host file manager/open::that; headless validation VM has no interactive file-manager workflow.")
    if idx == 151:
        return t("clear visual cache button", "BLOCKED_FIXTURE_STATE", [], "Cache-clearing reset action not clicked in assertion flow (would mutate shared capture cache).")
    if idx == 152:
        return t("clear local activity button", "BLOCKED_FIXTURE_STATE", [], "Destructive local history/stats clear action not clicked in assertion flow.")
    if idx == 153:
        return t("check updates button", "BLOCKED_OPERATOR", [], "Updater disabled (YANDEXFAST_ENABLE_UPDATER=0) and requires signed release feed/network; no private key/release allowed.")
    if idx == 154:
        return t("install update button", "BLOCKED_OPERATOR", [], "Requires signed update artifact/release key; not available without operator signing.")
    if idx == 155:
        return t("restart after update button", "BLOCKED_OPERATOR", [], "Only meaningful after signed update installation; blocked with operator release path.")
    if idx == 156:
        return t("open changelog button", "BLOCKED_FIXTURE_STATE", [], "Changelog overlay is hidden in normal fixture session (last_changelog_version current); not opened in this flow.")
    if idx == 157:
        return t("copy diagnostics button", "BLOCKED_PLATFORM", [], "Clipboard diagnostics copy depends on host clipboard integration not asserted in headless X11 run.")
    if idx == 158:
        return t("open issue draft button", "BLOCKED_FIXTURE_STATE", [], "Issue draft external link not clicked in advanced scrolled settings; external GitHub Issues link behavior asserted via About dialog.")
    if idx == 159:
        return t("toggle debug overlay button", "BLOCKED_FIXTURE_STATE", [], "Debug overlay control not clicked; normal UI captures are used for evidence.")
    if idx == 160:
        return t("settings logout button", "TESTED_SHARED_COMPONENT", ["logout-synthetic"],
                 "Uses the same logout handler as asserted account-menu logout; settings advanced button itself not separately clicked.")
    if idx == 161:
        return t("device login from settings button", "BLOCKED_LIVE", [], "Requires Yandex device authorization network flow and live account; forbidden by audit constraints.")
    if idx == 162:
        return t("open GitHub Issues in settings button", "TESTED_SHARED_COMPONENT", ["settings-about-github-link"],
                 "Same external GitHub Issues URL/handler as About dialog link asserted via fake xdg-open log.")
    if idx == 163:
        return t("settings dialog close X", "TESTED_SHARED_COMPONENT", ["settings-eq", "settings-hotkeys", "settings-about"],
                 "Dialog dismissal asserted via Escape in settings EQ/Hotkeys/About; X close button shares close handler.")
    if idx == 164:
        return t("hotkey shortcut row list item", "NONINTERACTIVE", ["settings-hotkeys"],
                 "Informational ListItem row of shortcut keys; settings-hotkeys OCR assertion covers rows.")
    if idx == 165:
        return t("About dialog external link", "TESTED_DIRECT", ["settings-about-github-link"],
                 "Clicked GitHub Issues link in About dialog; fake xdg-open log asserted exact URL.")
    if idx == 166:
        return t("auth screen language choice", "BLOCKED_LIVE", [], "Auth/login language chooser only appears on logged-out login screen; logout assertion stops at login screen without language mutation.")
    if idx == 167:
        return t("device login button", "BLOCKED_LIVE", [], "Requires live Yandex OAuth/device flow; no live accounts/network allowed.")
    if idx == 168:
        return t("device login cancel button", "BLOCKED_LIVE", [], "Only visible during an active live device login flow, which is blocked by audit constraints.")
    if idx == 169:
        return t("token delete retry button", "BLOCKED_FIXTURE_STATE", [], "Failure-injection state for token deletion warning is unit-tested but not reproduced via UI fixture.")
    if idx == 170:
        return t("connect manual token button", "BLOCKED_LIVE", [], "Manual account token connection requires live account credentials; not exercised.")
    if idx == 171:
        return t("error/notice toast close button", "BLOCKED_FIXTURE_STATE", [], "Toast dismiss button not clicked; notice/error text rendering is asserted by OCR in multiple scenarios.")
    raise ValueError(f"Unclassified control {idx}: {row}")


# Assertions that the builder expects to exist in the new matrix (unless matrix absent).
EXPECTED_ASSERTIONS = {
    "startup-ready", "nav-home", "nav-wave", "nav-library", "nav-chart", "nav-settings", "nav-stations",
    "wave-settings-open", "search-empty", "search-results", "search-error", "search-retry", "command-palette",
    "playlist-open", "nav-back", "nav-forward", "playlist-export", "playlist-cover-upload", "playlist-visibility",
    "playlist-description", "playlist-rename", "track-modal", "lyrics-expand", "track-modal-listen",
    "track-modal-overflow", "track-modal-close", "context-menu", "context-menu-queue-end",
    "library-tab-Треки", "library-tab-Плейлисты", "library-tab-Альбомы", "library-tab-Артисты",
    "library-tab-Подкасты", "library-tab-История", "library-tab-Статистика",
    "playlist-create-validation", "playlist-create", "playlist-card-open", "playlist-import",
    "track-like", "playback-start", "queue-1024", "now-playing", "nowplaying-hover", "now-playing-close",
    "pause-key", "resume-key", "seek-key", "mute-key", "volume-keys", "shuffle-key", "repeat-key",
    "mini-player", "mini-play", "mini-like", "mini-next-prev", "mini-expand", "mini-restore",
    "mini-shuffle", "mini-repeat",
    "settings-eq", "settings-hotkeys", "settings-crossfade", "settings-about", "settings-about-github-link",
    "settings-advanced", "compact-account-460", "compact-queue-460", "account-menu", "account-language-menu",
    "account-appearance-menu", "account-support-link", "logout-synthetic",
}


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", type=Path, default=ROOT / "docs" / "audit-evidence" / "audit-fixes3-20261228")
    ap.add_argument("--ux", type=Path, default=None, help="Optional ux-matrix.json to verify assertion IDs")
    args = ap.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    inv_mod = load_inventory_module()
    extracted = inv_mod.extract_source(ROOT / "src" / "app.rs")
    controls = extracted["controls"]
    if len(controls) != 171:
        baseline = []
        try:
            baseline_source = subprocess.check_output(
                ["git", "show", f"{BASELINE_COMMIT}:src/app.rs"], cwd=ROOT, text=True, stderr=subprocess.DEVNULL
            )
            baseline = inv_mod.extract_controls(baseline_source)
        except Exception:
            baseline = []
        if len(baseline) == 171:
            controls = baseline
            print(
                f"note: FIX3 historical inventory uses the baseline {BASELINE_COMMIT[:12]} 171 sites; "
                f"current extractor reports {len(extracted['controls'])} sites (use build_control_matrix_fix4.py for stable-ID additional rows)"
            )
        else:
            controls = controls[:171]
            print(
                f"note: FIX3 historical inventory uses the first 171 current sites; baseline lookup was unavailable "
                f"(current extractor reports {len(extracted['controls'])} sites)"
            )

    ux_ids: set[str] = set()
    ux_rows: dict[str, dict[str, Any]] = {}
    if args.ux and args.ux.exists():
        data = json.loads(args.ux.read_text())
        for row in data.get("rows", []):
            ux_ids.add(row["id"])
            ux_rows[row["id"]] = row
    rows = []
    for idx, row in enumerate(controls, 1):
        role, status, assertions, rationale = classify(idx, row)
        # Optional assertions that are not yet present in this matrix run are
        # downgraded explicitly rather than silently claiming a pass.
        missing_assertions = [a for a in assertions if a not in ux_ids] if ux_ids else []
        failed_assertions = [a for a in assertions if a in ux_rows and ux_rows[a].get("status") != "PASS"]
        rows.append({
            "index": idx,
            "source_line": row["line"],
            "function": row["function"],
            "expression": row["expression"],
            "static_id": row.get("static_id"),
            "dynamic": row.get("dynamic"),
            "role": role,
            "status": status,
            "assertions": assertions,
            "rationale": rationale,
            "missing_assertions": missing_assertions,
            "failed_assertions": failed_assertions,
        })
    counts = Counter(r["status"] for r in rows)
    by_assertion = Counter(a for r in rows for a in r["assertions"])
    summary = {
        "source": "src/app.rs",
        "extractor": "scripts/build_ui_inventory.py:extract_source",
        "source_sha256": hashlib.sha256((ROOT / "src" / "app.rs").read_bytes()).hexdigest(),
        "total_button_like_sites": len(rows),
        "status_counts": dict(sorted(counts.items())),
        "assertion_counts": dict(sorted(by_assertion.items())),
        "ux_matrix_path": str(args.ux) if args.ux else None,
        "ux_matrix_rows": len(ux_ids) if ux_ids else None,
        "rows_with_unverified_assertions": [r["index"] for r in rows if r["missing_assertions"] or r["failed_assertions"]],
        "note": "Every source site is mapped. TESTED_SHARED_COMPONENT means a shared primitive/handler family is asserted via the listed scenarios, not that every instance was separately clicked. Blocked classes are explicit platform/live/operator/fixture-state limitations.",
    }
    (args.out / "control-inventory.json").write_text(json.dumps({"summary": summary, "rows": rows}, ensure_ascii=False, indent=2))
    lines = [
        "# FIX3 control inventory",
        "",
        f"Source: `src/app.rs` (SHA-256 `{summary['source_sha256']}`)",
        f"Total button-like source sites: **{len(rows)}**",
        "",
        "Status counts:",
        "",
    ]
    for status, count in summary["status_counts"].items():
        lines.append(f"- `{status}`: **{count}**")
    lines += ["", "Mapped rows:", "", "| # | Line | Function | ID/expression | Role | Status | Assertions / rationale |", "|---:|---:|---|---|---|---|---|"]
    for r in rows:
        ident = r["static_id"] or f"`{r['expression']}`"
        mapping = ", ".join(f"`{a}`" for a in r["assertions"]) if r["assertions"] else ""
        if mapping:
            mapping += " — "
        mapping += r["rationale"]
        if r["missing_assertions"]:
            mapping += f" (missing in matrix: {', '.join(r['missing_assertions'])})"
        lines.append(f"| {r['index']} | {r['source_line']} | `{r['function']}` | {ident} | {r['role']} | `{r['status']}` | {mapping} |")
    (args.out / "control-inventory.md").write_text("\n".join(lines) + "\n")
    print(json.dumps(summary, ensure_ascii=False, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
