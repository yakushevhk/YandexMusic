<div align="center">

# YandexFast

**Неофициальный нативный десктоп-клиент Яндекс Музыки на Rust + GPUI**

[![CI](https://github.com/yakushevhk/YandexMusic/actions/workflows/ci.yml/badge.svg)](https://github.com/yakushevhk/YandexMusic/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/yakushevhk/YandexMusic?display_name=tag)](https://github.com/yakushevhk/YandexMusic/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

</div>

> **Правовой статус.** YandexFast — независимый open-source проект, не продукт Яндекса, не аффилирован с Яндексом и не одобрен им. «Яндекс Музыка», сервис, товарные знаки и контент принадлежат правообладателям. Код распространяется по MIT **as-is**. Проект не обходит DRM, региональные или сервисные ограничения и не предоставляет доступ к защищённой музыке без прав сервиса.

## Текущая версия

Актуальный релиз: **`v1.0.3`**. Текущий source tree дополнительно содержит post-release parity-closure, second-polish, re-audit remediation и DAY-AUDIT исправления: bounded observable player command/event queues, bounded audio seek ownership/cancellation, Chart fallback при canonical landing, release notes без `Unreleased`, исправления contrast/focus/tab-layout/toast-collision, per-account namespace для history/stats/recent-searches/positions/bookmarks с safe legacy migration, semantic footer/section controls, localized dynamic notices, bounded local import/cover reads и truthful inventory denominators. Accessibility roles/labels присутствуют в source; **AT-SPI runtime на текущей VM не проверялся** — `pyatspi`/`at-spi-bus-launcher` отсутствуют, поэтому прежние AT-SPI PASS-утверждения относятся к историческим датированным прогонам. Deterministic synthetic fixture покрывает локальные сценарии через loopback metadata/audio/cover endpoints без real-account writes.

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

## Blood-версия для macOS (нативная)

В каталоге [`blood/`](blood/) живёт второй клиент: полностью нативное приложение для macOS на языке Blood 0.0.28 и BloodKit (Metal/AppKit). Это не мокап — настоящий API, вход через официальный OAuth в браузере (Device Flow как запасной), поиск, библиотека, плейлисты/альбомы, контекстные меню, полноэкранный плеер, Now Playing/медиа-клавиши и стриминг через AVFoundation; токен переиспользуется у Rust-клиента, если он уже сохранён. Дизайн повторяет оригинальный клиент: чёрный фон, плавающая панель, сайдбар с жёлтым «солнцем», плеер-пилюля.

```bash
cd blood
export PATH="$HOME/.blood/bin:$PATH"
sh build.sh   # -> build/YandexMusic.app
open build/YandexMusic.app
```

Подробнее — архитектура, воркер на системном curl, подпись стримов, хранение токена и ограничения: [docs/blood.md](docs/blood.md).

Сравнение производительности Blood с официальным приложением (размер, запуск, CPU, память, FPS): [docs/blood-vs-official/README.md](docs/blood-vs-official/README.md).

## Вход в аккаунт и приватность

Рекомендуемый вход — OAuth Device Flow: нажмите **Войти**, откройте `https://ya.ru/device` на любом своём устройстве и введите одноразовый код из приложения. Не публикуйте этот код и никому не передавайте OAuth-токен.

- Токен хранится только локально: Linux `~/.config/yandexfast/token` с правами `0600`; пути macOS/Windows описаны в [docs/authentication.md](docs/authentication.md).
- Токен не записывается в `settings.json`, diagnostics, screenshots или логи приложения.
- Аудиопоток не сохраняется как offline download: streaming bytes остаются memory-only, а `~/.cache/yandexfast/audio` должен оставаться пустым.
- История, статистика, недавние поиски, закладки и позиции глав хранятся **по аккаунтам** в `~/.config/yandexfast/accounts/account-<uid>/` (Linux; аналогично config dir на macOS/Windows), а не в общих корневых файлах. При первом входе после обновления унаследованные root-файлы один раз копируются в namespace первого аккаунта; оригиналы сохраняются нетронутыми как приватный migration backup и никогда не загружаются вторым аккаунтом. Logout удаляет токен и очищает in-memory данные; per-account history остаётся до явной команды «Очистить историю». Подробнее: [docs/authentication.md](docs/authentication.md).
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
| Hotkeys/accessibility | canonical media/navigation keys, Ctrl hints, typing/focus/overlay guards; source roles/labels/Button semantics; AT-SPI/screen-reader runtime **not verified on current VM** (`pyatspi` absent) |
| Локализация | RU/EN/KK/UZ UI chrome; `scripts/check_i18n.py` проверяет полноту таблиц |
| Темы и адаптивность | dark/light; fresh closure captures at `900/1120/1440×800`, plus legacy `560×420` … `1920×1080` и scale-2 spot checks |

Свежая DAY-AUDIT synthetic performance comparison: [docs/DAY_AUDIT_2026-12-27.md](docs/DAY_AUDIT_2026-12-27.md).

Исторические owner-acceptance/owner-audit матрицы сохранены в `docs/OWNER_ACCEPTANCE_2026-12-27.md`, `docs/OWNER_AUDIT_*.md`, `docs/FINAL_RELEASE_AUDIT_2026-12-28.md` и `docs/AUDIT_FIXES4_2026-12-28.md`; их результаты относятся к датированным прогонам и не являются заявлением о текущем exhaustive UI-покрытии. **Честная текущая inventory-арифметика:** source extractor (`scripts/build_ui_inventory.py`) считает 178 `Button::new`/`ListItem::new`-совместимых source sites (171 baseline с stable IDs + 7 добавленных semantic controls), а отдельный счётчик (`additional_interactive_surface`) фиксирует 244 `.on_click`, 10 `InputState::new`, 4 `SliderState` поля (`volume`, `seek`, `eq_sliders` Vec, `eq_preamp`) и 7 `Slider::new`; полный уникальный denominator интерактивных элементов/состояний автоматически пока не определён. Последний независимый re-audit находится в `docs/audit-evidence/audit-fixes4-20261228/` (17 findings: 0 P0, 1 P1, 8 P2, 8 P3; direct controls initial full run 59/66, failed rows isolated 15/15 PASS — не единый clean run).


Исторический consolidated final release audit (датированный снимок, не текущая exhaustive-проверка): exact Linux release binary имел physical all-controls **254 PASS / 6 BLOCKED / 2 UNSUPPORTED / 0 FAIL/PARTIAL** из 262, dynamic local controls **33/33 PASS**, focused blocked-control loopback reaudit **13/13 PASS**, token-removal retry **3/3 PASS**, performance 1-vs-1000 PASS. Утверждение того отчёта о «zero control inventory dynamic/source-only gaps» относится к историческому 171-сайтовому Button/ListItem subset, а не к полному denominator интерактивных элементов. Dependency remediation того снимка зафиксировала zbus `6.9.0` и `5.19.1`; текущий `cargo audit` при этом остаётся red по `RUSTSEC-2026-0724` (см. выше) и release не является dependency-green. Отчёты сохранены как исторические: [docs/FINAL_RELEASE_AUDIT_2026-12-28.md](docs/FINAL_RELEASE_AUDIT_2026-12-28.md), [docs/LOCAL_VALIDATION_2026-12-28.md](docs/LOCAL_VALIDATION_2026-12-28.md).

Исторический focused visual-edge follow-up на exact Linux release binary: **30 PASS / 0 FAIL** из 30 строк для compact hero, clipped sidebar tooltip, localized long error/notice overlays и deterministic loading/missing cover states. Отчёт и real screenshots: [docs/VISUAL_EDGE_2026-12-27.md](docs/VISUAL_EDGE_2026-12-27.md), raw matrix в [docs/audit-evidence/visual-edge-20261227/visual-edge-matrix.md](docs/audit-evidence/visual-edge-20261227/visual-edge-matrix.md).

Историческая strict UI-parity matrix: [docs/UI_PARITY_AUDIT.md](docs/UI_PARITY_AUDIT.md) — `53 PASS / 3 BLOCKED / 2 UNSUPPORTED / 2 PARTIAL` из 60 строк. Историческая engineering-матрица: [docs/READY_MATRIX.md](docs/READY_MATRIX.md) — `174 PASS / 19 BLOCKED / 19 UNSUPPORTED / 7 PARTIAL / 0 FAIL` из 219 строк; её устаревшие сервисные availability labels reconcile-нуты в DAY-AUDIT. Исторический second manual physical matrix: `145 PASS / 6 PARTIAL / 6 BLOCKED / 5 UNSUPPORTED / 0 FAIL` из 162 строк; focused night-closure follow-up добавил deterministic shell `25 PASS / 2 PARTIAL / 1 UNSUPPORTED` из 28, search/deep-link `17 PASS / 1 PARTIAL` из 18 и search input-state `22 PASS / 1 PARTIAL` из 23 без FAIL. `PARTIAL`, `BLOCKED` и `UNSUPPORTED` не считаются parity.

Полный closure report: [docs/PARITY_CLOSURE_2026-12-26.md](docs/PARITY_CLOSURE_2026-12-26.md). Отдельный second-polish report с manual matrix, дефектами и evidence inventory: [docs/PARITY_POLISH_2026-12-26.md](docs/PARITY_POLISH_2026-12-26.md).

## Клавиатурная карта и доступность

Основные Linux/Windows клавиши (macOS использует Cmd вместо Ctrl там, где это OS shortcut):

| Клавиши | Действие |
|---|---|
| `Ctrl+1…6` | Home, Моя волна, Коллекция, Чарт, Настройки, Радиостанции |
| `Ctrl+F` / `Ctrl+K` | фокус поиска / command palette |
| `Ctrl+Q` | очередь |
| `Ctrl+Tab` | цикл фильтра поиска |
| `Tab` / `Shift+Tab` | deterministic traversal по основным shell controls; overlay/dialog constrains focus |
| `Space` или `K` | play/pause вне text input и focused logical control |
| `N` / `P`, `Ctrl+Right` / `Ctrl+Left` | next/previous track |
| `Right/Left` или `L/J`, `Ctrl+Shift+Right/Left` | seek ±15 секунд |
| `Up/Down`, `Ctrl+Up/Down` | volume/list ownership зависит от фокуса; root/global hotkeys не перехватывают slider/text editing |
| `M`, `S`, `R` | mute, shuffle, repeat |
| `F` / `D`, `Ctrl+L` / `Ctrl+T` | like/dislike текущего fixture/service track там, где действие разрешено |
| `W` | fullscreen Now Playing open/close |
| `Ctrl+Shift+M` | mini player |
| `Ctrl+B` | bookmark при поддерживаемом книжном playback |
| `Ctrl+[` / `Ctrl+]` | playback speed down/up |
| `Enter` / `Ctrl+Enter` / `Shift+Enter` | activate / play next / append queue для focused fixture row |
| `Menu` или `Shift+F10` | context menu focused row |
| `Escape` | close overlay/dialog/menu without resetting the underlying page |

Text inputs keep editing keys and OS shortcuts; global playback keys are intentionally gated while typing. Keyboard/focus behavior is covered by unit tests and X11/xdotool automation; Linux AT-SPI runtime verification is **blocked on this host** (`pyatspi` and `/usr/libexec/at-spi-bus-launcher` absent), and full Narrator/VoiceOver certification is not claimed.


## Честные ограничения

- Synthetic non-musical fixtures доказывают только local UI/transport/storage/error handling. Они **не доказывают** сервисный playback Яндекса.
- Protected music, DRM, token extraction, geo bypass, account mutations и private account details не используются и не публикуются.
- Live authorized comparison официального клиента на текущей VM region-blocked; официальный клиент показывает regional unavailability. Поэтому visual comparison опирается на легально доступные static resources/documentation/clean-room observations, а не на живой authorized playback.
- Catalog/search/Rotor metadata был доступен read-only в конкретном closure probe, но доступность зависит от аккаунта, региона и прав; service playback/lyrics/downloads остаются `BLOCKED`/`UNSUPPORTED` там, где это явно указано.
- Offline downloads не поддерживаются и не планируются как скрытая функция.
- Linux AT-SPI runtime subset не проверялся на текущей VM (нет `pyatspi`/`at-spi-bus-launcher`); freshest local evidence — X11/xdotool + OCR + Rust tests; полная Narrator/VoiceOver/physical screen-reader проверка не заявлена.
- Energy measurement на этой VM не поддерживается; никакие macOS/GPU numbers не экстраполируются из Linux software rendering.
- Dependency audit: `cargo audit --db <advisory-db> --no-fetch` still exits 1 on `RUSTSEC-2026-0724` affecting `zbus 5.19.1` (plus 8 unmaintained warnings). `zbus 6.9.0` is present in the lock, but `souvlaki 0.9.3` and other desktop dependencies still require `zbus ^5.15`; no ignore/suppression/patch is applied. The policy, upgrade blocker, required CI gate, and owner acceptance/expiry process are documented in [docs/dependency-security-policy.md](docs/dependency-security-policy.md).

## UI evidence

Все изображения ниже — fresh captures реального запущенного приложения на synthetic fixtures, без protected audio/artwork/account identifiers.

![Final home](docs/audit-evidence/final-release-20261228/geometry/dark/1024x800-home.png)
![Final compact home](docs/audit-evidence/final-release-20261228/geometry/dark/600x520-home.png)
![Final search](docs/audit-evidence/final-release-20261228/geometry/dark/1024x800-search.png)
![Account appearance light](docs/audit-evidence/day-audit-20261227/shell/shell-12a-account-appearance-light.png)
![Command palette](docs/audit-evidence/day-audit-20261227/shell/shell-13-command-palette.png)
![Final library](docs/audit-evidence/final-release-20261228/geometry/dark/1024x800-library.png)
![Album detail](docs/audit-evidence/day-audit-20261227/library/library-detail-01-album.png)
![Artist detail](docs/audit-evidence/day-audit-20261227/library/library-detail-02-artist.png)
![Podcast detail](docs/audit-evidence/day-audit-20261227/library/library-detail-03-podcast.png)
![Playlist detail controls](docs/audit-evidence/day-audit-20261227/library/library-14-playlist-detail-controls.png)
![Track modal](docs/audit-evidence/day-audit-20261227/library/library-20-track-modal.png)
![Final fixture playback](docs/audit-evidence/final-release-20261228/geometry/dark/1024-player-local-tone.png)
![Mouse drag seek](docs/audit-evidence/day-audit-20261227/player/player-04-mouse-drag-seek.png)
![Player more menu](docs/audit-evidence/day-audit-20261227/player/player-07-more-menu.png)
![Final queue](docs/audit-evidence/final-release-20261228/geometry/dark/1024-play-queue.png)
![Fullscreen hover controls](docs/audit-evidence/day-audit-20261227/player/player-14-fullscreen-hover-controls.png)
![Mini player](docs/audit-evidence/day-audit-20261227/player/player-16-mini-player.png)
![Final settings](docs/audit-evidence/final-release-20261228/geometry/dark/1024x800-settings.png)
![Final equalizer accessibility drag](docs/audit-evidence/final-release-20261228/accessibility-sliders/drag/eq-slider-drag-final.png)
![Hotkeys dialog](docs/audit-evidence/day-audit-20261227/settings/settings-03-hotkeys-dialog.png)
![Final responsive compact light](docs/audit-evidence/final-release-20261228/geometry/light/600x520-library.png)
![Responsive 1120 dark](docs/screenshots/second-polish-20261226/responsive-dark/responsive-1120-library-player.png)
![Final 1440 light home](docs/audit-evidence/final-release-20261228/geometry/light/1440x900-home.png)
![Redacted device sign-in](docs/screenshots/second-polish-20261226/auth/auth-02-device-code-redacted.png)
![Context menu/fullscreen before-after](docs/screenshots/second-polish-20261226/before-after-context-menu-fullscreen.png)
![Focused search delayed-query evidence](docs/screenshots/second-polish-20261226/night-closure/search/search-01-delayed-a-newer-b.png)
![Filter-specific empty state](docs/screenshots/second-polish-20261226/night-closure/search/search-06-tracks-filter-empty.png)
![Synthetic bookmark hotkey evidence](docs/screenshots/second-polish-20261226/night-closure/search/search-11b-nonmusic-bookmark-hotkey.png)
![Debouncing input state evidence](docs/screenshots/second-polish-20261226/night-closure/search-state/search/search-01b-new-query-immediate-debouncing-state.png)

Полный final-release набор captures, matrices, raw performance logs и checksums: [docs/audit-evidence/final-release-20261228/](docs/audit-evidence/final-release-20261228/). Предыдущий DAY-AUDIT набор: [docs/audit-evidence/day-audit-20261227/](docs/audit-evidence/day-audit-20261227/). Исторический second-polish набор: [docs/screenshots/second-polish-20261226/](docs/screenshots/second-polish-20261226/) и [docs/audit-evidence/second-polish-20261226/](docs/audit-evidence/second-polish-20261226/). Первый closure evidence set сохранён в [docs/screenshots/parity-closure-20261226/](docs/screenshots/parity-closure-20261226/) и [docs/audit-evidence/parity-closure-20261226/](docs/audit-evidence/parity-closure-20261226/). Legacy v1 walkthrough/seek captures сохранены в [docs/screenshots/v1/](docs/screenshots/v1/) для transport history, но не являются current-state evidence.

## Архитектура

- Rust + GPUI/gpui-kit native desktop UI, без Electron/Chromium.
- `rodio`/`cpal` audio backend; progressive network stream читается в memory-only buffer и поддерживает lazy seek/HTTP Range без файлового аудио-кэша.
- `reqwest` + `rustls` HTTP client с shared connection pool; OAuth Device Flow и bounded private token persistence.
- Linux MPRIS, macOS Now Playing/media keys, Windows SMTC, tray controls и global hotkeys — с platform capability guards.
- Локальные bounded private stores для settings/history/statistics/positions/bookmarks/recent searches.
- Synthetic UI harness использует X11/xdotool + OCR/pixels; исторический `ui_fixture_audit.py` имеет optional pyatspi branch, но на текущем VM AT-SPI недоступен и PASS не заявлялся.

Подробнее: [docs/architecture.md](docs/architecture.md).

## Benchmark methodology

Методика текущего closure probe:

1. Linux X11 software-rendering VM, один и тот же synthetic non-musical queue/artwork fixture.
2. Window mapping измеряется от spawn до появления X11 window; RSS/PSS читаются из `/proc`; CPU указан как **percent of one logical core**.
3. Scroll latency — upper bound input-to-first-changed X11 capture, потому что сам capture входит в measurement.
4. Нагрузки: Home idle, library scroll, fixture playing, fixture paused.
5. Официальный Electron client измерялся только в region-blocked unauthenticated idle состоянии; это **не** startup/playback parity и используется только как coarse resource reference.
6. Нативные macOS/Windows/GPU/energy numbers не выводятся из Linux VM.

Свежий final release probe на exact audited binary: startup-to-window `1.224–1.236s`; Home idle `200.8–201.6 MiB RSS / 154.8–155.6 MiB PSS / 0.6–0.8%` одного ядра; fixture playing `209.9–228.4/162.2–180.8 MiB / 4.37–5.16%`; paused `1.19–1.20%`; 1000-row scroll input-capture upper bound `221 ms p50 / 228 ms p95`. OWNER-AUDIT 2030 показал, что старый 32-key volume settle `1716–1809 ms` в основном отражал scripted per-process xdotool cadence (`~1.4–1.6s` dispatch) и measurement overhead; batch post-input terminal observation был только upper bound `110.6ms` baseline / `82.5ms` candidate, поэтому exact speed win не заявлен. Доказанный measurable результат оптимизации — сокращение redundant atomic settings writes `33→4` при terminal volume `100%`. Официальный client reference ограничен region-blocked idle и не является same-workload playback comparison. Свежие и исторические numbers: [docs/benchmarks.md](docs/benchmarks.md), [docs/OWNER_ACCEPTANCE_2026-12-27.md](docs/OWNER_ACCEPTANCE_2026-12-27.md), [docs/OWNER_AUDIT_2030_2026-12-27.md](docs/OWNER_AUDIT_2030_2026-12-27.md) и [docs/DAY_AUDIT_2026-12-27.md](docs/DAY_AUDIT_2026-12-27.md).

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
python3 scripts/fixture_performance_probe.py --binary target/release/yandexfast --out /tmp/yf-perf-1 --fixture-track-limit 1
python3 scripts/fixture_performance_probe.py --binary target/release/yandexfast --out /tmp/yf-perf-1000 --fixture-track-limit 1000
python3 scripts/ui_polish_audit.py --binary target/release/yandexfast --out /tmp/yf-polish --phase all
python3 scripts/ui_locale_visual_matrix.py --binary target/release/yandexfast --out /tmp/yf-locale-visual --widths 900,1120,1280,1440
python3 scripts/ui_owner_geometry_audit.py --binary target/release/yandexfast --out /tmp/yf-geometry
python3 scripts/ui_dynamic_local_controls_audit.py --binary target/release/yandexfast --output /tmp/yf-dynamic-local
python3 scripts/ui_token_removal_retry_audit.py --binary target/release/yandexfast --out /tmp/yf-token-retry
python3 scripts/build_ui_inventory.py --matrix /tmp/yf-polish/polish-matrix.json --runtime-root /tmp/yf-polish --out /tmp/yf-inventory.json
```

Fixture harness может использовать локальный loopback metadata/audio server, generated non-musical WAV/PCM tones и generated generic artwork. Для player/progressive transport harness поддерживает throttled range responses; для library scale `--fixture-track-limit` ограничен диапазоном 1…1000. Всё это isolated config/cache и fixture-only token string, не реальный аккаунт.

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
- [Final release audit](docs/FINAL_RELEASE_AUDIT_2026-12-28.md)
- [Third-party Rust license notices](THIRD_PARTY_LICENSES.html) — regenerate with `./scripts/generate-third-party-licenses.sh` (`cargo-about` required)
- [English documentation](docs/en/README.md)
