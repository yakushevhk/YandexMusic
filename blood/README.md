# YandexMusic — Blood local synthetic player (follow-up 0.2.0)

Experimental **local-only** native desktop player written in original **Blood 0.0.26**
(`ui` toolkit) under `blood/` only. It is a clean-room visual/functional parity prototype
against the Rust reference client at commit `3d1bf99a0bf937ef8fe3f4c7909e4a5da4a53c25`, while
keeping a deliberately lean Blood architecture.

> **Boundary:** no live Yandex network/API requests, no live OAuth/login, no cookies,
> streaming/downloading/DRM/reverse engineering, no protected tracks/lyrics/artwork/logos, no
> real account data or credentials. Authorization is a local **mock** device-flow overlay using
> the explicit non-real code `MOCK-482913` / `mock://device`; official Yandex ID device-flow
> documentation is referenced only for a future owner-registered app (identity only, minimal
> identity scopes), and live music provider/API remains honestly BLOCKED. Everything shown and
> played comes from generated synthetic non-musical WAV tones/silence and synthetic metadata in
> `fixtures/`. The bundled brand marks are the repository's own clean-room SVG-derived vector
> shapes and the OFL Inter font files copied from the repo.

## What is implemented

- Native Blood UI shell matching the Rust reference geometry/palette/typography: 20px outer
  shadow frame, 36px title bar, 204px/72px sidebar, 80px player + rounded panels, Inter Regular/
  Medium/SemiBold/Bold from bundled TTFs (SIL OFL), 36-point star brand mark.
- Screens: **Home** (procedural 16×16 smooth flame mesh, Synthetic Home/Тренды tabs, legal
  footer), **Wave** (full-panel flame scene + customize overlay), **Collection/Library**
  (Overview/Tracks/Playlists/Albums/Artists/Podcasts/History/Statistics tabs, compact/wide
  responsive header, filter/sort row, cards sized like Rust, liked hero, two-column preview at
  ≥1120px, paginated list for large fixtures), **Search** (idle/loading/results/empty/error +
  retry, 550ms debounce, filters, stale-generation guard), **Settings**, **Chart**,
  **Stations** (Moods & genres cards), **Books & Podcasts** (`Synthetic Books`
  continue-listening + collection cards + footer), **Playlist / Artist / Album detail**,
  **Now Playing + Queue**, **Paused**, **Account/auth mock overlay**, **Assistant/help overlay**,
  **Wave settings overlay**, **dark and light themes**.
- Functional flows: queue/playback state machine, liked collection, playlist play-all/rows,
  playlist/artist/album navigation, search with query/filter, transport (play/pause/prev/next/
  seek/volume/mute), shuffle/repeat/cycle, like/dislike, history, theme/language toggles,
  keyboard + mouse + accessibility labels/roles, focus/typing guard, overlay blocking.
- Local playlist/artist controls (in-memory synthetic state, no backend): rename with empty-name
  error, description apply, cover path validation, private/pin/like toggles, add-current with
  duplicate error, delete protected for single playlist, export shows visible BLOCKED error,
  Create playlist creates an empty synthetic playlist, artist Like/Pin/More mock toggles/notices,
  Books & Podcasts cards start synthetic playback. Visual-only/Noop or blocked controls are not
  hidden: see the real-click interaction audit inventory below.
- Real local playback: pure-Blood WAV decoder writes decoded synthetic tones to ALSA/PulseAudio
  through `src/audio_linux.c`; verified through a PulseAudio null-sink monitor capture (440 Hz
  tone playing, silence paused). The playback loop polls end/error at 1 s while progress UI is
  invalidated only when the displayed second advances (1 Hz) to keep redraw/CPU lean; input
  still redraws immediately. See `docs/BENCHMARKS.md` for profile-driven before/after results,
  wins and remaining software-renderer cost.
- Authorization boundary: `src/auth.blood` implements the local mock Yandex ID device-flow
  states (SignedOut/LoggedOut/DevicePending/Authorized/Refreshing/RefreshFailed/Expired/Denied/
  InvalidScope/LiveBlocked) in an account modal, plus a minimal-identity-scope prerequisite
  validator. No network request, no real activation code, no token/secret fields or logging.
  Official device-flow endpoints (documented in `docs/INTEGRATION.md`) do NOT grant Yandex
  Music API access; live provider remains blocked without a verified partner-approved API
  contract and owner entitlement. No secrets are requested; future live credentials would be
  stored only in OS keychain or isolated owner-approved secure storage.
- Provider boundary: local fixture + deterministic mock adapters are enabled. Gateway mode only
  validates configuration shape (`BLOOD_MUSIC_GATEWAY_URL` must be https,
  `BLOOD_MUSIC_TOKEN` present, `BLOOD_MUSIC_ENTITLEMENT=authorized`) and never performs network
  calls; see `docs/INTEGRATION.md`.
- macOS ARM64 separation: `src/audio_macos.c` implements the same `ym_audio_*` ABI with
  AudioQueue, `package.blood` has a target-specific `macos: Link` entry, and
  `scripts/build_macos_arm64.sh` / `scripts/package_macos_arm64.sh` are unexecuted/blocked
  Darwin entrypoints. Not compiled/tested on Linux; see `docs/MACOS_ARM64.md`.
- Tests: **29 passed, 0 failed** (`blood test --frozen`), `blood check --frozen --all-errors`
  passes; lint findings are recorded in evidence logs.

## Quick commands (Linux x86_64)

Prerequisites: Clang 19+, `unzip`, `curl`, Python 3 + Pillow for evidence, Xvfb/X11 tools
(`xdotool`, `openbox`, ImageMagick `import`), Mesa lavapipe Vulkan, PulseAudio/PipeWire, ALSA
runtime and the C headers for Blood `ui`.

```sh
cd blood

# 1) Download + SHA-256 verify pinned upstream Blood 0.0.26 and wgpu-native v29.0.1.1.
scripts/setup_toolchain.sh /tmp/opencode/toolchains

# 2) Check + lint + tests as unprivileged nobody in a private offline namespace.
BLOOD_TOOLCHAIN_DIR=/tmp/opencode/toolchains scripts/test_linux.sh

# 3) Release ELF build (flock, disk/memory guard, unprivileged private namespace).
BLOOD_TOOLCHAIN_DIR=/tmp/opencode/toolchains scripts/build_linux.sh \
  /var/tmp/opencode-blood-work/out-followup/yandexmusic-blood

# 4) Run (needs X11/Wayland + Vulkan; set VK_ICD_FILENAMES=lvp_icd.json on software-only hosts).
BLOOD_TOOLCHAIN_DIR=/tmp/opencode/toolchains scripts/run_linux.sh

# 5) Build the self-contained release archive (after docs freeze; hash recorded in evidence).
BLOOD_TOOLCHAIN_DIR=/tmp/opencode/toolchains scripts/package_linux.sh \
  /var/tmp/opencode-blood-work/package-followup/yandexmusic-blood-0.2.0-linux-x86_64.tar.gz
```

Synthetic fixtures are regenerated deterministically with:

```sh
python3 scripts/generate_fixtures.py            # blood/fixtures (7 items + playlist)
```

## Evidence harness (same-run Blood vs Rust + real interaction audit)

`scripts/evidence_followup.py` runs both apps in the same isolated X11 + PulseAudio sandbox
(private Xvfb 1600×1000 + openbox + minimal `_GTK_FRAME_EXTENTS` compositor selector, Mesa
lavapipe software Vulkan, private PulseAudio null sink with active monitor reader), on the same
synthetic fixture/covers and same interaction coordinates:

```sh
OUT=/var/tmp/opencode-owner-parity-20261229-0512/Blood-followup-1100-evidence

python3 scripts/evidence_followup.py screenshots --out "$OUT" --display :93
python3 scripts/evidence_followup.py compare     --out "$OUT" --display :93
python3 scripts/evidence_followup.py audio       --out "$OUT" --display :93
python3 scripts/evidence_followup.py bench       --out "$OUT" --display :93

# Real pointer/keyboard/menu/shortcut/theme/responsive/auth audit with screenshots:
python3 scripts/interaction_audit.py --out "$OUT" --display :93
```

`scripts/interaction_audit.py` drives the real native window via `xdotool` (actual clicks,
typing, shortcuts) and writes `interaction-audit/inventory.json` + `.csv` + per-step
screenshots with PASS/FAIL/BLOCKED. `scripts/audit_layout_rects.txt` is a static layout-rect
baseline for fixed shell controls; content-area coordinates were calibrated from real X11
screenshots because headless OutlineText metrics differ from rendered Inter. Genuine gaps are
reported as FAIL/BLOCKED rather than filtered out.

Final follow-up evidence (all raw JSON/CSV, 136 PNGs, 68 side-by-side/diff pairs, audio WAV/raw,
benchmark, profiling before/after, interaction inventory + screenshots, logs, report) is in
`/var/tmp/opencode-owner-parity-20261229-0512/Blood-followup-1100-evidence/`. Key result:
68 same-run screenshot pairs, mean RGB MAE **8.402/255**, median near-match
**92.49%** at per-channel tolerance 24 (dark mean 8.461, light mean 8.343), from the final
built binary. Real PulseAudio monitor audio passes for both apps (`audio-manifest.json`);
raw benchmark medians/p95 and perf before/after wins/regressions are in `docs/BENCHMARKS.md`
and `benchmark/raw.json`/`raw.csv`/`summary.json`. Real-click audit: **181 checks — 168 PASS,
8 FAIL, 5 BLOCKED** (genuine FAIL gaps: library filter/sort, playlist row drag/reorder/remove/
heart sub-icons, settings equalizer/about rows, queue remove/clear/reorder; BLOCKED: playlist
import/export-to-file, lyrics, search suggestions/import link; see evidence `REPORT.md` for the
full list and reasons).

## Keyboard (Blood app)

| Key | Action |
|---|---|
| Space / K | play / pause |
| Left / Right | seek −15 s / +15 s |
| Up / Down | volume ±0.08 |
| N / P | next / previous track |
| Ctrl+F or / | focus search |
| Ctrl+1…6 | Home / Wave / Collection / Chart / Settings / Stations |
| Q | open queue / Now Playing + queue (see note) |
| W | open Now Playing |
| M / S / R / T | mute / shuffle / repeat cycle / theme |
| F / D | like / dislike current track |
| Ctrl+B | toggle sidebar |
| ? or Shift+/ | help overlay |
| Esc | close overlay / leave detail/queue |
| Ctrl+Q | quit (Blood Linux shell reserved; not app-bound) |

Note: Blood's Linux shell intercepts `Ctrl+Q` as quit unconditionally (upstream shell
convention), while the Rust reference binds `ctrl-q` to the queue. Blood therefore opens the
queue with plain `Q` (and its player queue button); this platform-level shortcut deviation is
documented in `docs/PARITY_MATRIX.md`. Plain letter shortcuts are suppressed while a text field
is focused or an overlay (auth/help/wave settings) is open.

## Platforms and limits

- **Linux x86_64: verified** in the evidence sandbox (X11 Xvfb + openbox + Mesa lavapipe,
  PulseAudio null sink). Requires `libwgpu_native.so` (bundled in the archive) and ALSA/
  PulseAudio output. Physical audio hardware, real GPU and other compositors were not tested.
- **macOS ARM64: BLOCKED on this host.** Native AudioQueue bridge source + package target entry
  + unexecuted reproducible build/package scripts and validation checklist are provided, but
  not compiled/linked/run here (no macOS SDK/Mach-O linker/arm64 runtime). No macOS claim.
- **Windows/other: unsupported.**
- **Yandex service integration/auth: NOT ENABLED.** Only local synthetic fixture/mock providers
  and the explicit local mock device-flow overlay/config-shape validation are enabled; no live
  endpoint or network transport is verified or enabled. Live identity needs a registered owner
  app + minimal identity scopes + explicit approval; live music provider is blocked by missing
  partner-approved published API contract/entitlement. See `docs/INTEGRATION.md`.
- Visual parity is close but not pixel-identical: procedural flames differ from Rust's animated
  SVG aura (largest residual), title bar controls differ because this capture environment has no
  XDG desktop portal button-layout (Rust renders minimize/maximize/close, Blood renders the
  reference-style single close), and some text shaping/detail iconography/spacing differs
  slightly. See `docs/SCREEN_PARITY_MATRIX.md` for per-screen results and mismatches.

## Third-party licenses

Blood is MIT; wgpu-native is dual MIT/Apache-2.0; Inter fonts are SIL OFL 1.1 (license and
fontconfig template in `fonts/` and `LICENSES/`). Copies are in `LICENSES/` and summarized in
`THIRD_PARTY_NOTICES.md`.
