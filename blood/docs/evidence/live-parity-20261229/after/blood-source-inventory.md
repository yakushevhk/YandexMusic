# Blood source inventory after implementation

Main baseline SHA: `3d5abdc075c45dccc1349c5a7cb4a020f6b8467c`

| Kind | Baseline | After |
|---|---:|---:|
| pages | 13 | 13 |
| messages | 100 | 122 |
| library_tabs | 8 | 8 |
| search_filters | 6 | 6 |
| static_or_format_keys | 244 | 609 |
| on_click_sites | 38 | 43 |
| on_right_click_sites | 0 | 3 |
| on_drag_sites | 0 | 2 |
| field_widgets | 8 | 9 |
| button_box_widgets | 7 | 18 |
| draw_functions | 29 | 32 |

## Pages

Home, Wave, Library, Search, Chart, Settings, Stations, NonMusic, PlaylistDetail, ArtistDetail, AlbumDetail, NowPlaying, Queue

## Implemented since baseline

- Search suggestions for the deterministic fixture, with debounce/generation guard preserved.
- Track/playlist/queue context menus through real `on_right_click` sites.
- Playlist and queue row drag reordering through real `on_drag` sites; keyboard/chevron reorder preserved.
- Playlist JSON/CSV/TXT export and JSON roundtrip import inside the user-controlled local state directory.
- Authorized-local WAV import through a fixed `import.wav` handoff path, WAV validation, safe generated `state:local-import-N.wav` names, duplicate/unknown-track filtering and persistence.
- Startup persistence for theme/language/sidebar/volume/mute/shuffle/repeat/lite/speed/wave/playlist/library/queue state without secrets.
- Playlist delete confirmation plus undo snapshot.
- Compact in-window miniplayer and command palette.
- Playback rate control at 0.75/1.0/1.25/1.5 using explicit linear PCM rate conversion; UI states honestly that pitch changes and this is not time-stretch DSP.
- Lite mode now materially reduces flame mesh density; crossfade is no longer a fake toggle and is labelled unsupported in the single-stream audio bridge.
- Kazakh/Uzbek shell/player core vocabulary with English fallback for untranslated long-form strings; matrix keeps this PARTIAL rather than claiming full localization.
- Provider contract validation is wired at startup for local/mock/gateway modes without network access.

## Remaining hard boundaries

- Live Music catalog/auth/playback remains BLOCKED without an official partner-approved Music API contract/entitlement; identity OAuth alone is not entitlement.
- Protected music/lyrics/artwork, DRM/region bypass, scraping and unofficial endpoints remain absent.
- True crossfade/equalizer/time-stretch DSP, media-key integration, updater, full KK/UZ translation and platform-native macOS/Windows validation are not claimed.


Refreshed exact final counts: 122 messages, 43 `on_click` sites, 3 right-click sites, 2 drag sites, 18 button boxes, 9 fields, 32 draw functions, 47 key bindings, 52 tests.
