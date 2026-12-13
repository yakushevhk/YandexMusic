# Authentication & Privacy

YandexFast supports two ways to sign in to your Yandex Music account.

## 1. OAuth Device Flow (Recommended)

1. Launch YandexFast and click **«Войти через ya.ru/device»**.
2. Your default browser opens `https://ya.ru/device`, and YandexFast displays a temporary confirmation code inside the window.
3. Enter the code in your browser and approve access.
4. YandexFast automatically receives the OAuth token, saves it locally, and opens your library.

## 2. Manual OAuth Token

1. Paste an existing Yandex Music OAuth token into the masked token input field.
2. Click **«Подключить»**.

The input field masks characters by default (with an eye toggle to inspect what you typed).

## Security & Local Storage

- **Local-only storage**: your token is stored solely on your machine in the OS config directory (`~/.config/yandexfast/token` on Linux, `~/Library/Application Support/yandexfast/token` on macOS, `%APPDATA%\yandexfast\token` on Windows).
- **File permissions**: on Unix systems, the token file is written with `0600` (owner read/write only).
- **No disk write on failed login**: invalid or rejected tokens are not written to disk.
- **No logging**: tokens are never printed to stdout, stderr, or UI logs.
- **Direct connection**: requests go directly to `oauth.yandex.ru` and `api.music.yandex.net` over TLS (`rustls`).

## Signing Out / Revoking Access

- Use **Sign Out** in the application or delete your local `token` file.
- To revoke the token remotely, visit your Yandex ID security settings (`https://id.yandex.ru/security`).
