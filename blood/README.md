# YandexMusic — Blood local prototype

Experimental native desktop player written in original **Blood 0.0.26** (`ui` toolkit) inside
`blood/` only. It is a clean-room, **local synthetic fixture** prototype inspired by the
Bloodify architecture; it is **not** connected to Yandex Music and is not Blood+ / Devin.

> **Boundary:** no Yandex API/OAuth/login/cookies, no streaming/downloading/DRM/reverse
> engineering, no protected tracks/lyrics/art/logos, no real account data. All metadata and
> audio are generated synthetic tones/silence in `fixtures/`.

## What works

- Native Blood UI window with sidebar, synthetic library/playlist views, search with
  idle/loading/results/empty/error/retry states, queue page with empty state, transport bar,
  playlist Play all/rows, dark/light theme, keyboard shortcuts and help overlay.
- Real local playback on the tested Linux path: Blood decodes generated WAV fixtures; a small
  C ALSA bridge writes PCM to the default output. No network or service code exists.
- Unit, seeded property, palette-contrast, WAV-decoder, shipped-fixture and headless
  `ui.Scene`/`FakeShell` interaction tests: **21 passed, 0 failed**; `blood check` and
  `blood lint` both pass with 0 findings.
- Genuine X11/Xvfb screenshots are synthetic-only; real PulseAudio monitor capture proves the
  440 Hz fixture tone is output and pause produces silence.

## Quick commands (Linux x86_64)

Prerequisites: Clang 19+, `unzip`, `curl`, Xvfb/X11 tools (`xdotool`, ImageMagick `import`) for
evidence, Vulkan driver (host used Mesa lavapipe), ALSA/PulseAudio runtime, and the C dev
libraries for Blood `ui` (Wayland/XCB/xkbcommon/FreeType/HarfBuzz/Fontconfig, `libasound` dev).
The tested host used Ubuntu 26.04 with Clang 21.1.8.

```sh
cd blood

# 1) Download + SHA-256 verify pinned upstream Blood 0.0.26 and wgpu-native v29.0.1.1
#    into a private local directory (no curl|sh, no root/global install).
scripts/setup_toolchain.sh /var/tmp/opencode-blood-toolchain

# 2) Run check + lint + tests as unprivileged nobody in a private offline namespace.
BLOOD_TOOLCHAIN_DIR=/var/tmp/opencode-blood-toolchain scripts/test_linux.sh

# 3) Build the release ELF as unprivileged nobody; uses shared heavy-build flock,
#    CARGO_BUILD_JOBS=2/BLOOD_JOBS=2, disk >= 15 GiB check, offline compile.
BLOOD_TOOLCHAIN_DIR=/var/tmp/opencode-blood-toolchain scripts/build_linux.sh

# 4) Run it (requires a working ALSA/PulseAudio default output and X11/Wayland display).
BLOOD_TOOLCHAIN_DIR=/var/tmp/opencode-blood-toolchain scripts/run_linux.sh

# 5) Package binary + wgpu lib + fixtures + docs/licenses separately from the ELF.
BLOOD_TOOLCHAIN_DIR=/var/tmp/opencode-blood-toolchain scripts/package_linux.sh
```

In the evidence session the verified toolchain was already staged at
`/tmp/opencode/toolchains`, so commands used
`BLOOD_TOOLCHAIN_DIR=/tmp/opencode/toolchains`. `BLOOD_WORK` defaults to
`/var/tmp/opencode-blood-work`; the shared lock is
`/var/tmp/opencode-owner-fixes-build.lock`.

Regenerate synthetic fixtures at any time (deterministic, no downloads):

```sh
python3 scripts/generate_fixtures.py
```

## Tested evidence scripts

Each script starts its own private Xvfb + PulseAudio null-sink (`blood_test`) with a monitor
reader so the virtual sink consumes in real time; all audio is generated synthetic fixtures.
Run as a user with writable `--out`/`--runtime` (evidence directory in the owner session is
root-accessible):

```sh
OUT=/var/tmp/opencode-owner-parity-20261229-0512/Blood-evidence
BIN=/var/tmp/opencode-blood-work/out/yandexmusic-blood
FIX="$PWD/fixtures"
WGPU_LIB=/tmp/opencode/toolchains/wgpu-v29.0.1.1/lib

python3 scripts/evidence_linux.py screenshots --binary "$BIN" --fixtures "$FIX" \
  --out "$OUT" --display :97 --runtime /var/tmp/opencode-blood-work/evidence-runtime \
  --wgpu-lib "$WGPU_LIB"
python3 scripts/evidence_linux.py audio --binary "$BIN" --fixtures "$FIX" \
  --out "$OUT" --display :97 --runtime /var/tmp/opencode-blood-work/evidence-runtime \
  --wgpu-lib "$WGPU_LIB"
python3 scripts/evidence_linux.py bench --binary "$BIN" --fixtures "$FIX" \
  --out "$OUT" --display :97 --runtime /var/tmp/opencode-blood-work/evidence-runtime \
  --wgpu-lib "$WGPU_LIB"
```

See `docs/BENCHMARKS.md`, `docs/PARITY_MATRIX.md`, `docs/ARCHITECTURE.md`, `docs/UPSTREAM.md`
and the evidence report at
`/var/tmp/opencode-owner-parity-20261229-0512/Blood-evidence/REPORT.md`.

## Keyboard

| Key | Action |
|---|---|
| Space | play / pause |
| Left / Right | seek -5 s / +5 s |
| Up / Down | volume ±0.05 |
| N / P | next / previous track |
| / or Ctrl+F | focus search field |
| 1 / 2 / 3 / 4 | Library / Search / Playlist / Queue |
| T | toggle dark / light theme |
| M / Q | mute / open queue |
| ? or Shift+/ | shortcut help overlay |
| Esc | close overlay |
| Ctrl+Q | quit |

Plain letters are typed into the search field while it is focused and do not trigger shortcuts
(tested). Search queries containing `error` / `fail` deliberately exercise the local error
state; other queries filter only the five synthetic fixture titles/artists/albums.

## Tested platforms and limits

- **Linux x86_64: PASS** on this host (Ubuntu 26.04, Xvfb X11 1280x820, Mesa lavapipe software
  Vulkan, PulseAudio 17.0 null sink, ALSA `default`). Requires `libwgpu_native.so` from
  wgpu-native v29 and ALSA/PulseAudio output. Physical hardware audio was not available/tested;
  the null-sink capture proves the real local audio path into PulseAudio.
- **macOS ARM64: BLOCKED** here. Upstream Blood `ui` supports macOS arm64 and would use its
  AppKit/Metal host plus a small CoreAudio/AudioQueue C/ObjC bridge for local PCM; this Linux
  host lacks the macOS SDK/linker and cannot link or execute an ARM64 app. No macOS claim.
- **Windows / other architectures: UNSUPPORTED** by this prototype (no bridge/test).
- No server/service integration; no persistent settings; no playlist editing or full Rust
  feature parity. See `docs/PARITY_MATRIX.md` for the honest matrix.

## Third-party licenses

Blood is MIT; its release archive includes Unicode/third-party notices. wgpu-native is dual
MIT/Apache-2.0. Copies are in `LICENSES/` and summarized in `THIRD_PARTY_NOTICES.md`.
