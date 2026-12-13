# Installation Guide

## Prebuilt Releases (Recommended)

Download the archive for your platform from [GitHub Releases](https://github.com/yakushevhk/YandexMusic/releases):

| Platform | Artifact | Notes |
|---|---|---|
| macOS (Apple Silicon & Intel) | `yandexfast-macos-universal.zip` | Universal `arm64 + x86_64` `.app` bundle, macOS 11.0+ |
| Linux (`x86_64`) | `yandexfast-linux-x86_64.tar.gz` | Standalone binary + README |
| Windows (`x86_64`) | `yandexfast-windows-x86_64.zip` | Standalone `yandexfast.exe` + README |

Verify checksums against `SHA256SUMS.txt` attached to each release:

```bash
# macOS
shasum -a 256 -c SHA256SUMS.txt --ignore-missing

# Linux
sha256sum -c --ignore-missing SHA256SUMS.txt
```

```powershell
# Windows (PowerShell) — compare output with SHA256SUMS.txt
Get-FileHash .\yandexfast-windows-x86_64.zip -Algorithm SHA256
```

### macOS First Launch (Unsigned / Ad-hoc Signed Bundle)

Prebuilt macOS bundles are ad-hoc signed and not Apple-notarized.

1. Unzip `yandexfast-macos-universal.zip` and drag `YandexFast.app` into `/Applications`.
2. On first launch, right-click `YandexFast.app` and select **Open** (or clear the quarantine attribute):
   ```bash
   xattr -dr com.apple.quarantine /Applications/YandexFast.app
   ```

### Linux First Launch

```bash
tar -xzf yandexfast-linux-x86_64.tar.gz
./yandexfast
```

### Windows First Launch (Unsigned Binary)

1. Extract `yandexfast-windows-x86_64.zip`.
2. Run `yandexfast.exe`.
3. Because the binary is not code-signed, Windows SmartScreen may show a warning on first run — click **More info** -> **Run anyway**.

## Building from Source

### Prerequisites

- **Rust stable** (tested with Rust 1.100+ stable via [rustup](https://rustup.rs/)).
- **Linux**: ALSA and GPUI/X11/Wayland/fontconfig development headers are required at build time (matching CI):
  ```bash
  sudo apt-get update && sudo apt-get install -y \
    libasound2-dev pkg-config libxkbcommon-dev libxkbcommon-x11-dev \
    libxcb1-dev libwayland-dev libfontconfig1-dev
  ```
- **macOS**: Xcode Command Line Tools (`xcode-select --install`). No Homebrew audio libraries required.
- **Windows**: MSVC Build Tools (Visual Studio C++ workload). No external audio libraries required.

### Build & Run

```bash
git clone https://github.com/yakushevhk/YandexMusic.git
cd YandexMusic
cargo run --release --locked
```

### Packaging Helpers

- **macOS Universal `.app` bundle (`arm64` + `x86_64`)**:
  ```bash
  ./scripts/package-macos.sh dist/YandexFast-macOS-universal.zip
  ```
  This builds both `aarch64-apple-darwin` and `x86_64-apple-darwin`, combines them via `lipo`, generates `AppIcon.icns`, ad-hoc signs the bundle, and packages `YandexFast.app` + `INSTALL.txt`.

- **Linux desktop install (`~/.local`)**:
  ```bash
  ./scripts/install-linux.sh
  ```
  Installs `~/.local/bin/yandexfast`, the `.desktop` entry, and the scalable SVG icon.

## Local Data Locations

| Data | Linux | macOS | Windows |
|---|---|---|---|
| OAuth token (`0600`) | `~/.config/yandexfast/token` | `~/Library/Application Support/yandexfast/token` | `%APPDATA%\yandexfast\token` |
| Settings | `~/.config/yandexfast/settings.json` | `~/Library/Application Support/yandexfast/settings.json` | `%APPDATA%\yandexfast\settings.json` |
| Audio & cover cache | `~/.cache/yandexfast/` | `~/Library/Caches/yandexfast/` | `%LOCALAPPDATA%\yandexfast\` |
| Downloaded tracks | `~/Music/YandexFast` | `~/Music/YandexFast` | `%USERPROFILE%\Music\YandexFast` |
