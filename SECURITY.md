# Политика безопасности (Security Policy)

## Хранение учётных данных

- OAuth-токен пользователя сохраняется **только локально** на его устройстве:
  - **macOS:** `~/Library/Application Support/yandexfast/token`
  - **Linux:** `~/.config/yandexfast/token`
  - **Windows:** `%APPDATA%\yandexfast\token`
- На Unix-системах (macOS и Linux) файл токена создаётся с правами `0600` (чтение и запись только для текущего пользователя).
- Приложение не собирает телеметрию, не отправляет токен на сторонние серверы и не выводит его в логи. История прослушивания, локальная статистика, recent searches, закладки и позиции глав хранятся per-account в `accounts/account-<uid>/` внутри приватной (`0700`) конфигурационной директории устройства и не отправляются третьим сторонам. Legacy root-файлы при первом входе копируются в namespace первого аккаунта без удаления оригиналов; marker не позволяет другому аккаунту их прочитать. Выключенный по умолчанию opt-in режим точной подсветки слов может отправлять в открытый каталог LRCLIB название трека, исполнителя, альбом и длительность, но никогда не отправляет токен или данные аккаунта.
- Константы `OAUTH_CLIENT_ID` / `OAUTH_CLIENT_SECRET` и `DESKTOP_SIGN_KEY` в `src/api.rs` являются публичными идентификаторами десктоп-клиента, а не персональными ключами пользователя.

## Автоматические обновления

- Обновления проверяются только из `github.com/yakushevhk/YandexMusic/releases` по HTTPS. Manual Check и auto-update выполняют только metadata-check; скачивание/установка — только после явного нажатия «Установить».
- Перед установкой архив проверяется по SHA-256 из `SHA256SUMS.txt` и Ed25519-подписи через публичный ключ `YANDEXFAST_UPDATE_PUBLIC_KEY` (64 hex, compile-time public half). Release workflow валидирует наличие/формат ключа и падает fail-closed без него; без встроенного ключа установка отклоняется до сетевого запроса. Приватный ключ и релизные секреты в репозиторий не входят. Сборки всё ещё распространяются без нотаризации Apple и коммерческой подписи Windows.
- Необязательный `YANDEXFAST_GITHUB_TOKEN` нужен только для обхода GitHub API rate limit. Он не сохраняется приложением и не должен совпадать с OAuth-токеном Яндекса.
- `YANDEXFAST_UPDATE_PUBLIC_KEY` — публичный ключ, не секрет; хранить его следует как repository variable, а не как приватный ключ.

## Dependency security policy

- Automated advisory status must never be claimed green while `cargo audit` reports a vulnerability. Current known blocker: `RUSTSEC-2026-0724` (zbus 5.19.1, medium 5.5; patched >=6.9.0) plus 8 unmaintained warnings. `zbus 6.9.0` is already in `Cargo.lock` for parts of the graph, but `souvlaki 0.9.3` and other desktop dependencies require `zbus ^5.15`; upgrading only one crate is impossible without breaking them. No advisory ignore/suppression/patch is applied.
- Required policy before any release: resolve or obtain explicit time-bounded owner risk acceptance; run `cargo audit --db <daily advisory-db> --no-fetch`; never mask a red audit as green. `.github/workflows/ci.yml` now includes a `dependency-audit` job (pinned `cargo-audit`, no ignore/suppression) that is intentionally expected to stay red until the advisory is resolved or explicitly accepted; release validation also requires green exact-SHA CI. Dependabot major-version ignore was removed so upstream-compatible major updates can surface; security advisories must be triaged separately from routine updates. Full policy: [docs/dependency-security-policy.md](docs/dependency-security-policy.md).

## Как сообщить об уязвимости

Если вы обнаружили проблему безопасности:

1. **Не публикуйте** детали уязвимости в открытых GitHub Issues или Pull Requests.
2. Откройте приватное уведомление через [GitHub Security Advisories](https://github.com/yakushevhk/YandexMusic/security/advisories/new).
3. Опишите шаги воспроизведения, затронутую платформу и версию приложения.

## Важное замечание

YandexFast — независимый неофициальный клиент с открытым исходным кодом, созданный энтузиастами для тестирования возможностей Rust и GPUI. Он не является продуктом Яндекса, не аффилирован с Яндексом и не одобрен им. Используйте его на свой страх и риск и никогда не делитесь своим личным OAuth-токеном. По публичным вопросам обращайтесь к владельцу репозитория через GitHub Issues; уязвимости — приватно через Security Advisories.
