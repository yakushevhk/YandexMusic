# Security Policy

## Reporting a Vulnerability

If you discover a security issue (such as credential leakage, unsafe file permissions, or injection vulnerabilities), please **do not** open a public issue.

Instead, report it privately via GitHub Security Advisories:

- https://github.com/yakushevhk/YandexMusic/security/advisories/new

Include a clear description of the issue, reproduction steps, and affected platform(s).

## Credential Handling & Privacy

YandexFast is designed to keep user credentials strictly local:

- **OAuth token storage**: tokens are stored locally in the user's OS config directory (`~/.config/yandexfast/token` on Linux, `~/Library/Application Support/yandexfast/token` on macOS, `%APPDATA%\yandexfast\token` on Windows) with owner-only permissions (`0600` on Unix).
- **Masked input**: the manual token input field masks characters by default.
- **No telemetry or third-party servers**: the client communicates directly with official Yandex OAuth (`oauth.yandex.ru`) and Yandex Music API (`api.music.yandex.net`) endpoints.
- **Never logged**: tokens are never written to stdout, stderr, or crash reports.

## Public Client Signing Identifiers

`src/api.rs` contains standard Yandex Music desktop client OAuth/signing constants that are publicly present in the official desktop application and other open-source Yandex Music clients. They are **not** user credentials.

## Supported Versions

Security fixes are applied to the latest release on the `main` branch.
