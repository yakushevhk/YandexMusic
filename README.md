<div align="center">

# YandexFast

**Неофициальный нативный десктоп-клиент Яндекс Музыки на Rust + GPUI**

[![CI](https://github.com/yakushevhk/YandexMusic/actions/workflows/ci.yml/badge.svg)](https://github.com/yakushevhk/YandexMusic/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/yakushevhk/YandexMusic?display_name=tag)](https://github.com/yakushevhk/YandexMusic/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

</div>

> **Правовой статус.** YandexFast — независимый open-source проект, не продукт Яндекса, не аффилирован с Яндексом и не одобрен им. «Яндекс Музыка», сервис, товарные знаки и контент принадлежат правообладателям. Код распространяется по MIT **as-is**. Проект не обходит DRM, региональные или сервисные ограничения и не предоставляет доступ к защищённой музыке без прав сервиса.

## Текущая версия

Актуальный релиз: **`v1.0.3`**. Текущий source tree дополнительно содержит post-release parity-closure и second-polish исправления: Chart не теряет треки при успешном canonical landing, встроенные release notes пропускают `Unreleased`, fullscreen queue не наезжает на обложку, Linux AT-SPI видит track/detail/hotkey rows как named actionable list items, settings/transport/filter switches публикуют descriptive names/`pressed` state, context-menu actions восстанавливают keyboard focus, nested queue/playlist controls не активируют parent row, System theme следует реальному system light/dark state, а deterministic fixture теперь покрывает album/artist/podcast/playlist detail и safe local mutations без real-account writes.

Насыщенный жёлто-красно-пурпурный фон «Моей волны» — intentional reference appearance; он не затемняется и не перекрашивается cover/mood palette.

## Скачать и установить

Актуальные сборки публикуются на странице [GitHub Releases](https://github.com/yakushevhk/YandexMusic/releases):

| Платформа | Артефакт | Статус публикации |
|---|---|---|
| Linux x86_64 | `yandexfast-linux-x86_64.tar.gz` | binary + README/LICENSE/Inter license; локально проверяется tar structure и SHA256 |
| macOS universal | `yandexfast-macos-universal.zip` / `.dmg` | universal binary, plist и ad-hoc signature проверяются в release workflow; **notarization отсутствует** |
| Windows x86_64 | `yandexfast-windows-x86_64.zip` | archive/manifest проверяются в release workflow; commercial signature отсутствует |
| Контрольные суммы | `SHA256SUMS.txt` | обязательный artifact, сверяется перед публикацией |

Короткая установка:

```bash
# Linux
tar -xzf yandexfast-linux-x86_64.tar.gz
sha256sum -c --ignore-missing SHA256SUMS.txt
./yandexfast
```

Подробные инструкции, первый запуск macOS/Windows и сборка из исходников: [docs/installation.md](docs/installation.md). Release workflow публикует ровно четыре platform-архива и `SHA256SUMS.txt`; временные manifest-файлы в release не входят. Полная интерактивная проверка macOS/Windows не заявляется без нативных машин.

## Вход в аккаунт и приватность

Рекомендуемый вход — OAuth Device Flow: нажмите **Войти**, откройте `https://ya.ru/device` на любом своём устройстве и введите одноразовый код из приложения. Не публикуйте этот код и никому не передавайте OAuth-токен.

- Токен хранится только локально: Linux `~/.config/yandexfast/token` с правами `0600`; пути macOS/Windows описаны в [docs/authentication.md](docs/authentication.md).
- Токен не записывается в `settings.json`, diagnostics, screenshots или логи приложения.
- Аудиопоток не сохраняется как offline download: streaming bytes остаются memory-only, а `~/.cache/yandexfast/audio` должен оставаться пустым.
- Локальные JSON stores bounded/private/atomic; corrupt files сохраняются в private backup вместо silent overwrite.
- Диагностический отчёт не содержит токен, историю, треки или персональные данные аккаунта.

## Что реализовано и проверено

| Область | Текущий статус |
|---|---|
| Desktop shell | нижний плеер занимает всю ширину под sidebar/content; canonical `204/72px` sidebar |
| Навигация | пять canonical пунктов, exact `192px` item geometry, `48px` rows, overlay shortcut badges без layout jumps |
| Player | один canonical timeline/seek: subtle full-height progress wash, hidden `4px` hover/focus strip, yellow progress, `12px` thumb, elapsed/duration popovers, mouse и keyboard seek; rapid pause/seek during loading сохраняет последнее user intent без restart |
| Queue | fullscreen очередь `Сейчас играет` / `Далее в очереди`; post-closure layout разделяет poster и queue panel |
| Fullscreen player | poster-centered layout; hover показывает canonical overlay controls |
| Home / «Моя волна» | hero `56vh` min `500px`, saturated flame, tabs «Для вас»/«Тренды», Wave settings sheet; canonical landing больше не отключает Chart fallback data |
| Sound settings / EQ | right sheet `430px`, качество, collapsible EQ, 10 canonical frequency sliders |
| Collection | overview, liked tracks, drill-in tabs, filter/sort controls и synthetic local playback |
| Catalog/detail read-only | owner-authorized read-only probe подтвердил search submit/filter/results modal, chart rows, playlist/album/artist detail navigation и library tabs по aggregate accessibility counts; protected playback исключён |
| Mini player | compact/expanded floating player; shared paused position/time совпадает с desktop/Wave на synthetic proof |
| Hotkeys/accessibility | canonical media/navigation keys, Ctrl hints, typing/focus/overlay guards; Linux AT-SPI exposes clickable track rows plus descriptive settings/transport toggle states |
| Локализация | RU/EN/KK/UZ UI chrome; `scripts/check_i18n.py` проверяет полноту таблиц |
| Темы и адаптивность | dark/light; fresh closure captures at `900/1120/1440×800`, plus legacy `560×420` … `1920×1080` и scale-2 spot checks |

Свежая подробная матрица: [docs/UI_PARITY_AUDIT.md](docs/UI_PARITY_AUDIT.md) — `53 PASS / 3 BLOCKED / 2 UNSUPPORTED / 2 PARTIAL` из 60 strict UI-parity строк. Общая engineering-матрица: [docs/READY_MATRIX.md](docs/READY_MATRIX.md) — `174 PASS / 19 BLOCKED / 19 UNSUPPORTED / 7 PARTIAL / 0 FAIL` из 219 строк. Отдельный second manual physical click/keyboard matrix: `145 PASS / 6 PARTIAL / 6 BLOCKED / 5 UNSUPPORTED / 0 FAIL` из 162 строк. Focused night-closure follow-up добавил deterministic shell `25 PASS / 2 PARTIAL / 1 UNSUPPORTED` из 28 и search/deep-link matrix `17 PASS / 1 PARTIAL` из 18 и search input-state matrix `22 PASS / 1 PARTIAL` из 23 без FAIL. `PARTIAL`, `BLOCKED` и `UNSUPPORTED` не считаются parity.

Полный closure report: [docs/PARITY_CLOSURE_2026-12-26.md](docs/PARITY_CLOSURE_2026-12-26.md). Отдельный second-polish report с manual matrix, дефектами и evidence inventory: [docs/PARITY_POLISH_2026-12-26.md](docs/PARITY_POLISH_2026-12-26.md).

## Честные ограничения

- Synthetic non-musical fixtures доказывают только local UI/transport/storage/error handling. Они **не доказывают** сервисный playback Яндекса.
- Protected music, DRM, token extraction, geo bypass, account mutations и private account details не используются и не публикуются.
- Live authorized comparison официального клиента на текущей VM region-blocked; официальный клиент показывает regional unavailability. Поэтому visual comparison опирается на легально доступные static resources/documentation/clean-room observations, а не на живой authorized playback.
- Catalog/search/Rotor metadata был доступен read-only в конкретном closure probe, но доступность зависит от аккаунта, региона и прав; service playback/lyrics/downloads остаются `BLOCKED`/`UNSUPPORTED` там, где это явно указано.
- Offline downloads не поддерживаются и не планируются как скрытая функция.
- Linux AT-SPI subset проверен pyatspi/xdotool; полная Narrator/VoiceOver/physical screen-reader проверка не заявлена.
- Energy measurement на этой VM не поддерживается; никакие macOS/GPU numbers не экстраполируются из Linux software rendering.

## UI evidence

Все изображения ниже — fresh captures реального запущенного приложения на synthetic fixtures, без protected audio/artwork/account identifiers.

![Home / Моя волна](docs/screenshots/second-polish-20261226/manual/shell/shell-01-initial-wave.png)
![Collapsed sidebar](docs/screenshots/second-polish-20261226/manual/shell/shell-02-sidebar-collapsed.png)
![Search navigation](docs/screenshots/second-polish-20261226/manual/shell/shell-04-nav-search.png)
![Account appearance light](docs/screenshots/second-polish-20261226/manual/shell/shell-12a-account-appearance-light.png)
![Command palette](docs/screenshots/second-polish-20261226/manual/shell/shell-13-command-palette.png)
![Library tracks](docs/screenshots/second-polish-20261226/manual/library/library-02-tab-tracks.png)
![Album detail](docs/screenshots/second-polish-20261226/manual/library/library-detail-01-album.png)
![Artist detail](docs/screenshots/second-polish-20261226/manual/library/library-detail-02-artist.png)
![Podcast detail](docs/screenshots/second-polish-20261226/manual/library/library-detail-03-podcast.png)
![Playlist detail controls](docs/screenshots/second-polish-20261226/manual/library/library-14-playlist-detail-controls.png)
![Track modal](docs/screenshots/second-polish-20261226/manual/library/library-20-track-modal.png)
![Fixture playback](docs/screenshots/second-polish-20261226/manual/player/player-01-fixture-playing.png)
![Mouse drag seek](docs/screenshots/second-polish-20261226/manual/player/player-04-mouse-drag-seek.png)
![Player more menu](docs/screenshots/second-polish-20261226/manual/player/player-07-more-menu.png)
![Queue overlay](docs/screenshots/second-polish-20261226/manual/player/player-10-queue-overlay.png)
![Fullscreen hover controls](docs/screenshots/second-polish-20261226/manual/player/player-14-fullscreen-hover-controls.png)
![Mini player](docs/screenshots/second-polish-20261226/manual/player/player-16-mini-player.png)
![Settings](docs/screenshots/second-polish-20261226/manual/settings/settings-01-top.png)
![Equalizer](docs/screenshots/second-polish-20261226/manual/settings/settings-02-eq-sliders.png)
![Hotkeys dialog](docs/screenshots/second-polish-20261226/manual/settings/settings-03-hotkeys-dialog.png)
![Responsive 900 light](docs/screenshots/second-polish-20261226/responsive-light/responsive-900-library-player.png)
![Responsive 1120 dark](docs/screenshots/second-polish-20261226/responsive-dark/responsive-1120-library-player.png)
![Responsive 1440 dark queue](docs/screenshots/second-polish-20261226/responsive-dark/responsive-1440-queue-player.png)
![Redacted device sign-in](docs/screenshots/second-polish-20261226/auth/auth-02-device-code-redacted.png)
![Context menu/fullscreen before-after](docs/screenshots/second-polish-20261226/before-after-context-menu-fullscreen.png)
![Focused search delayed-query evidence](docs/screenshots/second-polish-20261226/night-closure/search/search-01-delayed-a-newer-b.png)
![Filter-specific empty state](docs/screenshots/second-polish-20261226/night-closure/search/search-06-tracks-filter-empty.png)
![Synthetic bookmark hotkey evidence](docs/screenshots/second-polish-20261226/night-closure/search/search-11b-nonmusic-bookmark-hotkey.png)
![Debouncing input state evidence](docs/screenshots/second-polish-20261226/night-closure/search-state/search/search-01b-new-query-immediate-debouncing-state.png)

Полный second-polish набор captures и machine-readable manifests: [docs/screenshots/second-polish-20261226/](docs/screenshots/second-polish-20261226/) и [docs/audit-evidence/second-polish-20261226/](docs/audit-evidence/second-polish-20261226/). Первый closure evidence set сохранён в [docs/screenshots/parity-closure-20261226/](docs/screenshots/parity-closure-20261226/) и [docs/audit-evidence/parity-closure-20261226/](docs/audit-evidence/parity-closure-20261226/). Legacy v1 walkthrough/seek captures сохранены в [docs/screenshots/v1/](docs/screenshots/v1/) для transport history, но не являются current-state evidence.

## Архитектура

- Rust + GPUI/gpui-kit native desktop UI, без Electron/Chromium.
- `rodio`/`cpal` audio backend; progressive network stream читается в memory-only buffer и поддерживает lazy seek/HTTP Range без файлового аудио-кэша.
- `reqwest` + `rustls` HTTP client с shared connection pool; OAuth Device Flow и bounded private token persistence.
- Linux MPRIS, macOS Now Playing/media keys, Windows SMTC, tray controls и global hotkeys — с platform capability guards.
- Локальные bounded private stores для settings/history/statistics/positions/bookmarks/recent searches.
- Synthetic UI harness использует X11/xdotool и Linux AT-SPI (`pyatspi`) для фактических click/keyboard assertions.

Подробнее: [docs/architecture.md](docs/architecture.md).

## Benchmark methodology

Методика текущего closure probe:

1. Linux X11 software-rendering VM, один и тот же synthetic non-musical queue/artwork fixture.
2. Window mapping измеряется от spawn до появления X11 window; RSS/PSS читаются из `/proc`; CPU указан как **percent of one logical core**.
3. Scroll latency — upper bound input-to-first-changed X11 capture, потому что сам capture входит в measurement.
4. Нагрузки: Home idle, library scroll, fixture playing, fixture paused.
5. Официальный Electron client измерялся только в region-blocked unauthenticated idle состоянии; это **не** startup/playback parity и используется только как coarse resource reference.
6. Нативные macOS/Windows/GPU/energy numbers не выводятся из Linux VM.

Свежий second-polish release probe: startup-to-window `1.257s`; Home idle `206.1 MiB RSS / 159.2 MiB PSS / 1.20%` одного ядра; fixture playing `217.2/168.5 MiB / 5.57%`; paused `1.39%`; scroll first-change upper bound `220 ms`. Официальный client reference ограничен region-blocked idle и не является same-workload playback comparison. Свежие и исторические numbers: [docs/benchmarks.md](docs/benchmarks.md).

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
cargo build --release --locked --bin yandexfast
python3 scripts/ui_fixture_audit.py --scenario core --out /tmp/yf-ui-audit
python3 scripts/ui_fixture_audit.py --scenario auth --out /tmp/yf-auth-audit
python3 scripts/ui_fixture_audit.py --scenario responsive --theme dark --out /tmp/yf-responsive-dark
python3 scripts/ui_fixture_audit.py --scenario responsive --theme light --out /tmp/yf-responsive-light
python3 scripts/fixture_performance_probe.py --binary target/release/yandexfast --out /tmp/yf-performance
python3 scripts/ui_polish_audit.py --binary target/debug/yandexfast --out /tmp/yf-polish --phase all
```

UI harness использует generated non-musical tones/artwork и isolated config/cache. Он не требует реального аккаунта и не воспроизводит защищённую музыку. `scripts/real_readonly_probe.py` предназначен только для owner-authorized read-only metadata/navigation verification и по умолчанию blocked без явного `YANDEXFAST_ALLOW_REAL_READONLY_PROBE=1`.

## Документация

- [Parity closure report](docs/PARITY_CLOSURE_2026-12-26.md)
- [Second manual polish report](docs/PARITY_POLISH_2026-12-26.md)
- [UI parity audit v1.x](docs/UI_PARITY_AUDIT.md)
- [Ready matrix](docs/READY_MATRIX.md)
- [Verification notes](docs/verification.md)
- [Benchmarks](docs/benchmarks.md)
- [Architecture](docs/architecture.md)
- [Authentication/privacy](docs/authentication.md)
- [Installation](docs/installation.md)
- [Troubleshooting](docs/troubleshooting.md)
- [Changelog](CHANGELOG.md)
- [English documentation](docs/en/README.md)
