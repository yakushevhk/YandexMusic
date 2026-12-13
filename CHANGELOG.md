# Changelog

All notable changes to **YandexFast** are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-13

### Added
- Native Rust + GPUI Kit (`0.13.0`) desktop client for Yandex Music with zero Electron/Chromium runtime overhead.
- OAuth Device Flow (`ya.ru/device`) and masked manual OAuth token sign-in with local `0600` token persistence.
- Home feed (personal playlists, new releases, chart), debounced search with stale-response protection, and personal library (liked tracks, playlists, albums, artists).
- Playlist management (create/delete playlists, add/remove tracks) and likes/dislikes across tracks, albums, artists, and playlists.
- Infinite "My Wave" (Моя Волна) powered by Rotor sessions with animated spectrum/visualizer, next-track audio prefetch, and like/skip/finish feedback.
- Immersive "Now Playing" view with cover art, visualizer bars, and synchronized LRC / plain lyrics.
- Queue management, shuffle, repeat, previous/next, autoplay, click/drag seek, and ±10s skip.
- HQ and Lossless audio streaming via signed `get-file-info`, local audio/cover caching, and offline playback for downloaded tracks with embedded metadata/cover/lyrics (`lofty`).
- Lazy audio-device initialization (no audio-device error before playback starts) and idle rendering optimization.
- Frameless dark native window with custom title bar and Yandex Music yellow-on-black theme.
- Native macOS menu bar (`YandexFast`, `File`, `Edit`, `Playback`, `Window`) with standard macOS shortcuts (`Cmd+Q`, `Cmd+H`, `Cmd+W`, `Cmd+M`, `Ctrl+Cmd+F`, `Cmd+Z/X/C/V/A`) and Dock reopen (`on_reopen`) support.
- Cross-platform packaging and CI/Release workflows:
  - macOS universal (`arm64` + `x86_64`) `.app` bundle packager (`scripts/package-macos.sh`) using `qlmanage` + `sips` + `iconutil` and `zip -r -y`.
  - Linux desktop install script (`scripts/install-linux.sh`) with `.desktop` entry and SVG icon.
  - GitHub Actions CI (`ubuntu-latest`, `macos-latest`, `windows-latest`) and Release workflow with `SHA256SUMS.txt`.
