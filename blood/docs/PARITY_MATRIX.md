# Feature and control parity matrix

Audit date: 2026-12-29. Main baseline: `3d5abdc075c45dccc1349c5a7cb4a020f6b8467c`.
Scope is the Blood implementation in `blood/`; Rust source was read-only.

Status meanings:

- **PASS**: implemented and physically exercised in the deterministic synthetic/local scope.
- **PARTIAL**: real subset exists, but a named part is missing or simplified.
- **BLOCKED**: cannot be implemented/validated without an external contract, platform, or working reference runtime.
- **UNSUPPORTED**: intentionally absent; the UI must not fake it.

Primary physical evidence is `docs/evidence/live-parity-20261229/after/targeted-next/final/interaction-audit/interaction-audit/inventory.json`:
**220 checks — 218 PASS, 0 FAIL, 1 BLOCKED, 1 PARTIAL** on exact final binary sha256 `178d541f443d335027a6eb28aafd5d5e4b0abd899e15b266aef99e38763de9d1`. Every row has before/after native-window evidence. The checkpoint-era audit (216 rows) is preserved at `after/runtime-final7/interaction-audit/inventory-corrected.json`.

| # | Feature / flow | Final Blood state | Status / evidence |
|---:|---|---|---|
| 1 | Native shell, sidebar and navigation | Home/Wave/For-you/Books/Collection nav, responsive 204px/72px sidebar, pins, account row, back/forward model, Ctrl+B, Ctrl+1…6, dark/light geometry | **PASS** — shell/sidebar/keyboard/responsive audit rows pass at 600×520, 1024×640, 1024×800, 1280×800, 1440×900 |
| 2 | Home and Wave | Procedural flame scenes, Home tabs, Wave play/customize overlay, footer | **PASS functional / PARTIAL visual** — flame is static mesh, not Rust's animated structured aura |
| 3 | Library/Collection | 8 tabs, responsive header, overview cards, liked hero, tracks/playlists/albums/artists/podcasts/history/statistics, filter, sort, create playlist, pagination | **PASS** — 20 library physical rows plus unit/model coverage |
| 4 | Playlist detail | Play/shuffle/like/pin/more, rename/description/cover/privacy, add-current, delete confirmation+undo, row play/like/remove/reorder, filter, foreign read-only enforcement | **PASS** — 27 playlist-detail physical rows; single-playlist delete protection and read-only guards tested |
| 5 | Artist/album detail | Synthetic artist/album headers, rows, play/shuffle/like/pin/more notices, detail navigation | **PASS** — artist-detail and album-detail physical rows pass |
| 6 | Search | Suggestions, 550ms debounce, stale-generation guard, results/empty/error/retry, filters, keyboard/mouse, clear, long strings | **PASS** — fixture suggestions work; music.yandex link paste parses offline and resolves deterministically against the synthetic catalog with honest errors for malformed input |
| 7 | Queue | Current/upcoming rows, jump, remove, clear, move up/down, drag reorder, like, context menu, queue page and embedded queue | **PASS** — queue physical rows pass; drag verifier checks the actual adjacent swap |
| 8 | Playback transport | Play/pause/next/previous, seek bar/±15s, volume/mute, shuffle/repeat off/all/one, queue advancement, restart state | **PASS synthetic** — validated through PCM/null-sink and physical controls; no protected audio |
| 9 | Playback speed | 0.75/1.0/1.25/1.5 persisted control with explicit linear PCM conversion | **PARTIAL** — audible pitch changes; not time-stretch DSP and UI says so |
| 10 | Crossfade/equalizer/DSP | **IMPLEMENTED 2026-12-30** — 3-band RBJ biquad chain + preamp + piecewise soft limiter (bit-exact bypass when flat, 5 presets); crossfade is sample-exact tail-into-head premixing for the single-stream bridge (4/6/8/12s/off), anti-clip guard and click diagnostics; deterministic offline tests in tests/dsp_tests.blood (10/10) |
| 11 | Context menus | Track, queue-row, playlist-row/playlist/artist menus with play/next/add/like/remove/reorder/export/import actions where valid | **PASS** — real `on_right_click` sites physically exercised |
| 12 | Mouse drag reorder | Playlist and queue rows use real `on_drag`; keyboard/chevron alternatives remain | **PASS** — physical drag evidence and unit coverage |
| 13 | Playlist export/import | JSON/CSV/TXT export; JSON roundtrip import in user-controlled state directory | **PASS local fixture** — regular-file/symlink checks and atomic writes; no backend/cloud mutation |
| 14 | Local audio import | Explicit `import.wav` handoff, WAV validation, 32MiB cap, generated `state:local-import-N.wav` names, duplicate/unknown-track filtering | **PASS synthetic local** — physical valid-import and malicious-input matrix rows pass |
| 15 | Startup persistence | Theme/language/sidebar/volume/mute/shuffle/repeat/lite/speed/wave/playlist/library/queue state restored atomically; no secrets | **PASS** — restart persistence physical rows; corrupt/non-regular state visibly rejected |
| 16 | Miniplayer and command palette | Compact in-window miniplayer; Ctrl+K palette works even while search field is focused; Unicode-insensitive filtering | **PASS** — physical keyboard evidence and regression tests |
| 17 | Settings/about/appearance | Theme, language, lite, hotkeys, advanced, sidebar, provider status, real About/license/provider panel | **PASS** — settings physical rows pass |
| 18 | Localization | RU/EN complete core shell; KK/UZ core shell/player vocabulary with English fallback | **PARTIAL** — four-language cycle physically visible, but KK/UZ are not full translations |
| 19 | Responsive/high-DPI behavior | 600×520 compact rail, 1024×640/1024×800/1280/1440 layouts, resize messages; no fractional-scale native display available | **PASS tested sizes / BLOCKED true HiDPI** — Xvfb scale=1 only |
| 20 | Accessibility/focus/modal behavior | Labels/roles on controls, keyboard activation, modal input blocking, Escape/back behavior, contrast tests | **PARTIAL** — meaningful subset verified; no full AccessKit/AT-SPI platform audit |
| 21 | Deterministic error states | 401/403/429/451/timeout/offline/error loading, terminal and recovery states | **PASS** — `targeted-next/final/error-matrix` 7/7 on exact final hash |
| 22 | Import/path/input/corruption security | Invalid/oversized/directory/symlink WAV and invalid/symlink playlist JSON rejected without writes; bounded text inputs prevent unbounded state/navigation copies | **PASS** — `targeted-next/final/security-matrix` 6/6 on exact final hash |
| 23 | Mock auth/device-flow UX | Pending/approve/deny/expire/retry/invalid scope/refresh failure/logout/close/Escape, explicit non-real `MOCK-482913` | **PASS local mock** — 16 physical auth rows pass |
| 24 | Real Yandex identity authorization | Official device-flow contract documented; transport intentionally disabled in this build | **BLOCKED** — no owner-registered client/approved minimal identity scope in this synthetic build; identity alone is not Music entitlement |
| 25 | Live Yandex Music catalog/playback/lyrics/artwork | No unofficial endpoint replay, scraping, DRM/region bypass or protected content | **BLOCKED** — no partner-approved Music API contract/entitlement |
| 26 | Real-account writes | Likes/library/playlists/history/account writes against real account | **BLOCKED/not implemented** — all mutations are isolated local fixture state |
| 27 | Media keys/system playback integration | Linux desktop media-key bridge | **UNSUPPORTED** — not provided by current Blood Linux shell/app layer |
| 28 | Large-list behavior | True continuous virtual scrolling through native `ui.VList` for library Tracks and search results: only the realized window is materialized at 1k/10k/50k rows, stable anchor across filter/like-count rebuilds and resizes, wheel plus keyboard selection (arrows/PageUp/PageDown/Home/End/Shift+Enter); queue/artist/album rows remain bounded lists | **PASS for Tracks+Search** — 7/7 physical virtualization checks and unit invariants at 50k rows; search keeps exact counts/result order |
| 29 | Visual parity to Rust reference | Prior authorized synthetic reference screenshots compared side-by-side; contact sheets in visual evidence | **PARTIAL/BLOCKED fresh comparison** — release v1.0.3 renders blank on this host, so no fresh pixel-parity score is claimed |
| 30 | Official original visual parity | Official desktop/web reference | **BLOCKED** — official client in this environment showed unauthenticated regional unavailability; no playback or protected content accessed |
| 31 | Performance | Interleaved baseline/final Blood benchmark, corrected search pass, 15-minute soak, raw JSON/CSV | **PASS measured Blood-only / BLOCKED Rust runtime comparison** — see `BENCHMARKS.md`; blank Rust window is never converted into fake numbers |
| 32 | Linux package | tar.gz with binary, patched wgpu library, fixtures, fonts, licenses, docs, SBOM and SHA256SUMS | **PASS after package smoke** — exact archive/hash in `BENCHMARKS.md` and package evidence |
| 33 | Tests/static checks | `blood check --frozen --all-errors`, lint advice-only, 69/69 tests (incl. cyrillic lower/clip regression tests) | **PASS** — final logs in evidence |
| 34 | macOS ARM64 | Source-separated AudioQueue bridge and scripts | **BLOCKED** — no authorized macOS runner in this session; not compiled or claimed |
| 35 | Windows | No supported Blood Windows application host for this client | **UNSUPPORTED/BLOCKED** |

## Non-pass physical audit rows

| Audit row | Status | Reason |
|---|---|---|
| 208 — player lyrics control | **PASS local fixture** | User-authored synthetic text in `fixtures/lyrics/<id>.txt`; scrollable overlay physically verified (`docs/evidence/dsp-20261230/lyrics-overlay-verified.png`); no lyrics service exists and the UI says so |
| 213 — search suggestions/import link | **PASS local parser** | `parse_music_link` handles /album, /album/../track, /artist, /users/../playlists offline-deterministically with malformed-input rejection; resolution maps onto the synthetic catalog only — real catalog resolution stays BLOCKED (no official API) |

## Deliberately absent rather than fake

Live streaming/catalog, protected lyrics/artwork/audio, credential extraction, account writes,
DRM/region bypass, updater installation, true equalizer/crossfade/time-stretch DSP, media keys,
full KK/UZ translation, macOS/Windows validation. These
remain explicit blockers or unsupported items; the UI exposes honest disabled/error states where
a user can reach them.
