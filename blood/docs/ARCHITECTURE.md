# Architecture and approved boundary

## Scope

`blood/` is an **experimental, local-only YandexMusic-themed prototype** written in original
Blood using Blood's native desktop UI toolkit. It is not connected to Yandex Music: there is no
HTTP client code, OAuth, token store, cookie jar, account state, catalog API, stream resolver,
DRM handling, download code, or third-party media. All UI data comes from
`fixtures/library.json`; all audio is generated synthetic test tones/silence.

## Bloodify architecture studied

Bloodify (`awesamarth/bloodify` @ `033a371`) is a macOS-only Spotify player built with Blood UI:

- `app/bloodify/state.blood` holds one UI `State` and a flat `Msg` enum.
- `on.blood` is the pure-ish update function (`on(mut s, msg, mut cmds)`), changing only state
  and leaving external work as asks/orders for other threads.
- `draw/*.blood` composes sidebar, main page, right panel, transport bar and overlays with
  `ui.View`; `draw/window.blood` registers keyboard shortcuts with `v.key`.
- `main.blood` owns channels and loop orchestration; `mac/bloodify.m` + `mac/mac.blood` bridge
  only macOS services (AppKit, MediaPlayer, Metal, CoreAudio, Keychain-related flows). The
  `sound.Mac` package is CoreAudio/AudioToolbox-only, so its audible output cannot be reused on
  Linux.
- `pretend/` provides synthetic fixtures and headless `ui.Scene`/`ui.FakeShell` tests plus a
  screenshot harness.

Adopted pattern: single UI state + pure update + declarative native UI + native bridge for the
platform audio sink only. Not adopted: Spotify/librespot/soloist, Keychain, SF Symbols, macOS
menus/media keys, Metal visualizer, Swift/ObjC app kit, or any Bloodify assets/fonts.

## This prototype

| File | Role |
|---|---|
| `src/model.blood` | Fixture schema, synthetic sample fixture, `State`/`Msg`, search phase machine (idle/loading/empty/error/results with 600 ms simulated delay and stale-generation guard), queue operations, transport state, orders, pure `on` update |
| `src/draw.blood` | Native Blood UI: app stack, sidebar/library/playlist/search/queue pages, transport bar, sliders, dark/light palette, help overlay, keyboard bindings |
| `src/audio.blood` | Pure-Blood RIFF/WAVE decoder for 16-bit mono/stereo fixture PCM; extern service declaration for the small C audio sink; error text helper |
| `src/audio_linux.c` | Minimal Linux native bridge: copies decoded PCM, writes interleaved S16LE through ALSA `default` in a pthread, supports play/pause/resume/seek/volume/status/end/error |
| `src/theme.blood` | Semantic dark/light palette tokens and contrast regression helpers |
| `src/main.blood` | Loads fixture JSON, drains orders, executes audio bridge, polls playback status, keeps window theme in sync |
| `fixtures/` | Generated synthetic 48 kHz stereo 16-bit WAV tones/silence + synthetic `library.json` |
| `tests/` | 21 tests: model/WAV/palette unit and seeded property tests, plus `ui.Scene` + `FakeShell` interaction tests |

Data flow:

1. Main loads `fixtures/library.json` (or `BLOOD_MUSIC_FIXTURE_DIR/library.json`) and seeds
   `State` with the synthetic playlists/queue.
2. `ui.app.Runner` drives `draw` and pure `on`. User actions update state immediately and append
   `Order` values (`Play`, `Pause`, `Resume`, `Stop`, `Seek`, `Volume`) to `State.orders`.
3. Main drains orders after the UI turn: it reads the selected WAV from `fixtures/`, decodes it
   in pure Blood, and passes the stereo f32 PCM to `AudioSys.start`. C copies the PCM and writes
   S16LE through ALSA `default` (in the test VM, routed by the ALSA PulseAudio plugin to a
   PulseAudio null sink with a monitor reader attached so the virtual sink consumes real time).
4. While `.Playing`, a 500 ms shell timer wakes the loop; main polls `AudioSys.status`, updates
   position/end/error, and invalidates the UI only when state changed. Idle and paused states
   have no periodic timer, avoiding needless software-Vulkan redraws.
5. When the bridge reaches end-of-track, main invokes pure `.AudioEnded`, which advances the
   queue or stops after the last track.

## Approved integration boundary

Allowed and actually used:

- Local read-only access to synthetic JSON/WAV fixtures inside the repository.
- Blood's native `ui`/`ui.app` packages (pinned v0.0.26) for windowing, layout, controls,
  text, accessibility metadata, keyboard and rendering.
- Native audio output through the small `audio_linux.c` ALSA bridge (PulseAudio/ALSA `default`)
  using decoded non-musical synthetic fixture PCM only.
- Native tests via `ui.Scene` + `ui.FakeShell` and real X11/Xvfb interaction/screenshot checks.

Explicitly out of scope and absent:

- Real Yandex Music login/OAuth/device flow, customer cookies, tokens, account data.
- Yandex catalog/search/API calls, streaming URL resolution, CDN requests, reverse engineering,
  DRM/bypass, geo evasion, scraping, or downloading music.
- Protected tracks, lyrics, cover art, logos, or brand artwork. The UI uses plain text and a
  generated `SYN` placeholder.
- Background services, global installs, credentials, or network daemons.

## macOS ARM64 feasibility assessment

- Blood upstream lists `macos-arm64` (`aarch64-apple-darwin`, macOS 15+ floor) as a tested
  release target, and Blood's `ui` package has a native `mac` backend (AppKit/Metal) in
  `pkg/ui/package.blood`. So a macOS Blood UI build is plausible on a real macOS host with
  Xcode Command Line Tools 16.3+ and Blood 0.0.26 macOS arm64.
- **Blocked on this Sweden Linux host**: there is no macOS SDK/framework linker, no Darwin
  `ld`/codesign, and an ARM64 Mach-O cannot be executed here. Blood's macOS link path is gated
  to a macOS host. No macOS build/widget/link/run claim is made.
- Permitted macOS bridges for a future port would be the same narrow shape used here:
  Blood UI's built-in AppKit/Metal host (no custom window bridge needed), plus a small
  CoreAudio/AudioQueue or AudioToolbox C/Objective-C file replacing `audio_linux.c` for local
  PCM output. No Keychain/Spotify/Yandex bridges are needed for this synthetic scope. That file
  was not written/tested here and is explicitly unverified.
- Platform limits: the tested Linux path requires x86_64 glibc, Clang 19+ (host: 21.1.8),
  Mesa Vulkan lavapipe or another Vulkan driver, `wgpu-native` v29, Wayland/XCB/xkbcommon/
  FreeType/HarfBuzz/Fontconfig dev libs, and ALSA `libasound` plus a working default output
  (host: PulseAudio 17.0 null sink). No Windows or macOS artifacts were produced.

## Known limitations

- Search is a local substring filter over synthetic metadata, not full-text or server search;
  its 600 ms loading state and `error`/`fail` query error hook are deterministic local UI-state
  mechanisms.
- No playlist editing, likes, lyrics, visualizer, equalizer, crossfade, broadcast media keys,
  tray, updater, deep links, or real catalog features.
- Theme choice is in-memory per run (no settings persistence).
- The UI is a single 1280x820-oriented layout with a 980x640 minimum; no mobile/compact rail.
- Software Vulkan redraw is expensive on this VM (playing CPU ~18% of one core while position
  updates twice a second); this is a full-window llvmpipe cost, not a hardware-GPU measurement.
- Paused audio parks the writer thread and produces silence in monitor capture, but does not
  cork the underlying ALSA/Pulse stream.
