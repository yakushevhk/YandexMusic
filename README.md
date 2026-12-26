<div align="center">

# YandexFast

**Неофициальный нативный десктоп-клиент Яндекс Музыки на Rust + GPUI**

[![CI](https://github.com/yakushevhk/YandexMusic/actions/workflows/ci.yml/badge.svg)](https://github.com/yakushevhk/YandexMusic/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/yakushevhk/YandexMusic?display_name=tag)](https://github.com/yakushevhk/YandexMusic/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

</div>

> **Правовой статус.** YandexFast — независимый open-source проект, не продукт Яндекса, не аффилирован с Яндексом и не одобрен им. «Яндекс Музыка», сервис, товарные знаки и контент принадлежат правообладателям. Код распространяется по MIT **as-is**. Проект не обходит DRM, региональные или сервисные ограничения и не предоставляет доступ к защищённой музыке без прав сервиса.

## Текущая версия

`v1.0.3` — transport correctness patch поверх strict v1.0.x UI-parity этапа: duplicate/stale seek release не создаёт второй backend seek, pending seek не имеет timeout до реальной backend dispatch, monotonic seek revisions защищают latest target/crossfade/end-of-track от stale events, prepare error очищает stale target перед retry. Утверждённый desktop-дизайн и палитра не менялись. Насыщенный жёлто-красно-пурпурный фон «Моей волны» является intentional reference appearance и не затемняется.

## Скачать

Актуальные сборки публикуются на странице [GitHub Releases](https://github.com/yakushevhk/YandexMusic/releases):

| Платформа | Артефакт | Проверка публикации |
|---|---|---|
| Linux x86_64 | `yandexfast-linux-x86_64.tar.gz` | архив распаковывается, binary запускается на isolated synthetic fixture |
| macOS universal | `yandexfast-macos-universal.zip` / `.dmg` | universal binary, plist, ad-hoc signature, ZIP/DMG structure проверяются в release workflow |
| Windows x86_64 | `yandexfast-windows-x86_64.zip` | архив и manifest проверяются в release workflow |
| Контрольные суммы | `SHA256SUMS.txt` | обязательный artifact, сверяется перед публикацией |

Release workflow публикует ровно четыре platform-архива и `SHA256SUMS.txt`; временные manifest-файлы не входят в release. macOS-сборка **ad-hoc signed, но не notarized**. Полная интерактивная проверка macOS/Windows не заявляется без нативных машин; CI собирает и проверяет артефакты на всех трёх ОС.

## Что реализовано и проверено

| Область | Статус v1.0.3 |
|---|---|
| Desktop shell | нижний плеер занимает всю ширину под sidebar/content; canonical `204/72px` sidebar |
| Навигация | пять canonical пунктов, exact `192px` item geometry, `48px` rows, overlay shortcut badges без layout jumps |
| Player | один canonical timeline/seek: subtle full-height progress wash, hidden `4px` hover/focus strip, yellow progress, `12px` thumb, elapsed/duration popovers, mouse и keyboard seek; rapid pause/seek during loading сохраняет последнее user intent без restart; delayed pending seek не snapback-ится, duplicate release игнорируется, prepare retry не получает stale target |
| Queue | fullscreen очередь `Сейчас играет` / `Далее в очереди` на synthetic fixture |
| Fullscreen player | poster-centered layout; hover показывает canonical overlay controls |
| Home / «Моя волна» | hero `56vh` min `500px`, saturated flame, tabs «Для вас»/«Тренды», Wave settings sheet |
| Sound settings / EQ | right sheet `430px`, качество, collapsible EQ, 10 canonical frequency sliders |
| Collection | overview, liked tracks, drill-in tabs и synthetic local playback |
| Mini player | compact/expanded floating player; shared paused position/time совпадает с desktop/Wave на synthetic proof |
| Hotkeys/accessibility | canonical media/navigation keys, Ctrl hints, typing/focus/overlay guards, keyboard subset regression coverage |
| Локализация | RU/EN/KK/UZ UI chrome; `scripts/check_i18n.py` проверяет полноту таблиц |
| Темы и адаптивность | dark/light; captures `560×420` … `1920×1080`, `1x` и `2x` spot checks |

Свежая подробная матрица: [docs/UI_PARITY_AUDIT.md](docs/UI_PARITY_AUDIT.md). В ней `49 PASS / 9 BLOCKED / 2 UNSUPPORTED` из 60 проверенных UI-parity строк. Общая engineering-матрица проекта остаётся в [docs/READY_MATRIX.md](docs/READY_MATRIX.md): `164 PASS / 36 BLOCKED / 19 UNSUPPORTED / 0 FAIL` из 219 строк; внешние ограничения не превращаются в PASS.

## Честные ограничения

- Synthetic non-musical fixtures доказывают только local UI/transport/storage/error handling. Они **не доказывают** сервисный playback Яндекса.
- Live original comparison на текущей VM region-blocked. Сверка выполнялась по легально доступным static resources/documentation и clean-room extraction; proprietary code/assets/lyrics/audio не копировались.
- Catalog/search/Rotor/service playback/lyrics могут быть недоступны из-за внешних `451` и `403 no-rights`; эти области отмечены `BLOCKED`, а не выдаются за реализованные.
- Real account mutations, protected audio, DRM bypass, geo bypass и приватные account details не используются.
- Offline downloads не поддерживаются и не планируются как скрытая функция: streaming bytes остаются memory-only; `~/.cache/yandexfast/audio` должен оставаться пустым.
- Полная AT-SPI/Narrator/VoiceOver проверка не заявлена: keyboard/focus subset покрыт, но native assistive-technology stacks не проверялись.

## UI evidence

![Home / Моя волна](docs/screenshots/v1/11-home-for-you-1280x800.png)
![Before/after canonical seek](docs/screenshots/v1/before-after-seek-comparison.png)
![Canonical hover seek](docs/screenshots/v1/04-player-hover-timecodes-1280x800.png)
![Queue](docs/screenshots/v1/08-queue-overlay-1280x800.png)
![Wave settings](docs/screenshots/v1/10-wave-settings-panel-1280x800.png)
![Equalizer](docs/screenshots/v1/15-sound-settings-eq-1280x800.png)
![Responsive small viewport](docs/screenshots/v1/20-560x420-library-playing-nohover.png)
![Loading pause fix](docs/screenshots/v1/61-transport-loading-pause-after-v102.png)
![Loading seek fix](docs/screenshots/v1/63-transport-loading-seek-after-v102.png)
![Delayed pending seek survives timeout](docs/screenshots/v1/78-delayed-load-still-36-after-timeout-v103.png)
![Shared paused state in expanded mini](docs/screenshots/v1/88-mini-expanded-shared-paused-v103.png)

Короткий synthetic walkthrough: [walkthrough.mp4](docs/screenshots/v1/walkthrough.mp4). Дополнительные captures: [docs/screenshots/v1/](docs/screenshots/v1/) — все шесть viewport sizes, nohover/hover/Ctrl, mini player, fullscreen hover, RU/EN/KK/UZ, dark/light и scale-2.

## Сборка из исходников

Требуется актуальный stable Rust toolchain. Linux дополнительно использует системные зависимости GPUI/audio development packages; в CI это `libasound2-dev`, `libxkbcommon-dev`, `libxkbcommon-x11-dev`, `libxcb1-dev`, `libwayland-dev` и `libfontconfig1-dev`.

```bash
git clone https://github.com/yakushevhk/YandexMusic.git
cd YandexMusic
cargo build --release --locked
```

Debug run:

```bash
cargo run --locked
```

## Проверки

```bash
cargo fmt --check
python3 scripts/check_i18n.py
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings
cargo build --release --locked
```

Локальные regression tests используют synthetic non-musical/generated bytes и isolated config/cache. Они не требуют реального аккаунта и не воспроизводят защищённую музыку.

## Репозиторий документации

- [UI parity audit v1.x](docs/UI_PARITY_AUDIT.md)
- [Ready matrix](docs/READY_MATRIX.md)
- [Verification notes](docs/verification.md)
- [Changelog](CHANGELOG.md)
- [English documentation](docs/en/README.md)
