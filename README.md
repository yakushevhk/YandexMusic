# YandexFast

[![CI](https://github.com/yakushevhk/YandexMusic/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/yakushevhk/YandexMusic/actions/workflows/ci.yml)
[![Release](https://github.com/yakushevhk/YandexMusic/actions/workflows/release.yml/badge.svg)](https://github.com/yakushevhk/YandexMusic/actions/workflows/release.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-2021-orange.svg)](https://www.rust-lang.org/)

**Неофициальный нативный десктоп-клиент для Яндекс Музыки на Rust + GPUI — без Electron, без Chromium и без WebView.**

> **Важное предупреждение:** YandexFast — независимый **неофициальный** проект с открытым исходным кодом, созданный для **тестирования и демонстрации возможностей Rust и GPUI** при разработке нативных десктопных приложений. Проект не связан с ООО «Яндекс» и не поддерживается им. Скачивание треков в локальные файлы намеренно отсутствует — клиент предназначен только для потокового прослушивания.

---

## Зачем этот проект (возможности Rust + GPUI)

YandexFast показывает, что современный музыкальный десктоп-клиент можно собрать целиком на Rust без браузерного движка:

- **Нативная производительность и GPU-рендеринг:** интерфейс рисуется через [`gpui-kit`](https://crates.io/crates/gpui-kit) с аппаратным ускорением (Metal на macOS, Vulkan/OpenGL/DirectX на Linux и Windows) — без DOM, без Electron и без сотен мегабайт Chromium в оперативной памяти.
- **Безопасность памяти и многопоточность:** асинхронные HTTP-запросы, предзагрузка следующего трека, декодирование аудио в отдельном потоке `rodio` и обновление UI работают без гонок данных благодаря системе владения Rust.
- **Один самодостаточный бинарник:** на выходе получается один исполняемый файл (или стандартный `.app`-бандл на macOS), которому не нужны сторонние рантаймы.
- **Кроссплатформенность из одной кодовой базы:** единый код на Rust собирается под **macOS** (`arm64` + `x86_64` Universal), **Linux** (`x86_64`) и **Windows** (`x86_64`).

---

## Скриншоты (macOS)

Реальные скриншоты нативного приложения на macOS (`arm64`). Имя аккаунта и временный код входа на изображениях скрыты.

### Главная и «Моя волна»

| Главная (подборки, новинки, чарт) | Моя волна (анимация спектра и очередь) |
| --- | --- |
| ![Главная](docs/screenshots/macos-home.png) | ![Моя волна](docs/screenshots/macos-wave.png) |

### Поиск, медиатека и экран воспроизведения

| Авто-поиск с debounce | Моя музыка (лайки и плейлисты) |
| --- | --- |
| ![Поиск](docs/screenshots/macos-search.png) | ![Моя музыка](docs/screenshots/macos-library.png) |

| Сейчас играет и синхронный текст | Нативное меню macOS и экран входа |
| --- | --- |
| ![Сейчас играет](docs/screenshots/macos-now-playing.png) | ![Меню macOS](docs/screenshots/macos-native-menu.png) |

<details>
<summary>Ещё скриншоты: экран входа и OAuth Device Flow</summary>

| Экран входа | Вход через устройство (`ya.ru/device`) |
| --- | --- |
| ![Экран входа](docs/screenshots/macos-login.png) | ![Device Flow](docs/screenshots/macos-device-flow.png) |

</details>

---

## Основные возможности

- **Потоковое воспроизведение:** HQ и Lossless (при наличии подписки Яндекс Плюс), предзагрузка следующего трека, ленивая инициализация аудиоустройства (без ошибок аудио до запуска воспроизведения).
- **Моя волна (Rotor):** запуск и перенастройка волны, выбор настроения/характера, анимированный GPU-визуализатор спектра.
- **Навигация по каталогу:** Главная, Чарт, Поиск с автоматическим debounce и защитой от устаревших ответов, Моя музыка (лайки, плейлисты, альбомы, исполнители).
- **Тексты песен:** синхронизированный текст (LRC) и обычный текст.
- **Авторизация:** вход через OAuth Device Flow (`ya.ru/device`) или ручной ввод OAuth-токена с локальным хранением (`0600` на Unix).
- **Нативная интеграция на macOS:** полноценное системное меню (`YandexFast`, `File`, `Edit`, `Playback`, `Window`), стандартные горячие клавиши (`Cmd+Q`, `Cmd+H`, `Cmd+M`, `Cmd+W` с повторным открытием окна из Dock, `Ctrl+Cmd+F`).
- **Автообновление:** при запуске клиент проверяет GitHub Releases, скачивает сборку для текущей платформы, проверяет SHA-256 и устанавливает обновление в фоне; статус и перезапуск доступны в настройках.

---

## Установка

Готовые сборки доступны на странице [GitHub Releases](https://github.com/yakushevhk/YandexMusic/releases).

| Платформа | Архив | Примечание |
| --- | --- | --- |
| macOS (Apple Silicon + Intel) | `yandexfast-macos-universal.zip` | Универсальный `YandexFast.app` (`arm64` + `x86_64`), macOS 11.0+ |
| Linux (`x86_64`) | `yandexfast-linux-x86_64.tar.gz` | Самодостаточный бинарник `yandexfast` |
| Windows (`x86_64`) | `yandexfast-windows-x86_64.zip` | Самодостаточный `yandexfast.exe` |
| Контрольные суммы | `SHA256SUMS.txt` | SHA-256 для проверки всех архивов |

Подробная инструкция по установке, первому запуску неподписанных сборок, автообновлении и сборке из исходников — в [docs/installation.md](docs/installation.md).

### Быстрая сборка из исходников

```bash
# Linux (Ubuntu/Debian) — системные заголовки для аудио и GPUI
sudo apt-get update && sudo apt-get install -y \
  libasound2-dev pkg-config libxkbcommon-dev libxkbcommon-x11-dev \
  libxcb1-dev libwayland-dev libfontconfig1-dev

cargo build --release --locked
```

---

## Авторизация и хранение токена

Подробности — в [docs/authentication.md](docs/authentication.md) и [SECURITY.md](SECURITY.md).

- Поддерживаются два способа входа: **OAuth Device Flow** (`ya.ru/device`) и ручной ввод OAuth-токена.
- Токен хранится только локально на вашем устройстве:
  - **macOS:** `~/Library/Application Support/yandexfast/token` (права `0600`)
  - **Linux:** `~/.config/yandexfast/token` (права `0600`)
  - **Windows:** `%APPDATA%\yandexfast\token`
- Приложение не отправляет телеметрию, не передаёт токен третьим сторонам и не печатает его в логи.

---

## Горячие клавиши

| Сочетание | Действие |
| --- | --- |
| `Ctrl+Space` | Пауза / воспроизведение |
| `Ctrl+←` / `Ctrl+→` | Предыдущий / следующий трек |
| `Ctrl+Shift+←` / `Ctrl+Shift+→` | Перемотка на ±10 секунд |
| `Ctrl+↑` / `Ctrl+↓` | Громкость выше / ниже |
| `Ctrl+L` | Лайк текущему треку |
| `Ctrl+F` | Фокус в строку поиска |
| `Ctrl+Q` | Открыть очередь воспроизведения |
| `Esc` | Закрыть текущий экран / вернуться назад |
| `Cmd+Q` / `Cmd+H` / `Cmd+M` / `Cmd+W` / `Ctrl+Cmd+F` | Системные команды окна на macOS |

---

## Статус проверки платформ

Подробная таблица с честным разделением на сборку, CI и живой запуск — в [docs/verification.md](docs/verification.md).

| Платформа | Сборка и тесты (CI) | Живой запуск UI | Ограничения проверки |
| --- | --- | --- | --- |
| macOS (`arm64`) | Пройдено | Пройдено (авторизованный UI, меню, шорткаты) | Headless VM без динамиков: проверена корректная обработка отсутствия аудиоустройства без краша |
| macOS (`x86_64`) | Пройдено (Universal) | Не проверялось под Rosetta | Статически проверен `lipo` (`x86_64 arm64`) |
| Linux (`x86_64`) | Пройдено | Проверено до публикации | Скриншоты Linux не сняты (нет доступа к Linux VM) |
| Windows (`x86_64`) | Пройдено | Не проверялось вручную | Подтверждена сборка `PE32+` и прохождение тестов в CI |

---

## Документация

- [Установка и сборка из исходников](docs/installation.md)
- [Авторизация и хранение токена](docs/authentication.md)
- [Архитектура приложения](docs/architecture.md)
- [Матрица проверок и известные ограничения](docs/verification.md)
- [Решение проблем (Troubleshooting)](docs/troubleshooting.md)
- [История изменений (CHANGELOG)](CHANGELOG.md)
- [Как внести вклад (CONTRIBUTING)](CONTRIBUTING.md)
- [Безопасность (SECURITY)](SECURITY.md)
- [Кодекс поведения (CODE_OF_CONDUCT)](CODE_OF_CONDUCT.md)

---

## Лицензия

Проект распространяется под лицензией [MIT](LICENSE).
