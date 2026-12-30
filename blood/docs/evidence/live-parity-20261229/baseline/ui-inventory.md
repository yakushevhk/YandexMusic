# UI control inventory coverage

Heuristic inventory; SOURCE-ONLY and DYNAMIC-REVIEW are explicit gaps, not hidden passes.

## Counts

| Kind | Count |
|---|---:|
| source pages | 16 |
| source actions | 44 |
| source button_like_sites | 178 |
| source input_states | 10 |
| source slider_states | 4 |
| behavioral matrix rows | 262 |
| control evidence `BLOCKED` | 3 |
| control evidence `DYNAMIC-REVIEW` | 33 |
| control evidence `PASS` | 139 |
| control evidence `SOURCE-ONLY` | 2 |
| control evidence `UNSUPPORTED` | 1 |

## Matrix status counts

| Status | Count |
|---|---:|
| BLOCKED | 6 |
| PASS | 254 |
| UNSUPPORTED | 2 |

## Runtime interaction inventory

Phases: keyboard, library, player, search, settings, shell
Unique clicked/accessibility-activated names: 148; unique keys/chords: 38; scroll actions: 23

## Route dispositions

| Route | Status | Evidence/limit |
|---|---|---|
| Home | PASS | shell navigation/resize plus deterministic landing metadata |
| Search | PASS | shell error/connectivity plus full search closure matrix |
| Library | PASS | all fixture tabs/detail/filter/sort/rename/reorder/remove interactions |
| NonMusic | PASS | podcast/audiobook fixture playback, filters and bookmark/speed hotkeys |
| Wave | PARTIAL | loopback-only Rotor session/start/refresh/track-seed wiring physically tested; real Rotor streaming remains external/blocked |
| Stations | PARTIAL | deterministic station metadata render tested; station streaming external |
| Chart | PASS | deterministic chart metadata render/navigation tested |
| Settings | PASS | settings rows/dialogs/toggles/choices/actions matrix |
| AlbumDetail | PASS | fixture album detail opens tracks/back |
| ArtistDetail | PASS | fixture artist detail opens tracks/back |
| PlaylistDetail | PASS | fixture playlist detail rename/filter/reorder/remove/back/forward |
| ConcertDetail | UNSUPPORTED | no deterministic concert fixture/service-safe route in current harness |
| BlockEntities | PASS | deterministic synthetic /mixes deep-link route rendered loopback metadata and both generated mix cards were physically clicked |
| Queue | PASS | overlay/fullscreen queue, reorder and keyboard queue actions |
| Lyrics | PARTIAL | loopback-only original synthetic LRC rendering, accessibility and offset controls physically tested; protected service lyrics remain blocked |
| NowPlaying | PASS | fullscreen open/close/hover/queue/controls |

## Keyboard action dispositions

| Action | Disposition |
|---|---|
| TogglePlayback | PASS physical click/Space/K/MPRIS |
| NextTrackAction | PASS physical/plain N/Ctrl+Right fixture |
| PreviousTrackAction | PASS physical/plain P/Ctrl+Left fixture |
| SeekForwardAction | PASS Right/L and Ctrl+Shift+Right fixture |
| SeekBackwardAction | PASS Left/J and Ctrl+Shift+Left fixture |
| VolumeUpAction | PASS Up/Ctrl+Up fixture |
| VolumeDownAction | PASS Down/Ctrl+Down fixture |
| MuteAction | PASS click/M/Ctrl+M fixture |
| ToggleShuffleAction | PASS click/S pressed state |
| CycleRepeatAction | PASS click/R pressed state |
| GoHomeAction | PASS Ctrl+1 |
| GoWaveAction | PASS Ctrl+2 |
| GoLibraryAction | PASS Ctrl+3 |
| GoChartAction | PASS Ctrl+4 |
| GoStationsAction | PASS Ctrl+6 |
| GoSettingsAction | PASS Ctrl+5 |
| LikeCurrentAction | PASS fixture/local state only; real service mutation blocked |
| TrackRadioAction | PASS Ctrl+T created a loopback-only Rotor session seeded by the current synthetic track; real service radio remains blocked |
| FocusSearchAction | PASS Ctrl+F |
| CommandPaletteAction | PASS Ctrl+K |
| CommandPaletteNextAction | PASS command palette navigation rows |
| CommandPalettePreviousAction | PASS command palette navigation rows |
| MiniPlayerAction | PASS Ctrl+Shift+M |
| ListUpAction | PASS row keyboard movement |
| ListDownAction | PASS row keyboard movement |
| ListActivateAction | PASS Enter row activation/focus |
| ListPlayNextAction | PASS Ctrl+Enter |
| ListQueueEndAction | PASS Shift+Enter |
| ListLikeAction | PARTIAL fixture keyboard action; real mutation blocked |
| ShowQueueAction | PASS Ctrl+Q |
| BookmarkCurrentAction | PASS Ctrl+B local nonmusic bookmark |
| CycleSearchFilterAction | PASS Ctrl+Tab |
| SpeedDownAction | PASS Ctrl+[ local nonmusic speed |
| SpeedUpAction | PASS Ctrl+] local nonmusic speed |
| CloseOverlayAction | PASS Escape overlay/menu/dialog close |
| FocusNextControlAction | PASS deterministic shell Tab traversal |
| FocusPreviousControlAction | PASS deterministic shell Shift+Tab traversal |
| QuitApplicationAction | UNSUPPORTED destructive quit is not injected in fixture matrix |
| HideApplicationAction | UNSUPPORTED macOS-only GUI action unavailable on Linux VM |
| HideOthersAction | UNSUPPORTED macOS-only GUI action unavailable on Linux VM |
| MinimizeWindowAction | UNSUPPORTED platform window manager action not injected in headless Linux matrix |
| ZoomWindowAction | UNSUPPORTED macOS-only GUI action unavailable on Linux VM |
| ToggleFullScreenWindowAction | UNSUPPORTED OS fullscreen/window-manager action distinct from in-app Now Playing |
| CloseWindowAction | UNSUPPORTED destructive close is not used as a fixture interaction |

## Source-only or dynamic controls requiring manual disposition

| Line | ID/expression | Function | Match |
|---:|---|---|---|
| 3849 | `ElementId::Name(id.into(` | `continue_base_card` | DYNAMIC-REVIEW |
| 4528 | `id` | `linked_section_title` | DYNAMIC-REVIEW |
| 4592 | `id` | `canonical_switch` | DYNAMIC-REVIEW |
| 4850 | `id` | `canonical_player_icon_button` | DYNAMIC-REVIEW |
| 5013 | `ElementId::Name(button_key.clone(` | `carousel_arrow_button` | DYNAMIC-REVIEW |
| 5648 | `id` | `wave_circle_control` | DYNAMIC-REVIEW |
| 5720 | `format!("empty-state-{title}"` | `empty_state` | DYNAMIC-REVIEW |
| 6938 | `element_id` | `canonical_mix_grid_card` | DYNAMIC-REVIEW |
| 16785 | `$id` | `render_account_context_menu` | DYNAMIC-REVIEW |
| 17399 | `row_id` | `render_context_menu` | DYNAMIC-REVIEW |
| 17828 | `id` | `render_context_menu` | DYNAMIC-REVIEW |
| 18887 | `close_id` | `render_notification_toast` | DYNAMIC-REVIEW |
| 19979 | `id` | `nav_item` | DYNAMIC-REVIEW |
| 20246 | `key` | `smart_collection_card` | DYNAMIC-REVIEW |
| 20660 | `id` | `card_with_chart_sized` | DYNAMIC-REVIEW |
| 21628 | `id` | `play_all_button` | DYNAMIC-REVIEW |
| 22529 | `format!("footer-link-{id}"` | `render_footer` | DYNAMIC-REVIEW |
| 22603 | `footer-yandex-music-link` | `render_footer` | SOURCE-ONLY |
| 22633 | `footer-yandex-project-link` | `render_footer` | SOURCE-ONLY |
| 23158 | `id` | `render_home_sticky_tabs_overlay` | DYNAMIC-REVIEW |
| 23456 | `id` | `render_home` | DYNAMIC-REVIEW |
| 25052 | `id` | `render_library` | DYNAMIC-REVIEW |
| 25248 | `id` | `render_library` | DYNAMIC-REVIEW |
| 26554 | `format!("wave-mood-energy-{}", value.value` | `wave_setting_mood_circle` | DYNAMIC-REVIEW |
| 30650 | `$id` | `render_settings_body` | DYNAMIC-REVIEW |
| 30826 | `id` | `render_settings_advanced_body` | DYNAMIC-REVIEW |
| 30874 | `format!("sidebar-up-{key}"` | `render_settings_advanced_body` | DYNAMIC-REVIEW |
| 30885 | `format!("sidebar-down-{key}"` | `render_settings_advanced_body` | DYNAMIC-REVIEW |
| 30992 | `id` | `render_settings_advanced_body` | DYNAMIC-REVIEW |
| 31011 | `id` | `render_settings_advanced_body` | DYNAMIC-REVIEW |
| 31030 | `id` | `render_settings_advanced_body` | DYNAMIC-REVIEW |
| 31078 | `id` | `render_settings_advanced_body` | DYNAMIC-REVIEW |
| 31099 | `id` | `render_settings_advanced_body` | DYNAMIC-REVIEW |
| 31116 | `id` | `render_settings_advanced_body` | DYNAMIC-REVIEW |
| 31682 | `id` | `render_auth` | DYNAMIC-REVIEW |
