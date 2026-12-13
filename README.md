<div align="center">

# YandexFast

**Native Rust + GPUI desktop client for Yandex Music — zero Electron, zero Chromium.**

[![CI](https://github.com/yakushevhk/YandexMusic/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/yakushevhk/YandexMusic/actions/workflows/ci.yml)
[![Release](https://github.com/yakushevhk/YandexMusic/actions/workflows/release.yml/badge.svg)](https://github.com/yakushevhk/YandexMusic/actions/workflows/release.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-F5C518.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-2021_Edition-orange.svg)](https://www.rust-lang.org/)
[![UI: GPUI Kit](https://img.shields.io/badge/UI-GPUI_Kit_0.13-black.svg)](https://crates.io/crates/gpui-kit)
[![Platforms](https://img.shields.io/badge/Platforms-macOS_%7C_Linux_%7C_Windows-blue.svg)](docs/installation.md)

[English](#why-rust--gpui) · [Русская версия](#русская-версия) · [Installation](docs/installation.md) · [Architecture](docs/architecture.md) · [Verification](docs/verification.md)

</div>

---

> **Disclaimer:** YandexFast is an **unofficial**, independent open-source desktop client and is not affiliated with, endorsed by, or connected to Yandex. It communicates directly with Yandex OAuth and Yandex Music endpoints; private API behavior may change over time.

## Why Rust + GPUI

YandexFast showcases what modern **Rust** desktop software looks like when you drop browser runtimes:

- **Native performance & GPU-accelerated UI**: built on [`gpui-kit`](https://crates.io/crates/gpui-kit) (the GPU-accelerated UI framework powering Zed), rendering directly via Metal (macOS), Vulkan/Blade (Linux), and DirectX (Windows) — no Electron, no Chromium, no JavaScript heap.
- **Single-binary distribution**: compiles to one self-contained native binary (`yandexfast`) with instant startup and a compact memory footprint.
- **Memory & thread safety**: Rust's ownership model cleanly isolates the GPUI render loop, background HTTP workers (`reqwest` + `rustls`), and the dedicated `rodio`/`cpal` audio thread without GC pauses or data races.
- **Cross-platform from one codebase**: Linux, macOS (Universal `arm64` + `x86_64` `.app` bundle with native menu bar), and Windows build from the exact same Rust crate and locked dependency graph (`Cargo.lock`, 100% public crates.io crates).
- **Thoughtful runtime polish**: lazy audio-device initialization (no audio error before playback starts), debounced search with stale-response protection, next-track audio prefetch, and idle rendering optimization.

## Screenshots

Real macOS captures from live verification (account name and one-time Device Flow code redacted; zero credentials included):

| Home Feed (Personal Mixes & Player Bar) | My Wave (Animated Spectrum & Rotor Queue) |
|---|---|
| ![YandexFast macOS Home feed](docs/screenshots/macos-home.png) | ![YandexFast macOS My Wave animated spectrum](docs/screenshots/macos-wave.png) |

| Debounced Search (Artists & Tracks) | My Music (Library Tabs) |
|---|---|
| ![YandexFast macOS debounced search](docs/screenshots/macos-search.png) | ![YandexFast macOS My Music library](docs/screenshots/macos-library.png) |

| Now Playing & Synchronized Lyrics | Launch, Login & Native macOS Menu Bar |
|---|---|
| ![YandexFast macOS Now Playing and lyrics](docs/screenshots/macos-now-playing.png) | ![YandexFast macOS launch and login screen](docs/screenshots/macos-login.png) |

<details>
<summary>More screenshots (native macOS Edit menu & OAuth Device Flow)</summary>

| Native macOS `Edit` Menu & Shortcuts | OAuth Device Flow (`ya.ru/device`, code redacted) |
|---|---|
| ![YandexFast native macOS menu bar and Edit menu](docs/screenshots/macos-native-menu.png) | ![YandexFast OAuth Device Flow screen on macOS](docs/screenshots/macos-device-flow.png) |

</details>

> *Note:* Linux desktop screenshots are not yet included (the Linux capture host was unavailable during publication) and will be added separately.

## Features

- **Authentication**: official OAuth Device Flow (`ya.ru/device`) or masked manual OAuth token input; local session persistence with `0600` permissions on Unix.
- **Home & Discovery**: personal playlists, new releases, and chart.
- **Debounced Search**: search tracks, albums, artists, and playlists with automatic debounce and stale-response protection.
- **Personal Library ("My Music")**: liked tracks, playlists, albums, and artists; create/delete playlists, add/remove tracks, like albums/artists/playlists, and dislike to immediately skip forward in My Wave.
- **Infinite "My Wave" (Моя Волна)**: Rotor sessions with automatic next-track loading, next-track audio prefetch, animated Wave spectrum/visualizers, and `like`/`skip`/`finish` feedback.
- **Rich Navigation**: album, artist, and playlist detail pages with back navigation and track-row jumps.
- **Immersive "Now Playing"**: large cover art, smooth visualizer bars, and synchronized (LRC) + plain lyrics.
- **Playback Controls**: queue, shuffle, repeat, previous/next, autoplay, click/drag seek, ±10s skip, and persisted volume/quality.
- **Audio Quality**: HQ and Lossless streaming via HMAC-signed `get-file-info`, plus local audio & cover caching.
- **Offline Downloads**: download tracks with embedded title, artist, album, cover art, and lyrics tags (`lofty`) and play them offline from the Downloads section.
- **Native Desktop Integration**: frameless dark window in Yandex Music's yellow-on-black theme; full native macOS menu bar (`YandexFast`, `File`, `Edit`, `Playback`, `Window`) with system shortcuts and Dock `on_reopen`.

## Installation

### Prebuilt Releases

Download binaries from [GitHub Releases](https://github.com/yakushevhk/YandexMusic/releases) (includes `SHA256SUMS.txt`):

- **macOS (Universal `arm64` + `x86_64`)**: `yandexfast-macos-universal.zip` (`YandexFast.app` + `INSTALL.txt`)
  - Ad-hoc signed (not Apple-notarized). On first launch: right-click `YandexFast.app` -> **Open**, or run:
    ```bash
    xattr -dr com.apple.quarantine /Applications/YandexFast.app
    ```
- **Linux (`x86_64`)**: `yandexfast-linux-x86_64.tar.gz`
- **Windows (`x86_64`)**: `yandexfast-windows-x86_64.zip`

### Build from Source

Requires a recent stable Rust toolchain (1.100+ via [rustup](https://rustup.rs/)).

```bash
# Linux only: ALSA & GPUI build dependencies (matching CI)
sudo apt-get update && sudo apt-get install -y \
  libasound2-dev pkg-config libxkbcommon-dev libxkbcommon-x11-dev \
  libxcb1-dev libwayland-dev libfontconfig1-dev

git clone https://github.com/yakushevhk/YandexMusic.git
cd YandexMusic
cargo run --release --locked
```

See [docs/installation.md](docs/installation.md) for macOS `.app` packaging (`./scripts/package-macos.sh`) and Linux desktop installation (`./scripts/install-linux.sh`).

## Authentication & Privacy

- Prefer **«Войти через ya.ru/device»** (OAuth Device Flow) or paste a Yandex Music OAuth token into the masked input field.
- Tokens are stored **only locally** (`0600` on Unix) and are never logged or sent to any third-party server.
- Full details: [docs/authentication.md](docs/authentication.md) and [SECURITY.md](SECURITY.md).

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+Space` | Play / Pause |
| `Ctrl+←` / `Ctrl+→` | Previous / Next track |
| `Ctrl+Shift+←` / `Ctrl+Shift+→` | Seek -10s / +10s |
| `Ctrl+↓` / `Ctrl+↑` | Volume down / up |
| `Ctrl+L` | Like current track |
| `Ctrl+D` | Download current track |
| `Ctrl+Q` | Toggle queue |
| `Ctrl+F` | Focus search |
| `Esc` | Close Now Playing / lyrics or navigate back |

**macOS native menu bar shortcuts**: `Cmd+Q` (Quit), `Cmd+H` (Hide), `Option+Cmd+H` (Hide Others), `Cmd+W` (Close Window; Dock click reopens), `Cmd+M` (Minimize), `Ctrl+Cmd+F` (Full Screen), and `Cmd+Z` / `Shift+Cmd+Z` / `Cmd+X` / `Cmd+C` / `Cmd+V` / `Cmd+A` in text fields.

## Downloads & Offline Playback

Downloaded tracks are saved to your system Music folder (`~/Music/YandexFast` on Linux/macOS, `%USERPROFILE%\Music\YandexFast` on Windows) with embedded metadata, cover art, and lyrics. Play them offline anytime from the **Downloads** tab.

## Verification Matrix

We distinguish **live-tested**, **compile-tested**, and **untested** states honestly (full report in [docs/verification.md](docs/verification.md)):

| Platform | Build & Unit Tests | Live UI (Unauthenticated) | Live Authenticated UI & Playback |
|---|---|---|---|
| **macOS (`arm64`)** | Pass (`test`, `clippy`, release, `.app` zip) | Pass (login, Device Flow start, native menus, window actions, lazy audio) | UI Pass (Home, Wave Rotor session, Search, Library, Lyrics); headless VM has no physical speaker (lazy audio error handled cleanly without crash) |
| **macOS (`x86_64`)** | Pass (cross-compiled + `lipo` universal) | Untested (no Rosetta 2 on arm64 VM) | Untested |
| **Linux (`x86_64`)** | Pass (dev host & GitHub Actions CI) | Pass (upstream dev host) | Pass (upstream dev host: playback, Wave, search, lyrics) |
| **Windows (`x86_64`)** | Pass (GitHub Actions CI) | Untested | Untested |

## Troubleshooting & Docs

- [Installation & Packaging](docs/installation.md)
- [Authentication & Token Storage](docs/authentication.md)
- [Architecture (Rust + GPUI)](docs/architecture.md)
- [Verification Matrix](docs/verification.md)
- [Troubleshooting](docs/troubleshooting.md)

## Roadmap

- Clean, credential-free Linux desktop screenshots and authenticated demo captures
- System media keys (MPRIS on Linux, MediaPlayer on macOS, SMTC on Windows)
- Apple Developer notarization & Homebrew Cask formula for macOS
- Packaging for Linux distros (Flatpak / AppImage / AUR)

---

## Русская версия

**YandexFast** — нативный open-source desktop-клиент Яндекс Музыки на **Rust** и **GPUI Kit**, без Electron и Chromium.

- **Почему Rust + GPUI:** нативная скорость и GPU-рендеринг (Metal / Vulkan / DirectX), безопасность памяти, один самодостаточный бинарник и кроссплатформенная сборка под macOS (Universal `arm64` + `x86_64`), Linux и Windows из одного кода.
- **Основные возможности:** вход через `ya.ru/device` (OAuth Device Flow) или готовый токен (хранится локально с правами `0600`), Главная, Поиск с debounce, «Моя музыка», управление плейлистами, бесконечная «Моя Волна» с анимацией и prefetch следующего трека, HQ/Lossless потоки, синхронные тексты (LRC), офлайн-загрузки с тегами/обложкой/текстом, нативный меню-бар на macOS.
- **Быстрый запуск из исходников:**
  ```bash
  # На Linux предварительно:
  # sudo apt-get update && sudo apt-get install -y libasound2-dev pkg-config libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libwayland-dev libfontconfig1-dev
  cargo run --release --locked
  ```
- **Готовые сборки:** раздел [Releases](https://github.com/yakushevhk/YandexMusic/releases) (для macOS при первом запуске: ПКМ по `YandexFast.app` -> «Открыть» или `xattr -dr com.apple.quarantine /Applications/YandexFast.app`).
- **Отказ от ответственности:** неофициальный клиент, не связанный с Яндексом; токен хранится исключительно локально и никуда кроме серверов Яндекса не отправляется.

## License

Licensed under the [MIT License](LICENSE).
