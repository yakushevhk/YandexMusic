# Compatibility and feature-parity matrix

Reference Rust client: `/GitHub/YandexMusic-blood-lab` @
`3d1bf99a0bf937ef8fe3f4c7909e4a5da4a53c25` (`src/app.rs` 35,491 lines; all `src/*.rs` 45,862
lines). Blood target: this minimal local synthetic prototype only. This is **not** service
parity with Yandex Music or with the full Rust client.

Status legend: **PASS** = implemented and proven for target scope by test/evidence; **PARTIAL**
= subset or platform limitation; **BLOCKED** = not testable on this host; **UNSUPPORTED** =
intentionally out of scope; **N/A** = comparison unavailable.

| # | Feature | Rust reference (`3d1bf99`) | Blood target scope | Status / evidence |
|---|---|---|---|---|
| 1 | Native UI shell / sidebar navigation | PASS: GPUI sidebar, 5 nav keys, expanded 204px/rail 72px, back/forward, pins (`src/app.rs:21877+`, `2483-2513`) | Blood `ui` native window, sidebar with Search/Library/Playlist/Queue + 3 synthetic playlists; no collapse rail/back-forward | **PASS** for minimal nav; **PARTIAL** vs full sidebar (no rail/pins/account). Interaction tests + screenshots 01/03/05/12 |
| 2 | Library view | PASS: media library tabs/details, virtualization, covers (`src/app.rs:28000+`) | Synthetic playlist cards + 5-track list from local JSON | **PASS** minimal; **PARTIAL** vs full library tabs/detail |
| 3 | Search states: loading / empty / error / results / idle | PASS: 550ms debounce, generation guard, suggestions/filters, explicit empty phase, error retry (`src/app.rs:8279-8296,8588-8665,13285-13378,24108-24360`) | Local substring search over synthetic catalog; 600ms loading timer; stale generation guard; idle/loading/results/empty/error + retry/clear; deterministic `error` query hook; no suggestions/filters/network | **PASS** for target states (model + UI tests, screenshots 05-10) |
| 4 | Queue | PASS: ordered queue, current/upcoming, reorder/selection/shuffle/repeat, page/panel (`src/app.rs:2757-2775,15530-15630,30114-30290`) | Queue model (seed from playlist, play/jump/add/remove/clear, previous/next, auto-advance stop at end), queue page with current card, empty state; no drag reorder/shuffle/repeat | **PASS** minimal queue; **PARTIAL** vs full queue. Seeded property tests + UI tests + screenshots 12/13 |
| 5 | Transport controls (play/pause/prev/next/seek/volume/mute) | PASS: 80px player bar, seek/volume sliders, mute, loading, keyboard (`src/app.rs:15793-15947,31987-32900,33435-33463`) | Transport bar with Play/Pause, Prev, Next, seek slider (ratio), volume slider, Mute, track title/state/duration; no speed/EQ/crossfade/lyrics | **PASS** minimal controls; **PARTIAL** vs full transport. Interaction tests; real playback manifest `audio-manifest.json` |
| 6 | Playlist / track rows | PASS: detail header, Play All, filter, editable rows, covers (`src/app.rs:20700-21540,27901-29590`) | 3 synthetic playlists (5 tracks, 2 tracks, empty); header, Play All, track rows with synthetic tone metadata/duration/placeholder; empty playlist state; play row/Play All/Add to Queue | **PASS** minimal playlist; **PARTIAL** vs editable/full detail. UI tests + screenshots 03/04/14/15 |
| 7 | Dark / light theme | PASS: semantic token functions + persisted/system toggle, light/dark screenshots (`src/app.rs:315-500,8359-8421`) | 16 semantic palette tokens, checked WCAG contrast in tests, toggle button + keyboard `T`, live window theme update; in-memory only (no persistence) | **PASS** toggle/contrast/screenshots; **PARTIAL** (no settings persistence). Tests + screenshots 01/02/03/04/10/13/14 |
| 8 | Keyboard shortcuts | PASS: broad Cmd/Ctrl + plain shortcut set, typing/focus/overlay guards (`src/app.rs:33740-33805,15649-15797`) | Space, ←/→ seek 5s, ↑/↓ volume, N/P next/prev, `/` or Ctrl+F search, 1-4 pages, T theme, M mute, Q queue, ?/Esc help, Ctrl+Q quit; typing guard verified; help overlay | **PASS** minimal set. UI interaction tests + screenshot 11 |
| 9 | Real local synthetic WAV playback | PASS in Rust on Linux via rodio/CPAL and synthetic WAV fixtures (`src/app.rs:7799-7848`, `src/player.rs:978-1019`) | Pure-Blood WAV decode + ALSA/Pulse C bridge; real playback of generated 48kHz stereo 440Hz tone; pause silence; position advances/freezes; auto-advance; error phase on output failure | **PASS** on Linux test platform via PulseAudio null sink + monitor reader; **BLOCKED** on macOS/untested physical hardware. `audio-manifest.json`, `audio/capture-playing-synthetic-tone-alpha.wav` |
| 10 | Error / empty / loading states | PASS: global error, skeleton rows, empty states, retry (`src/app.rs:5200-5307,5719-5750,24223-24279`) | Search loading skeleton/spinner, search empty, search error+retry, empty queue, empty playlist, playback error banner/status, fixture error banner | **PASS** target states. Tests + screenshots 06/08/09/10/13/14; `AudioFailed` test |
| 11 | Real Yandex catalog/search/metadata | PASS in Rust via OAuth/API (`src/api.rs`, docs) | None | **UNSUPPORTED** intentionally; no network code, no tokens/cookies |
| 12 | Yandex auth/OAuth/customer cookies | PASS in Rust device flow/local token store | None | **UNSUPPORTED** intentionally |
| 13 | Protected streaming / downloads / DRM / reverse engineering | Intentionally unsupported in Rust for downloads; service streaming read-only | None | **UNSUPPORTED**; synthetic local WAV only |
| 14 | Protected artwork/lyrics/brand assets | Rust has its own brand assets; lyrics service path | Plain text + generated `SYN` placeholder; no art/lyrics/logos | **PASS** clean-room synthetic evidence |
| 15 | macOS ARM64 native build/run | Rust macOS features exist but not verified here | Blood `ui` supports `macos-arm64` upstream; audio bridge is Linux-only; no macOS link/test on this host | **BLOCKED** on Sweden Linux (no SDK/Mach-O linker/arm64 runtime); future bridge plan documented, not claimed |
| 16 | Bloodify architecture reuse | N/A | State/on/draw separation and native audio bridge pattern adopted; no Bloodify source/assets copied | **PASS** architectural study; license/revision pinned in `docs/UPSTREAM.md` |

## Size / dependency / platform snapshot

- Blood application source: 1,665 lines across `src/*.blood` + 292 lines C bridge = 1,957 lines;
  tests 515 lines; scripts 983 lines; total source/test/scripts ~3,455
  lines (see `wc -l`; exact counts in evidence report).
- Locked Blood dependencies: 11 first-party packages from upstream Blood v0.0.26 (`package.lock`);
  no third-party Blood packages and no Rust crates are fetched by this subproject.
- Release ELF binary: 1,653,416 bytes, SHA-256
  `59f245289b5d818b59fc0985f2571ed5f532a7de92b032bc7f7d6185d5c1c23a` (measured after final
  build; package size includes separate `libwgpu_native.so`, fixtures, docs, licenses).
- Runtime platform limit: Linux x86_64 only for the audio bridge; requires `wgpu-native` v29
  shared library and ALSA/PulseAudio default output. macOS ARM64 is unbuilt/unverified here.
- Benchmark Rust comparison: **N/A** — no existing comparable `yandexfast` binary was present on
  the host; only Blood raw samples are reported. No speedup multiplier is claimed. Reference
  Rust docs numbers are from different dates/environments and are not mixed into this run.
