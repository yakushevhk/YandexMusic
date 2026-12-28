# Установка и сборка YandexFast

YandexFast — неофициальный нативный десктоп-клиент Яндекс Музыки на Rust + GPUI, созданный для тестирования возможностей Rust.

## Готовые сборки (GitHub Releases)

Скачайте архив для вашей платформы на странице [GitHub Releases](https://github.com/yakushevhk/YandexMusic/releases):

| Платформа | Архив | Примечание |
| --- | --- | --- |
| macOS (Apple Silicon и Intel) | `yandexfast-macos-universal.dmg` | DMG с универсальным `.app` (`arm64` + `x86_64`), macOS 11.0+; ZIP также доступен |
| Linux (`x86_64`) | `yandexfast-linux-x86_64.tar.gz` | Один бинарник `yandexfast` + документация; для запуска нужны стандартные ALSA/X11-библиотеки desktop Linux |
| Windows (`x86_64`) | `yandexfast-windows-x86_64.zip` | Самодостаточный `yandexfast.exe` + документация |

### Проверка контрольных сумм (`SHA256SUMS.txt`)

```bash
# macOS
shasum -a 256 -c SHA256SUMS.txt --ignore-missing

# Linux
sha256sum -c --ignore-missing SHA256SUMS.txt
```

```powershell
# Windows (PowerShell) — сравните хеш со строкой в SHA256SUMS.txt
Get-FileHash .\yandexfast-windows-x86_64.zip -Algorithm SHA256
```

### Первый запуск на macOS (ad-hoc подпись, без нотаризации Apple)

1. Откройте `yandexfast-macos-universal.dmg` и перенесите `YandexFast.app` в `/Applications` (или распакуйте ZIP-вариант).
2. При первом запуске нажмите правой кнопкой мыши на `YandexFast.app` и выберите **Открыть** (либо снимите атрибут карантина):
   ```bash
   xattr -dr com.apple.quarantine /Applications/YandexFast.app
   ```

### Первый запуск на Linux

```bash
tar -xzf yandexfast-linux-x86_64.tar.gz
./yandexfast
```

### Первый запуск на Windows (неподписанный бинарник)

1. Распакуйте `yandexfast-windows-x86_64.zip`.
2. Запустите `yandexfast.exe`.
3. Так как бинарник не подписан коммерческим сертификатом, Windows SmartScreen может показать предупреждение — нажмите **Подробнее** (**More info**) → **Выполнить в любом случае** (**Run anyway**).

---

## Автообновление

Release-сборки проверяют [GitHub Releases](https://github.com/yakushevhk/YandexMusic/releases) по HTTPS. **Проверка и установка разделены:**

- При запуске auto-update и ручная кнопка **Проверить** только запрашивают metadata доступной версии; они не скачивают и не устанавливают бинарник.
- Скачивание и установка начинаются только после отдельной кнопки **Установить** (после найденной версии) и требуют, чтобы в release-сборку был встроен публичный ключ Ed25519: repository variable `YANDEXFAST_UPDATE_PUBLIC_KEY` должна содержать ровно 64 hex-символа (публичная половина ключа; приватный ключ никогда не коммитится и не передаётся в CI). Release workflow проверяет формат ключа до сборки и падает fail-closed при его отсутствии/невалидности.
- Если публичный ключ не встроен (например, локальная dev-сборка), установка отклоняется до сетевого запроса с явной ошибкой; manual Check остаётся доступен. В dev-сборках сам updater по умолчанию отключён (`YANDEXFAST_ENABLE_UPDATER=1` — только для локального тестирования).
- Перед установкой проверяются SHA-256 из `SHA256SUMS.txt` и Ed25519-подпись (если ключ встроен); без ключа подпись не подменяется доверием к одному только checksum. После установки откройте **Настройки → Обновления** и нажмите **Перезапустить**.
- Директория установки должна быть доступна пользователю для записи; обновление бинарника в `/usr/local/bin` без прав завершится ошибкой.
- Локальный `scripts/install-linux.sh` принимает `YANDEXFAST_UPDATE_PUBLIC_KEY` (проверяет 64 hex) и без него устанавливает сборку в check-only режиме; `cargo build --release` без ключа также даёт check-only сборку.
- Live-проверка скачивания/установки обновления намеренно не выполняется в этом репозитории без отдельного разрешения owner/подписи; никакие реальные релизы не публикуются.

---

## Сборка из исходников

### Требования

- Стабильный Rust `1.100+` ([rustup.rs](https://rustup.rs/))
- На **Linux (Ubuntu/Debian)** системные библиотеки (идентично CI):
  ```bash
  sudo apt-get update && sudo apt-get install -y \
    libasound2-dev pkg-config libxkbcommon-dev libxkbcommon-x11-dev \
    libxcb1-dev libwayland-dev libfontconfig1-dev
  ```
- На **macOS**: Xcode Command Line Tools (`xcode-select --install`).
- На **Windows**: MSVC Build Tools (Visual Studio C++).

### Команды сборки

```bash
git clone https://github.com/yakushevhk/YandexMusic.git
cd YandexMusic
cargo build --release --locked
```

Готовый бинарник появится в `target/release/yandexfast` (или `target\release\yandexfast.exe` на Windows).

### Упаковка универсального `.app` для macOS

```bash
./scripts/package-macos.sh dist/yandexfast-macos-universal.zip dist/yandexfast-macos-universal.dmg
```

Скрипт соберёт `aarch64-apple-darwin` и `x86_64-apple-darwin`, объединит бинарник через `lipo`, соберёт `AppIcon.icns`, подпишет пакет ad-hoc и создаст готовые ZIP- и DMG-пакеты.

### Локальная установка на Linux (`~/.local`)

```bash
./scripts/install-linux.sh
```

## Ссылки `yandexfast://`

После установки приложение умеет принимать deep links вида `yandexfast://track/<id>`, `yandexfast://album/<id>`, `yandexfast://artist/<id>`, `yandexfast://playlist/<uid>/<kind>` и `yandexfast://open?url=<encoded music.yandex URL>`. На macOS регистрация входит в `YandexFast.app`; на Linux создаётся пользовательский desktop entry в `~/.local/share/applications` без root. Если scheme не нужен, этот файл можно удалить — основное приложение от этого не зависит.
