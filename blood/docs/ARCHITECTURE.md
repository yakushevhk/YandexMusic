# Architecture and approved boundary

## Scope

`blood/` is an experimental **local-only** YandexMusic-themed native desktop player written in
original Blood 0.0.26 (`ui` toolkit). It is not connected to Yandex Music: there is no HTTP
client, live OAuth transport, token store, cookie jar, real account state, catalog API, stream
resolver, DRM, download code, or third-party media. UI data comes from `fixtures/library.json`
and a tiny deterministic loopback fixture server used only by the evidence harness for Rust
parity. Audio is generated synthetic non-musical tones/silence. `src/auth.blood` implements a
documented **mock** device-flow state machine and config validator with no network or secrets;
see `docs/INTEGRATION.md`.

## File map

| File | Role |
|---|---|
| `src/model.blood` | Fixture schema, `State`/`Msg`, synthetic fixture state, search phase machine (550ms debounce, stale-generation guard), queue/transport/history/like/shuffle/repeat, playlist/artist/album detail navigation and local mock playlist mutations (rename/description/cover/private/pin/like/add-current/delete/create), artist like/pin/more notices, provider/auth fields, pure `on` update |
| `src/auth.blood` | Mock Yandex ID device-flow states (pending/authorized/denied/expired/invalid_scope/refresh/refresh_failed/logged_out/live_blocked), minimal-scope live prerequisite validator; no network, no token fields/logging |
| `src/provider.blood` | Provider boundary: local fixture + deterministic mock adapters; shape validation only for a hypothetical owner-authorized gateway (no network calls, no credential storage) |
| `src/theme.blood` | Dark/light palette tokens mirroring Rust colors + contrast helpers/tests |
| `src/icons.blood` | Clean-room canvas vector icons (derived from this repo's own SVG paths) + deterministic procedural cover placeholders + legacy flame helper |
| `src/draw.blood` | Declarative Blood `ui.View` screens: shell/sidebar, Home, Wave, Library tabs/overview/tracks/details, Search, Settings, Chart, Stations, Books & Podcasts, Playlist/Artist/Album detail, Now Playing/Queue, player strip, auth/help/wave overlays, responsive sizes, accessibility labels, keyboard bindings, 16×16 Gouraud flame mesh via `View.tris` |
| `src/audio.blood` | Pure-Blood RIFF/WAVE decoder for 16-bit mono/stereo fixture PCM; `ym_audio_*` FFI declarations |
| `src/audio_linux.c` | Linux native audio sink: interleaved S16LE through ALSA `default` in a pthread, play/pause/resume/seek/volume/status/end/error |
| `src/audio_macos.c` | Native macOS AudioQueue bridge with the same `ym_audio_*` ABI (source only; not compiled/tested on Linux) |
| `src/main.blood` | Loads fixture, applies env preferences, owns runner/audio orders/status polling (1 s playback timer; 1 Hz progress invalidation), syncs window theme |
| `fonts/` | Bundled Inter Regular/Medium/SemiBold/Bold TTFs + `Inter-LICENSE.txt` + fontconfig template mapping sans-serif to Inter |
| `fixtures/` | Deterministic 7-item synthetic library (`library.json`, 8 kHz mono WAV tones/silence + book/episode fixtures) |
| `scripts/` | Fixture generator, reproducible build/test/package/run scripts, follow-up evidence harness (`evidence_followup.py`, `dummy_compositor.c`), real X11 interaction audit (`interaction_audit.py` + static `audit_layout_rects.txt`), earlier single-app harness (`evidence_linux.py`) |
| `tests/` | 29 tests: model/queue/search/provider/auth/palette/WAV/fixture + headless `ui.Scene` interaction/render tests |

## Data and rendering flow

1. `main.blood` loads `fixtures/library.json` (or `BLOOD_MUSIC_FIXTURE_DIR/library.json`),
   applies optional env preferences (`BLOOD_MUSIC_THEME`, `BLOOD_MUSIC_LANG`,
   `BLOOD_SEARCH_DEBOUNCE_MS`, provider/auth shape env), and starts `ui.app.Runner`.
2. `draw(mut v, s)` renders the current screen declaratively. Responsive breakpoints mirror the
   Rust reference: sidebar collapses under 768px, library header switches from stacked compact
   tabs (<1080px) to a single row with right-aligned tabs (≥1080px), two-column previews start
   at 1120px. Static canvases for icons/covers are memoized; the Home/Wave flame is a fixed-size
   16×16 `View.tris` Gouraud mesh (512 triangles, fixed stack arrays, no per-frame heap allocs)
   because Blood's canvas box caps at 128 triangles.
3. `on(mut s, move m, mut cmds)` is the pure update; user actions change state immediately and
   append `Order`s (`Play`, `Pause`, `Resume`, `Stop`, `Seek`, `Volume`) or `ui.Cmds` timers.
   Overlays (auth/help/wave settings) and typing focus gate global shortcuts so hidden controls
   are not activated behind modals.
4. Main drains orders: reads the selected synthetic WAV, decodes it in pure Blood, and passes
   interleaved f32 PCM to `AudioSys.start`. `audio_linux.c` copies the PCM and writes S16LE via
   ALSA `default`; on the test VM the ALSA Pulse plugin routes to a private PulseAudio null sink
   with an active `parec` monitor so the sink consumes in real time.
5. While playing, a 1000ms shell timer wakes the loop; `poll_audio` reads `ym_audio_status`,
   updates exact position/end/error, and invalidates the UI only when the displayed second
   advances (or on end/error/input, which redraw immediately). Idle and paused states have no
   periodic timer — idle CPU is ~0%.
6. End-of-track triggers `.AudioEnded`, which advances the queue (or stops) through the same
   pure update path.

## Lean-architecture choices

- One state struct + flat message enum + pure update + declarative draw, no dependency on the
  Rust codebase; only pinned upstream Blood v0.0.26 first-party packages (`package.lock`).
- Fixed-capacity arrays for flame mesh, no animation timers when idle/paused, 1 Hz displayed
  progress invalidation (1 s playback poll timer) and no network/telemetry code paths.
- Transparent root/clear changes avoid redundant full-window clears per frame; the measured
  playback profile is in `docs/BENCHMARKS.md` (full-window software-Vulkan rasterization on
  lavapipe remains the dominant playback CPU cost and is documented as a residual regression vs
  Rust, not hidden by lowering quality/resolution or disabling features).
- Tight accessible tree: interactive rows/buttons expose labels and keyboard activation;
  overlay backdrops are input-blocking modals; typing in the search field suppresses plain
  letter shortcuts.

## Approved integration boundary

- Enabled: local synthetic fixture and deterministic mock providers; mock auth device-flow
  state machine with explicit non-real code `MOCK-482913` / `mock://device`.
- Documented but transport-disabled: official Yandex ID device-flow endpoints
  (`https://oauth.yandex.ru/device/code`, `https://oauth.yandex.ru/token`,
  `https://oauth.yandex.ru/device`) with minimal identity scopes only; live identity still
  requires owner-registered app + explicit approval, and this build never makes the request or
  stores/prints credentials.
- Shape validation only: `AuthorizedGateway` validates `BLOOD_MUSIC_GATEWAY_URL` (https),
  presence of `BLOOD_MUSIC_TOKEN` and explicit `BLOOD_MUSIC_ENTITLEMENT=authorized`, then
  reports "no verified public endpoint adapter in this build" and never makes network calls.
- Not present: any live Yandex Music API endpoint implementation, token persistence, scraping,
  signature/DRM bypass, protected media fetch, or credentials. Live music provider is BLOCKED
  without a published partner-approved API contract and entitlement; see
  `docs/INTEGRATION.md`.
- Platform audio bridge is the only native FFI surface (`ym_audio_*`), Linux ALSA implemented;
  macOS AudioQueue source is kept behind the same ABI and package target (unbuilt here).
