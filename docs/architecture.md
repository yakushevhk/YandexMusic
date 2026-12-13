# Architecture

YandexFast is a native desktop client written in **Rust** using **GPUI Kit** (`gpui-kit 0.13.0`), designed to demonstrate what modern Rust desktop applications can achieve without Electron, Chromium, or a bundled web runtime.

## Why Rust + GPUI

- **GPU-accelerated native UI**: GPUI renders directly through the platform GPU backend (Metal on macOS, Vulkan/Blade on Linux, DirectX on Windows) with immediate-mode-style ergonomics and retained layout performance.
- **Single-binary distribution**: compiles to one self-contained native executable (`yandexfast`) with no Node.js runtime, no Chromium subprocesses, and minimal memory footprint.
- **Memory & thread safety**: Rust's ownership model enforces safe data sharing across the UI thread, background HTTP workers, and the dedicated audio playback thread with zero garbage collection pauses.
- **Non-blocking responsiveness**: all network requests, cover/audio caching, metadata tagging, and audio decoding run off the UI thread so animations, scrolling, and window actions stay fluid.

## Module Overview

```text
src/
├── main.rs      # Entry point
├── app.rs       # GPUI UI, navigation, pages, queue, Wave visuals, downloads, macOS native menus
├── api.rs       # Typed Yandex Music private API client, OAuth Device Flow, HMAC stream/lyrics signing
├── player.rs    # Dedicated rodio/cpal audio thread, lazy device init, seek, volume, next-track prefetch
└── text.rs      # Synchronized LRC parser and human-readable API error formatting

examples/
└── posprobe.rs  # Standalone playback-clock diagnostic tool

scripts/
├── package-macos.sh   # Builds universal arm64 + x86_64 .app bundle, iconset, ad-hoc sign, zip
└── install-linux.sh   # Installs binary, .desktop entry, and SVG icon to ~/.local
```

## Threading & Data Flow

1. **UI Thread (`src/app.rs`)**:
   - Owns GPUI views, navigation stack (Home, My Wave, Search, My Music, Album/Artist/Playlist pages, Now Playing, Downloads), keyboard shortcuts, and native macOS menus (`YandexFast`, `File`, `Edit`, `Playback`, `Window`).
   - Uses debounced search with stale-response protection so fast typing never displays out-of-order results.
   - Optimizes idle rendering so animation ticks only run when needed.
   - Defers macOS window action updates (`Minimize`, `Zoom`, `Full Screen`, `Close`) past GPUI's `App::dispatch_action` window-take phase, and registers `application.on_reopen` so clicking the Dock icon recreates a closed window.

2. **Network & API Layer (`src/api.rs`)**:
   - Synchronous `reqwest` (`rustls-tls`) client invoked on background worker threads.
   - Implements OAuth Device Flow, HMAC-SHA256 signed `get-file-info` (HQ/Lossless streams) and lyrics requests, Rotor sessions for "My Wave" with `like`/`skip`/`finish` feedback, and playlist/library mutations.

3. **Audio Thread (`src/player.rs`)**:
   - Built on `rodio 0.23` / `cpal` with **lazy audio-device initialization** — launching the app never opens an audio device or surfaces an audio error until playback actually starts.
   - Maintains a larger audio buffer and supports next-track audio prefetching, seeking (click/drag and ±10s), pause/resume, volume persistence, and playback position events.

4. **Offline & Tagging (`src/app.rs`, `lofty`)**:
   - Downloaded tracks are written to the user's Music directory (`YandexFast/`) with embedded title, artist, album, cover art, and lyrics tags via `lofty`, and can be played offline from the Downloads view.
