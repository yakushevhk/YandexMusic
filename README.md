<div align="center">

# YandexFast

**Неофициальный нативный десктоп-клиент Яндекс Музыки на Rust + GPUI**

Экспериментальный проект: проверить, насколько быстрым, лёгким и приятным может быть музыкальный клиент без Electron и Chromium.

[![CI](https://github.com/yakushevhk/YandexMusic/actions/workflows/ci.yml/badge.svg)](../../actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/yakushevhk/YandexMusic?display_name=tag)](../../releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

</div>

## Возможности

- Потоковое воспроизведение HQ / Lossless без сохранения треков в файлы.
- «Моя Волна» с Rotor-рекомендациями, feedback лайк/пропуск, догрузкой очереди, радио по текущему треку, станциями настроения и атмосферной nebula-анимацией, пульсирующей в ритме музыки.
- Главная с персональными подборками, Чарт, Поиск, Моя музыка: треки, плейлисты, альбомы и артисты.
- Лайки треков, альбомов и плейлистов с оптимистичным UI и откатом при ошибке API.
- Очередь, shuffle, repeat off/all/one, seek ±10 секунд, предзагрузка следующего трека.
- Синхронизированные LRC и обычные тексты песен, экран «Сейчас играет».
- Настройки качества потока и режима анимаций: `Авто`, `Полные`, `Баланс`, `Эконом`.
- Умная загрузка обложек: дисковый кэш, приоритет видимых элементов, fallback между размерами изображения и повторные попытки при временных ошибках CDN.
- Автообновление из GitHub Releases с проверкой SHA-256 и перезапуском после установки.
- Нативное меню macOS и единый кроссплатформенный интерфейс на Linux/Windows.

> Скачивание треков и офлайн-файлы намеренно отсутствуют. Аудиопоток используется только в памяти; клиент предназначен исключительно для потокового прослушивания.

## Скриншоты

Актуальные скриншоты интерфейса `0.4.0`, снятые на Linux. Визуальная схема на macOS/Windows та же, кроме платформенного меню и оконного декора.

| Главная | Моя Волна |
| --- | --- |
| ![Главная](docs/screenshots/linux-home.png) | ![Моя Волна](docs/screenshots/linux-wave.png) |

| Поиск | Чарт |
| --- | --- |
| ![Поиск](docs/screenshots/linux-search.png) | ![Чарт](docs/screenshots/linux-chart.png) |

## Установка

Скачайте сборку для своей платформы из [последнего релиза](../../releases/latest):

| Платформа | Артефакт | Примечание |
| --- | --- | --- |
| macOS (Apple Silicon + Intel) | `yandexfast-macos-universal.dmg` | DMG с универсальным `YandexFast.app`, macOS 11.0+; ZIP также доступен |
| Linux (`x86_64`) | `yandexfast-linux-x86_64.tar.gz` | Один бинарник `yandexfast`; нужны стандартные ALSA/X11-библиотеки desktop Linux |
| Windows (`x86_64`) | `yandexfast-windows-x86_64.zip` | `yandexfast.exe` |

Подробная инструкция, в том числе про Gatekeeper/quarantine на macOS: [docs/installation.md](docs/installation.md).

## Автообновления

Начиная с `0.3.0`, приложение при запуске проверяет GitHub Releases, скачивает подходящий архив, сверяет SHA-256 с `SHA256SUMS.txt` и устанавливает обновление в фоне. В **Настройки → Обновления** есть статус, ручная проверка и кнопка перезапуска после установки.

- macOS обновляет целый `YandexFast.app` bundle.
- Linux и Windows заменяют текущий исполняемый файл, если он доступен для записи.
- Токен Яндекса, лайки, кэш обложек и настройки не передаются в GitHub и не входят в обновление.

## Горячие клавиши

| Действие | Сочетание |
| --- | --- |
| Пауза / продолжить | `Ctrl+Space` |
| Следующий / предыдущий трек | `Ctrl+→` / `Ctrl+←` |
| Перемотка ±10 секунд | `Ctrl+Shift+→` / `Ctrl+Shift+←` |
| Громкость | `Ctrl+↑` / `Ctrl+↓` |
| Mute / unmute | `Ctrl+M` |
| Shuffle | `Ctrl+Shift+S` |
| Repeat off → all → one | `Ctrl+Shift+R` |
| Главная / Волна / Коллекция / Чарт / Настройки | `Ctrl+1…5` |
| Лайк текущего трека | `Ctrl+L` |
| Радио по текущему треку | `Ctrl+T` |
| Поиск | `Ctrl+F` |
| Очередь | `Ctrl+Q` |
| Закрыть overlay | `Esc` |

На macOS дополнительно работают нативные `Cmd+Q`, `Cmd+W`, `Cmd+M`, `Cmd+H`, `Ctrl+Cmd+F` и стандартные команды редактирования.

## Бенчмарк и сравнение с официальным клиентом

Краткая сводка из [docs/benchmarks.md](docs/benchmarks.md), Linux VM без GPU/software rendering, не macOS runtime:

| Клиент / сценарий | RSS | CPU одного ядра |
| --- | ---: | ---: |
| Официальный клиент 5.131.0, окно входа | ~880.8 МиБ, 9 процессов | ~1.2–1.5% |
| YandexFast `0.4.0`, Главная после остановки воспроизведения | ~344 МиБ, 1 процесс | ~0.75% |
| YandexFast `0.4.0`, Волна играет, Auto→Эконом | ~344 МиБ | ~7.5% |
| YandexFast `0.4.0`, Волна играет, ручной режим «Полные» | ~348 МиБ | ~392% software rendering |

Официальный клиент `5.131.0` построен на Electron `38.2.2` / Chromium `140.0.7339.133` / Node.js `22.19.0` / V8 `14.0.365.4`. YandexFast использует Rust + GPUI и не несёт Chromium в дистрибутиве.

## Сборка из исходников

Требования: stable Rust 1.100+, системные библиотеки ALSA на Linux, Xcode Command Line Tools на macOS или MSVC Build Tools на Windows.

```bash
git clone https://github.com/yakushevhk/YandexMusic.git
cd YandexMusic
cargo build --release
./target/release/yandexfast   # Linux/macOS
```

Проверки перед отправкой изменений:

```bash
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --release --locked
```

## Документация

| Документ | Содержание |
| --- | --- |
| [docs/installation.md](docs/installation.md) | Установка релизов, macOS Gatekeeper, сборка |
| [docs/authentication.md](docs/authentication.md) | OAuth Device Flow и хранение токена |
| [docs/architecture.md](docs/architecture.md) | Модули, аудио, UI, потоки и зависимости |
| [docs/benchmarks.md](docs/benchmarks.md) | Методика и детальные замеры памяти/CPU/размера |
| [docs/verification.md](docs/verification.md) | Что проверено на каждой платформе, ограничения |
| [docs/troubleshooting.md](docs/troubleshooting.md) | Частые проблемы и диагностика |
| [CHANGELOG.md](CHANGELOG.md) | История версий |
| [SECURITY.md](SECURITY.md) | Политика безопасности |

## Статус проекта и ограничения

- Проект неофициальный и не связан с Яндексом.
- API может измениться в любой момент; воспроизведение и рекомендации зависят от доступности Яндекс Музыки в регионе аккаунта.
- Из функционала официального клиента пока не реализованы книги/подкасты, редакционные recap-карточки и полный набор editorial/AI-set фильтров; в Волне уже есть базовые станции настроения и жанра.
- Windows-сборка проверяется CI, но интерактивный UI там пока не проходил полную ручную регрессию.
- В VM без физического аудиовыхода можно проверить плеерную логику, но нельзя физически услышать звук.

## Вклад и лицензия

Правила участия: [CONTRIBUTING.md](CONTRIBUTING.md). Код распространяется под [MIT License](LICENSE).
