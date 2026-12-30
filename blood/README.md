# YandexMusic — Blood local synthetic player (0.3.0 implementation pass)

Experimental **local-only** native desktop player written in original **Blood 0.0.26**
(`ui` toolkit) under `blood/`. It is a clean-room functional/visual parity implementation
against the Rust reference client, while keeping a deliberately lean Blood architecture.

> **Boundary:** no live Yandex network/API requests, no live OAuth/login, no cookies,
> streaming/downloading/DRM/reverse engineering, no protected tracks/lyrics/artwork/logos, no
> real account data or credentials. Authorization is a local **mock** device-flow overlay using
> the explicit non-real code `MOCK-482913` / `mock://device`; official Yandex ID device-flow
> documentation is referenced only for a future owner-registered app (identity only, minimal
> identity scopes), and live music provider/API remains honestly BLOCKED. Everything shown and
> played comes from generated synthetic non-musical WAV tones/silence and synthetic metadata in
> `fixtures/`. The bundled brand marks are the repository's own clean-room SVG-derived vector
> shapes and the OFL Inter font files copied from the repo.

## Implemented surface

- Native Blood UI shell matching the reference geometry/palette/typography: 20px outer frame,
  36px title bar, 204px/72px sidebar, 80px player strip, rounded panels, Inter Regular/Medium/
  SemiBold/Bold, dark and light semantic themes.
- Screens: Home, Wave, Collection/Library (8 tabs), Search, Settings, Chart, Stations,
  Books & Podcasts, Playlist/Artist/Album detail, Now Playing/Queue, Paused, auth/help/wave
  overlays, command palette and compact in-window miniplayer.
- Navigation and state: back/forward navigation, scroll/focus restoration where exposed by the
  Blood ui toolkit, restart persistence for non-secret local state, corrupted/non-regular state
  recovery, bounded text inputs, responsive compact rail and tested 600×520/1024×640/1024×800/1280×800/1440×900 layouts.
- Search: Ctrl+F/`/` focus, 550 ms debounce, instant suggestions, stale-generation guard,
  results/empty/error/retry, filters, clear and long-query behavior.
- Library/local mutation flows: create/rename/edit/delete playlists with confirmation/undo,
  filter/sort/pagination, private/pin/like toggles, add-current duplicate handling, playlist
  JSON/CSV/TXT export and validated JSON import roundtrip, validated local WAV import, and
  read-only enforcement for foreign playlists.
- Queue/player: play/pause/next/previous, seek, accessible volume slider plus keyboard volume/mute, shuffle/repeat, like/dislike,
  queue jump/reorder/remove/clear, keyboard and pointer reorder, row context menus, strict bounded
  gapless automatic transitions at 1.0× speed, bounded back/forward navigation with page-state restoration, playback-rate resampling, restart-restored queue/volume/rate and synthetic loopback playback.
- Honest unsupported states: no fake DSP equalizer sliders, no fake crossfade implementation,
  no protected lyrics/streams, no live provider import and no real-account writes.

## Corrected final evidence

Primary evidence is committed under `docs/evidence/live-parity-20261229/`:

- Fresh feature/control inventory: `after/FEATURE_INVENTORY.md`
- Physical native-window interaction audit: `after/targeted-next/final/interaction-audit/interaction-audit/inventory.json`
  — **220 rows: 218 PASS, 0 FAIL, 1 BLOCKED, 1 PARTIAL** on exact final binary `178d541f…`. Every row has before/after screenshots. Checkpoint-era audit (216 rows) preserved at `after/runtime-final7/interaction-audit/inventory-corrected.json`.
- Deterministic error matrix: `after/targeted-next/final/error-matrix/` — 7/7 pass on exact final binary `178d541f…` (checkpoint `f0d600…` matrix preserved at `after/error-matrix-final/`).
- Security/path/import matrix: `after/targeted-next/final/security-matrix/` — 6/6 pass on exact final binary `178d541f…` (checkpoint matrix preserved at `after/security-matrix-final/`).
- Corrected interleaved performance benchmark: `after/benchmark-final/benchmark/`
- Next-stage targeted exact-search/50k/process-tree benchmark: `after/targeted-next/final/targeted-benchmark/`
- Strict synthetic gapless transition evidence: `after/targeted-next/final/gapless-transition/`
- Native Blood captures: `after/visual-final/blood/` plus reference contact sheets.
- Static source/control inventory: `after/blood-source-inventory.md`

The first benchmark pass is preserved only as `after/benchmark-superseded-schema2/`; it is not
valid performance data because it fed schema-2 fixtures to the exact schema-1 baseline and also
matched search suggestions instead of debounced results. `docs/BENCHMARKS.md` uses only the
corrected final pass.

## Performance highlights

From the corrected 5-trial interleaved same-harness exact-baseline-vs-checkpoint benchmark (the newer targeted checkpoint-vs-final pass is in `docs/BENCHMARKS.md`):

- idle RSS 140.215 → 136.340 MiB, idle PSS 89.216 → 85.457 MiB;
- repeated navigation median 179.4 → 154.8 ms, p95 582.9 → 558.6 ms;
- scroll median improved at 100/10k tracks and was essentially flat at 1k;
- startup-to-visible median 0.6706 → 0.6419 s;
- final ELF 1,667,208 bytes vs exact baseline 1,467,848 bytes; stripped MemoryUsage-hint
  wgpu-native runtime 7,675,712 bytes vs original 9,330,952-byte release runtime.

Playing CPU in this software-only harness is dominated by full-frame lavapipe rasterization around the once-per-second visible progress frame, not audio decoding; checkpoint-vs-final targeted traces and paused-zero evidence are reported separately in `docs/BENCHMARKS.md`. Thread profiling shows almost all work in eight llvmpipe rasterizer threads. See that document for exact raw data and mixed performance results.

## Verification status

- `blood check --frozen --all-errors`: passes
- `blood test --frozen`: **69 passed, 0 failed**
- Python evidence scripts compile with `python3 -m py_compile`
- Linux package archive (4,209,564 bytes, sha256 `24c1712a…`) / extracted stage (17,136,988 bytes incl. wgpu runtime/fonts/resources) exact bytes and sha256 plus clean-extract launch PASS
  evidence are in `after/targeted-next/final/package/` (checkpoint-era package preserved at `after/package-final/`)
- macOS ARM64 source separation exists but is **blocked/untested** without an authorized macOS runner
- Windows is unsupported

Fresh Rust runtime comparison is blocked: exact unmodified Rust main does not compile with the
tested free toolchains, and the provided release v1.0.3 binary maps a blank/uniform GPUI/Vulkan
window in the same harness and on the host display. Prior authorized synthetic Rust screenshots
are used only as fallback visual references. Evidence is under
`docs/evidence/live-parity-20261229/reference/`.

## Quick commands (Linux x86_64)

Prerequisites: Clang 19+, `curl`, `unzip`, Python 3 + Pillow, Xvfb/openbox/xdotool/ImageMagick,
Mesa lavapipe Vulkan, PulseAudio/PipeWire, ALSA runtime, and the Linux headers listed in
`docs/UPSTREAM.md`.

```sh
cd blood

# Download and verify pinned upstream Blood/wgpu-native inputs.
scripts/setup_toolchain.sh "$HOME/.cache/yandexfast-blood/toolchains"

# Run check, lint and tests in an isolated offline namespace.
BLOOD_TOOLCHAIN_DIR="$HOME/.cache/yandexfast-blood/toolchains" \
BLOOD_WORK="$HOME/.cache/yandexfast-blood/work" \
  sh scripts/test_linux.sh

# Build the optimized Linux ELF.
BLOOD_TOOLCHAIN_DIR="$HOME/.cache/yandexfast-blood/toolchains" \
BLOOD_WORK="$HOME/.cache/yandexfast-blood/work" \
  sh scripts/build_linux.sh "$HOME/.cache/yandexfast-blood/work/out-after/yandexmusic-blood"

# Run it (requires X11/Wayland, Vulkan and ALSA/PulseAudio).
BLOOD_TOOLCHAIN_DIR="$HOME/.cache/yandexfast-blood/toolchains" \
BLOOD_WORK="$HOME/.cache/yandexfast-blood/work" \
  sh scripts/run_linux.sh

# Build the Linux archive after docs/source freeze.
BLOOD_TOOLCHAIN_DIR="$HOME/.cache/yandexfast-blood/toolchains" \
BLOOD_WORK="$HOME/.cache/yandexfast-blood/work" \
BLOOD_BIN="$HOME/.cache/yandexfast-blood/work/out-after/yandexmusic-blood" \
  sh scripts/package_linux.sh \
  "$HOME/.cache/yandexfast-blood/work/package-after/yandexmusic-blood-0.3.0-linux-x86_64.tar.gz"
```

Regenerate deterministic synthetic fixtures with:

```sh
python3 scripts/generate_fixtures.py
```

## Evidence harness commands

The final committed evidence was produced with commands equivalent to:

```sh
# Physical control audit (exact final binary 178d541f…)
python3 scripts/interaction_audit.py \
  --out docs/evidence/live-parity-20261229/after/targeted-next/final/interaction-audit \
  --work /tmp/audit-v2 --display :146 \
  --wgpu-lib /home/ubuntu/.cache/yandexfast-blood/work/wgpu-native-hint/lib \
  --blood-binary /home/ubuntu/.cache/yandexfast-blood/work/out-final-v2/yandexmusic-blood

# Next-stage interleaved targeted benchmark (checkpoint f0d600… vs final 178d541f…)
python3 scripts/bench_targeted_next.py \
  --out docs/evidence/live-parity-20261229/after/targeted-next/final/targeted-benchmark \
  --work /tmp/targeted-v2 --display :141 \
  --checkpoint-binary /home/ubuntu/.cache/yandexfast-blood/work/out-checkpoint769/yandexmusic-blood \
  --latest-binary /home/ubuntu/.cache/yandexfast-blood/work/out-final-v2/yandexmusic-blood \
  --wgpu-lib /home/ubuntu/.cache/yandexfast-blood/work/wgpu-native-hint/lib

# 15-minute playback soak (exact final binary)
python3 scripts/soak_opt1555.py \
  --out docs/evidence/live-parity-20261229/after/targeted-next/final/soak \
  --work /tmp/soak-v2 --display :148 --seconds 900 \
  --blood-binary /home/ubuntu/.cache/yandexfast-blood/work/out-final-v2/yandexmusic-blood \
  --wgpu-lib /home/ubuntu/.cache/yandexfast-blood/work/wgpu-native-hint/lib

# Package clean-extract smoke
python3 scripts/package_smoke.py \
  --archive /tmp/yandexmusic-blood-0.3.0-linux-x86_64-v2.tar.gz \
  --out docs/evidence/live-parity-20261229/after/targeted-next/final/package \
  --work /tmp/pkgsmoke-v2 --display :147
```

The earlier checkpoint-harness commands and outputs are preserved under `after/runtime-final7/`,
`after/benchmark-final/` and `after/package-final/`; the exact-final evidence set lives under
`after/targeted-next/final/` as described in `after/targeted-next/README.md`.

## Keyboard

| Key | Action |
|---|---|
| Space / K | play / pause |
| Left / Right | seek −15 s / +15 s |
| Up / Down | volume ±0.08 |
| N / P | next / previous track |
| Alt+Left / Alt+Right | navigation back / forward |
| Ctrl+F or `/` | focus search |
| Ctrl+K | command palette, including while a field is focused |
| Ctrl+1…6 | primary sections |
| Q / W | queue / now playing |
| M / S / R / T | mute / shuffle / repeat / theme |
| F / D | like / dislike current track |
| Ctrl+B | toggle sidebar |
| `?` | help overlay |
| Esc | close overlay / navigate back |
| Ctrl+Q | quit (reserved by the upstream Blood Linux shell) |

Plain letter shortcuts are suppressed while a text field is focused or an input-blocking overlay
is open.

## Platform and parity limits

- Linux x86_64 is the only verified runtime.
- True fractional-scale HiDPI is blocked by the scale=1 Xvfb environment.
- KK/UZ cover core chrome with English fallback, not full localization.
- Library Tracks and search results use true continuous `ui.VList` virtual scrolling (bounded realized rows at 1k/10k/50k, stable anchor, wheel + keyboard selection); queue/artist/album rows remain bounded non-virtualized lists.
- Procedural static flame differs from the Rust reference's animated aura.
- Official original visual parity is blocked by the regional unavailability screen; no playback
  or protected content was accessed.
- Live identity/music provider integration remains blocked until official contracts,
  registration, entitlement and owner-approved secure credential storage exist.

## Third-party licenses

Blood is MIT; wgpu-native is dual MIT/Apache-2.0; Inter fonts are SIL OFL 1.1. Copies are in
`LICENSES/` and summarized in `THIRD_PARTY_NOTICES.md`.
