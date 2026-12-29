# Upstream verification and pinned versions

Verified on 2026-12-29 on the Linux host `Sweden` (Ubuntu 26.04.1 LTS x86_64, kernel
`7.0.0-56-generic`).

## 1. Blood toolchain

| Item | Verified value |
|---|---|
| Repository | <https://github.com/anomalyco/blood> |
| Upstream `HEAD` observed during audit | `4aacb6ff9ea30706681a5f0b1a1e4287a6d23f83` (dev branch after v0.0.26) |
| Pinned release tag | `v0.0.26` |
| Pinned release source commit | `5e39bf1df33b6f948a10ad29dc8060682bf0233d` |
| Release archive | `blood-0.0.26-linux-x86_64.tar.gz` (144,212,448 bytes) |
| Archive SHA-256 | `48d8559540831112ae35d5699db990eec5176566eee8e3ac29505fd34e62c1e6` |
| Published `SHA256SUMS.txt` SHA-256 | `52d9e93dadad7a858957e3ec37fc831cbd6251f8b777c04eb5026dcd41285f61` |
| Compiler self-report | `blood 0.0.26 (#9278c48e, store vintage #33f2e756)` |
| Local path used in evidence | `/tmp/opencode/toolchains/blood-0.0.26/blood` |
| License | MIT, copyright 2026 Anomaly (`LICENSES/Blood-LICENSE.txt`) |
| Archive license/notice hashes | LICENSE `b1fe69af…60021`; THIRD-PARTY-NOTICES `0920dac6…d5`; UNICODE-LICENSE `e7a93b00…d96` |

### Install instructions inspected, not executed as root

- `https://blood-lang.org/install.sh` (785 lines, SHA-256
  `6150936c400e81cf8ce828dd3192610c5799965826e7fba69dac33b08bf63d6f`) was fetched and
  inspected. It verifies `SHA256SUMS.txt` fail-closed, rejects unsafe archive members, and
  stages into a toolchain root. It was **not** piped to `sh` and not run as root.
- `skills/blood/SKILL.md` and `README.md` were read; the supported Linux x86_64 prerequisites
  are Clang 19+, glibc 2.27+, a Haswell/Zen or newer CPU, Vulkan, `wgpu-native` v29, and
  Wayland/XCB/xkbcommon/FreeType/HarfBuzz/Fontconfig development packages for native UI.
- `scripts/setup_toolchain.sh` downloads the pinned archive and `SHA256SUMS.txt` directly,
  checks both hashes, rejects unsafe tar paths, and extracts into a private directory. No
  credentials or global install paths are used.
- The Blood package lock was regenerated locally from upstream tag `v0.0.26`. It locks 11
  packages (`ui`, `ui.app`, `ui.tokens`, `ui.authority`, `ui.doc`, `ui.handoff`,
  `ui.render_plan`, `abi`, `color`, `gpu`, `motion`) to commit
  `5e39bf1df33b6f948a10ad29dc8060682bf0233d`.

## 2. wgpu-native

| Item | Verified value |
|---|---|
| Repository | <https://github.com/gfx-rs/wgpu-native> |
| Release | `v29.0.1.1` (published 2026-06-23) |
| Asset | `wgpu-linux-x86_64-release.zip` (15,962,605 bytes) |
| Asset SHA-256 (GitHub release digest and local check) | `95a4d90c071005a98d03eab348beaa6b07e16eb00d1dcdb9f8348f75eb97ec5a` |
| License | dual MIT / Apache-2.0 (`LICENSES/wgpu-native-LICENSE.*`) |
| Local path used in evidence | `/tmp/opencode/toolchains/wgpu-v29.0.1.1/` |

Blood's fetched `ui` package is confined to its package root or system include roots. Because
global installation is disallowed, `scripts/build_linux.sh` and `scripts/test_linux.sh` create
a private mount+network namespace, bind the verified wgpu-native prefix onto `/usr/local/include`
and `/usr/local/lib` only inside that namespace, and run the actual build as unprivileged
`nobody` with `HOME` outside the checkout. No host `/usr/local` files are changed.

## 3. Bloodify reference

| Item | Verified value |
|---|---|
| Repository | <https://github.com/awesamarth/bloodify> |
| Exact commit | `033a3712e2231d8a26f0102d34bb88c4e8eba99a` (`Bloodify 0.2.2`, 2026-12-28) |
| License | MIT © 2026 Awesamarth; LICENSE SHA-256 `b71c3254a5a50a88631f5c359397047d2559c1e29404e695aa18fddeaaadffb0` |
| Root NOTICE SHA-256 | `cbef1880a8da7a514a67367f9baeeb9a6a9627d6764ae40aaed43345da69cbdb` |
| Package lock SHA-256 | `475c0599a51b6118e679fe8be04aa4b5a317db1d81a09f3059223262151a5bd8` |
| Bloodify toolchain pin | Blood `0.0.23`, commit `f3fc22cb0beab5bef698feaf274a7d472deb61af` (`workspace.blood` line 3; `package.lock`) |
| Third-party notices | `licenses/Blood-*` for Blood/Unicode/notcurses/Wycheproof/Zstandard/libdeflate/Ghostty; `librespot/NOTICE` for rewritten Spotify client sources; `vorbis/NOTICE`; `app/bloodify/NOTICE` for Geist and Instrument Serif under SIL OFL 1.1 |
| Build packaging | macOS Xcode/AppKit/Metal/CoreAudio, `sips`/`iconutil`/`codesign`; not portable as-is |

Bloodify's architecture was studied (`app/bloodify/{main,state,on,player,draw/*,mac/*}.blood`,
`package.blood`, `README.md`, `pretend/*`, `sound/mac/*`): a single UI state/update/draw thread,
channels to player/library/visual threads, native Blood UI controls, and small C/Objective-C
macOS bridges. This prototype reuses the architectural patterns, not Bloodify source files or
assets.

## 4. Rust reference client

| Item | Verified value |
|---|---|
| Repository/worktree used read-only as reference | `/GitHub/YandexMusic-blood-lab` (current worktree), branch `experiment/blood-20261229` |
| Exact commit | `3d1bf99a0bf937ef8fe3f4c7909e4a5da4a53c25` |
| Source size | 45,862 lines across `src/*.rs` (mostly `src/app.rs`) |
| Follow-up reference build | Exact clean export of `3d1bf99a0bf937ef8fe3f4c7909e4a5da4a53c25` at `/var/tmp/opencode/rust-ref-3d1bf99-src`; built with isolated target `/var/tmp/opencode/rust-ref-3d1bf99-target`, shared flock, CARGO_BUILD_JOBS=2, jobs=2, 15m31s, exit 0 |
| Follow-up reference binary | `/var/tmp/opencode/rust-ref-3d1bf99-target/release/yandexfast`, **68,425,752 bytes**, SHA-256 `736901ea5b87dbe4dcd2a547cc1ab131b9224f4a578dc447032eb4eb8dca4297` |
| Follow-up Blood final binary | `/var/tmp/opencode-blood-work/out-followup/yandexmusic-blood`, **1,966,888 bytes**, SHA-256 `f95ac890c14369c529e4ac3b175ee09b4e7be6fa412f29ea5ceea197d5eeeb32` (29/29 tests, check ok) |
| Earlier parity note | Previous prototype had no comparable Rust binary; the follow-up above supersedes it and is used for all 2026-12-29 follow-up side-by-side/audio/benchmark evidence |

## 5. Follow-up fonts, harness and evidence environment

- **Inter fonts**: `assets/fonts/Inter-{Regular,Medium,SemiBold,Bold}.ttf` copied unmodified
  from the reference repository into `blood/fonts/` with `Inter-LICENSE.txt` (SIL Open Font
  License 1.1). `blood/fonts/fonts.conf` includes `/etc/fonts/conf.d` and prefers bundled Inter
  for generic sans-serif; it is also set for the packaged `run.sh`.
- **Evidence sandbox**: private Xvfb `1600x1000x24`, openbox, minimal
  `scripts/dummy_compositor.c` advertising `_NET_WM_CM_S0` + `_GTK_FRAME_EXTENTS`, same
  fontconfig for both apps, Mesa lavapipe Vulkan (`VK_ICD_FILENAMES=lvp_icd.json`), private
  PulseAudio 17.0 null sink `blood_test` with active monitor reader. No host service changes.
- **Remote reference limitations**: Rust was only built/run for parity evidence; its Rust branch
  was not modified. No main push/merge/deploy. Evidence directory:
  `/var/tmp/opencode-owner-parity-20261229-0512/Blood-followup-1100-evidence`.
- **Follow-up additions**:
  - `scripts/interaction_audit.py` + static `scripts/audit_layout_rects.txt`: real X11 pointer/
    keyboard interaction inventory with per-step screenshots and PASS/FAIL/BLOCKED records
    (`interaction-audit/inventory.json` + `.csv` + `screenshots/`); real content coordinates
    were calibrated from X11 screenshots because headless OutlineText metrics differ from
    rendered Inter.
  - Performance profiling artifacts in evidence `perf/profile-baseline-55cb.json`,
    `profile-opt1.json`, `profile-opt2.json`; before/after wins, regressions and final same-run
    benchmark samples are documented in `docs/BENCHMARKS.md`.
  - Auth boundary documented in `docs/INTEGRATION.md` from the official Yandex ID device-flow
    page <https://www.yandex.ru/dev/id/doc/ru/codes/screen-code-oauth>; only the local mock
    state machine/config-shape validator is enabled (no network, no real activation code, no
    secrets/tokens), and live music provider remains blocked without a verified partner API
    contract/entitlement.
  - macOS ARM64 source/platform separation plus unexecuted/blocked reproducible entrypoints
    `scripts/build_macos_arm64.sh` and `scripts/package_macos_arm64.sh` (see
    `docs/MACOS_ARM64.md`).
