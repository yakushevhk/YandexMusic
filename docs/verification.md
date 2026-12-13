# Verification Matrix

This document records exactly what has been verified — clearly separating **live-verified**, **compile-verified**, and **untested** scenarios. No results are fabricated.

## Summary Matrix

| Platform | Build & Unit Tests | Live UI (Unauthenticated) | Live Playback (Authenticated) | Packaging |
|---|---|---|---|---|
| **macOS (`arm64`)** | Verified (`cargo test --locked`, `clippy -D warnings`, release build) | Verified on macOS 26.6.2 (Darwin 25.6.0) | **UI Verified** (Home, Wave Rotor session, Search, Library, Lyrics); headless VM lacks audio output hardware (lazy audio error handled cleanly) | Verified (`scripts/package-macos.sh` universal `.app` + `.zip`) |
| **macOS (`x86_64`)** | Verified (cross-compiled release binary + `lipo` universal slice) | **Not tested** (no Rosetta 2 on arm64 VM) | **Not tested** | Verified statically (`lipo`, `otool`, `codesign --verify --deep --strict`) |
| **Linux (`x86_64`)** | Verified in upstream dev environment & GitHub Actions CI | Verified in upstream dev environment | Verified in upstream dev environment (playback, Wave, search, lyrics) | Built in GitHub Actions Release workflow |
| **Windows (`x86_64`)** | Verified in GitHub Actions CI | **Not tested** | **Not tested** | Built in GitHub Actions Release workflow |

## macOS Detailed Verification (v0.1.0 / `388bdcb` + `package-macos-fix`)

- **Build environment**: macOS 26.6.2 (`Darwin 25.6.0`, `arm64`), `rustc 1.100.1`, `cargo 1.100.1`, macOS SDK 26.5, deployment target macOS 11.0.
- **Automated checks**:
  - `cargo fmt --check` — PASS
  - `cargo test --locked` — PASS (6/6 tests)
  - `cargo clippy --all-targets --locked -- -D warnings` — PASS (0 warnings)
  - `cargo build --release --locked --target aarch64-apple-darwin` — PASS
  - `cargo build --release --locked --target x86_64-apple-darwin` — PASS
  - `bash -n scripts/*.sh` — PASS
- **Packaging (`./scripts/package-macos.sh`)**:
  - Universal binary architectures (`lipo -info`): `x86_64 arm64`
  - `plutil -lint YandexFast.app/Contents/Info.plist`: OK
  - `Contents/Resources/AppIcon.icns`: valid (`ic12`, generated via `qlmanage` + `sips` + `iconutil`)
  - `codesign --verify --deep --strict YandexFast.app`: valid on disk, satisfies Designated Requirement (ad-hoc signed)
  - `unzip -t` + clean extraction: top-level `YandexFast.app` and `INSTALL.txt`, executable bit `-rwxr-xr-x` preserved
- **Live macOS GUI checks (unauthenticated, zero credentials)**:
  - Launch & frameless dark window rendering with native traffic lights and Dock icon — PASS
  - Lazy audio initialization: **zero audio-device errors before playback**, 0 bytes stdout/stderr, 0 crash reports — PASS
  - Login screen: empty-token validation, masked/unmasked toggle, dummy token rejected cleanly without writing any token file to disk — PASS
  - OAuth Device Flow start (`Войти через ya.ru/device`): opens `https://ya.ru/device` and renders confirmation code card cleanly (login not completed) — PASS
  - Native macOS menu bar (`YandexFast`, `File`, `Edit`, `Playback`, `Window`) with shortcut captions — PASS
  - Native `Edit` menu (`Undo`/`Redo`/`Cut`/`Copy`/`Paste`/`Select All`) active when token field is focused — PASS
  - Window actions: `Window -> Zoom`, `Ctrl+Cmd+F` fullscreen enter/exit, `Cmd+M` minimize/restore, `Cmd+H` hide/unhide, `Cmd+W` close + Dock/`open` reopen (`on_reopen`), `Cmd+Q` quit & relaunch — PASS

- **Live macOS GUI checks (authenticated, local temporary token deleted after verification)**:
  - Session restore & Home feed (personal mixes, cover art, player bar) — PASS
  - My Wave (`Моя Волна`): Rotor session starts cleanly, loads queue (`впереди 4`), renders animated spectrum hero and player visualizer bars — PASS
  - Debounced auto-search (`Daft Punk`): automatically queries and renders artists, covers, and tracks without manual submit — PASS
  - My Music (`Моя музыка`): liked tracks and library tabs (`Треки`, `Плейлисты`, `Альбомы`, `Артисты`) render cleanly — PASS
  - Now Playing & synchronized lyrics (`Текст`): fetches and renders lyrics panel alongside cover art — PASS
  - Audio output on headless macOS VM: no physical audio device is attached to the VM; lazy initialization deferred device open until playback start and displayed a clean, recoverable `Аудио-устройство недоступно` banner without crashing — PASS (graceful error handling; physical speaker output on macOS hardware not tested on VM)

## Known Untested Gaps

- Physical speaker audio output on macOS hardware has **not** been tested on the headless macOS VM (UI, API, Rotor sessions, Search, Library, and Lyrics are all live-verified on macOS `arm64`).
- Live execution of the `x86_64` macOS slice has not been run (verified statically via `lipo`/`otool`/`codesign`).
- Windows live GUI and audio playback have not been live-tested (CI verifies compilation and unit tests).
- Linux desktop screenshots are not yet included in `docs/screenshots/` and will be added separately once captured cleanly without user credentials.
