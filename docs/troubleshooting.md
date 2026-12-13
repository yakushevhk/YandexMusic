# Troubleshooting

## macOS

### "YandexFast.app cannot be opened because the developer cannot be verified"
Prebuilt macOS releases are ad-hoc signed and not Apple-notarized.
- Right-click `YandexFast.app` -> **Open** once, or run:
  ```bash
  xattr -dr com.apple.quarantine /Applications/YandexFast.app
  ```

### Window closed with `Cmd+W`
YandexFast stays running in the Dock like a native macOS app. Click the YandexFast icon in the Dock (or run `open -a YandexFast`) to reopen the main window via `on_reopen`. Use `Cmd+Q` to quit completely.

## Linux

### Build fails with missing ALSA or Linux GUI headers (`alsa.pc` / `libxkbcommon` / `wayland`)
Install the Linux build dependencies (matching CI) before running `cargo build`:
```bash
sudo apt-get update && sudo apt-get install -y \
  libasound2-dev pkg-config libxkbcommon-dev libxkbcommon-x11-dev \
  libxcb1-dev libwayland-dev libfontconfig1-dev
```

### Checking audio playback clock diagnostics
If you suspect playback position drift on a specific audio backend, run the included diagnostic example against a local audio file:
```bash
cargo run --example posprobe -- /path/to/track.m4a
```

## Build & Toolchain

### `error[E0658]: use of unstable library feature 'trim_prefix_suffix'`
Your Rust compiler is older than what `gpui-kit 0.13.0` requires. Update to the latest stable toolchain:
```bash
rustup update stable
```

## Authentication & API

### Invalid or expired OAuth token
If Yandex Music rejects your session or changes private API responses, YandexFast displays a human-readable error message. Sign in again via **«Войти через ya.ru/device»**, or remove your local token file and relaunch:
- Linux: `rm ~/.config/yandexfast/token`
- macOS: `rm "$HOME/Library/Application Support/yandexfast/token"`
- Windows: delete `%APPDATA%\yandexfast\token`
