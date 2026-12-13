# Contributing to YandexFast

Thank you for your interest in contributing to **YandexFast**!

## Development Setup

1. Install a recent stable Rust toolchain via [rustup](https://rustup.rs/) (tested with Rust 1.100+ stable).
2. On Linux, install the ALSA and GPUI/X11/Wayland/fontconfig build dependencies (matching CI):
   ```bash
   sudo apt-get update && sudo apt-get install -y \
     libasound2-dev pkg-config libxkbcommon-dev libxkbcommon-x11-dev \
     libxcb1-dev libwayland-dev libfontconfig1-dev
   ```
3. Clone the repository and run the checks:
   ```bash
   git clone https://github.com/yakushevhk/YandexMusic.git
   cd YandexMusic
   cargo fmt --check
   cargo clippy --all-targets --locked -- -D warnings
   cargo test --locked
   ```

## Guidelines

- **Keep changes focused**: prefer small, reviewable pull requests with a clear motivation.
- **No secrets or tokens**: never commit OAuth tokens, real account data, personal paths, or unredacted screenshots containing active device codes or account identifiers.
- **Keep the UI thread non-blocking**: network I/O, audio decoding, and playback control must remain off the GPUI render thread.
- **Verify honestly**: in your PR description, clearly distinguish what was compile-tested, unit-tested, and live-tested on your platform.
- **Run formatting and lints before pushing**:
  ```bash
  cargo fmt
  cargo clippy --all-targets --locked -- -D warnings
  cargo test --locked
  bash -n scripts/*.sh
  ```

## Code of Conduct

Participation in this project is governed by our [Code of Conduct](CODE_OF_CONDUCT.md).

## Reporting Issues

- Use the [Bug Report](.github/ISSUE_TEMPLATE/bug_report.yml) or [Feature Request](.github/ISSUE_TEMPLATE/feature_request.yml) template.
- For security vulnerabilities, please follow [SECURITY.md](SECURITY.md) instead of opening a public issue.
