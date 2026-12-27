# UI control inventory coverage

Heuristic inventory; SOURCE-ONLY and DYNAMIC-REVIEW are explicit gaps, not hidden passes.

## Counts

| Kind | Count |
|---|---:|
| source pages | 16 |
| source actions | 44 |
| source button_like_sites | 170 |
| source input_states | 10 |
| source slider_states | 3 |
| behavioral matrix rows | 261 |
| control evidence `BLOCKED` | 7 |
| control evidence `DYNAMIC-REVIEW` | 31 |
| control evidence `PARTIAL` | 1 |
| control evidence `PASS` | 130 |
| control evidence `UNSUPPORTED` | 1 |

## Matrix status counts

| Status | Count |
|---|---:|
| BLOCKED | 6 |
| PASS | 253 |
| UNSUPPORTED | 2 |

## Runtime interaction inventory

Phases: keyboard, library, player, search, settings, shell
Unique clicked/accessibility-activated names: 148; unique keys/chords: 38; scroll actions: 17

## Route dispositions

| Route | Status | Evidence/limit |
|---|---|---|
| Home | PASS | shell navigation/resize plus deterministic landing metadata |
| Search | PASS | shell error/connectivity plus full search closure matrix |
| Library | PASS | all fixture tabs/detail/filter/sort/rename/reorder/remove interactions |
| NonMusic | PASS | podcast/audiobook fixture playback, filters and bookmark/speed hotkeys |
| Wave | PARTIAL | navigation/customize surface tested; service Rotor playback remains external |
| Stations | PARTIAL | deterministic station metadata render tested; station streaming external |
| Chart | PASS | deterministic chart metadata render/navigation tested |
| Settings | PASS | settings rows/dialogs/toggles/choices/actions matrix |
| AlbumDetail | PASS | fixture album detail opens tracks/back |
| ArtistDetail | PASS | fixture artist detail opens tracks/back |
| PlaylistDetail | PASS | fixture playlist detail rename/filter/reorder/remove/back/forward |
| ConcertDetail | UNSUPPORTED | no deterministic concert fixture/service-safe route in current harness |
| BlockEntities | PARTIAL | covered indirectly through home/detail navigation; no exhaustive synthetic block permutation |
| Queue | PASS | overlay/fullscreen queue, reorder and keyboard queue actions |
| Lyrics | BLOCKED | synced lyrics require protected service content |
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
| TrackRadioAction | BLOCKED protected/service radio |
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
| 3711 | `ElementId::Name(id.into(` | `continue_base_card` | DYNAMIC-REVIEW |
| 4443 | `id` | `canonical_switch` | DYNAMIC-REVIEW |
| 4697 | `id` | `canonical_player_icon_button` | DYNAMIC-REVIEW |
| 4849 | `ElementId::Name(button_key.clone(` | `carousel_arrow_button` | DYNAMIC-REVIEW |
| 5484 | `id` | `wave_circle_control` | DYNAMIC-REVIEW |
| 5556 | `format!("empty-state-{title}"` | `empty_state` | DYNAMIC-REVIEW |
| 6738 | `element_id` | `canonical_mix_grid_card` | DYNAMIC-REVIEW |
| 6869 | `element_id` | `canonical_mixes_page_card` | DYNAMIC-REVIEW |
| 15523 | `$id` | `render_account_context_menu` | DYNAMIC-REVIEW |
| 16125 | `row_id` | `render_context_menu` | DYNAMIC-REVIEW |
| 16544 | `id` | `render_context_menu` | DYNAMIC-REVIEW |
| 18529 | `id` | `nav_item` | DYNAMIC-REVIEW |
| 18778 | `key` | `smart_collection_card` | DYNAMIC-REVIEW |
| 19187 | `id` | `card_with_chart_sized` | DYNAMIC-REVIEW |
| 20150 | `id` | `play_all_button` | DYNAMIC-REVIEW |
| 21578 | `id` | `render_home_sticky_tabs_overlay` | DYNAMIC-REVIEW |
| 21862 | `id` | `render_home` | DYNAMIC-REVIEW |
| 23429 | `id` | `render_library` | DYNAMIC-REVIEW |
| 23622 | `id` | `render_library` | DYNAMIC-REVIEW |
| 24909 | `format!("wave-mood-energy-{}", value.value` | `wave_setting_mood_circle` | DYNAMIC-REVIEW |
| 28905 | `$id` | `render_settings_body` | DYNAMIC-REVIEW |
| 29077 | `id` | `render_settings_advanced_body` | DYNAMIC-REVIEW |
| 29125 | `format!("sidebar-up-{key}"` | `render_settings_advanced_body` | DYNAMIC-REVIEW |
| 29136 | `format!("sidebar-down-{key}"` | `render_settings_advanced_body` | DYNAMIC-REVIEW |
| 29243 | `id` | `render_settings_advanced_body` | DYNAMIC-REVIEW |
| 29262 | `id` | `render_settings_advanced_body` | DYNAMIC-REVIEW |
| 29281 | `id` | `render_settings_advanced_body` | DYNAMIC-REVIEW |
| 29329 | `id` | `render_settings_advanced_body` | DYNAMIC-REVIEW |
| 29350 | `id` | `render_settings_advanced_body` | DYNAMIC-REVIEW |
| 29367 | `id` | `render_settings_advanced_body` | DYNAMIC-REVIEW |
| 29922 | `id` | `render_auth` | DYNAMIC-REVIEW |
