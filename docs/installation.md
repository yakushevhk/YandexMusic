# Установка и сборка YandexFast

YandexFast — неофициальный нативный десктоп-клиент Яндекс Музыки на Rust + GPUI, созданный для тестирования возможностей Rust.

## Готовые сборки (GitHub Releases)

Скачайте архив для вашей платформы на странице [GitHub Releases](https://github.com/yakushevhk/YandexMusic/releases):

| Платформа | Архив | Примечание |
| --- | --- | --- |
| macOS (Apple Silicon и Intel) | `yandexfast-macos-universal.zip` | Универсальный `.app` (`arm64` + `x86_64`), macOS 11.0+ |
| Linux (`x86_64`) | `yandexfast-linux-x86_64.tar.gz` | Самодостаточный бинарник `yandexfast` + документация |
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

1. Распакуйте `yandexfast-macos-universal.zip` и перенесите `YandexFast.app` в `/Applications`.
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
./scripts/package-macos.sh dist/yandexfast-macos-universal.zip
```

Скрипт соберёт `aarch64-apple-darwin` и `x86_64-apple-darwin`, объединит бинарник через `lipo`, соберёт `AppIcon.icns`, подпишет пакет ad-hoc и создаст готовый zip-архив.

### Локальная установка на Linux (`~/.local`)

```bash
./scripts/install-linux.sh
```
