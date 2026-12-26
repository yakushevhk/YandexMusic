# YandexFast parity closure audit — 2026-12-26

Документ фиксирует независимый closure-pass по задаче `YANDEXMUSIC-PARITY-CLOSURE-2304`: реальный baseline, свежие executable evidence, исправленные дефекты, повторную матрицу и оставшиеся внешние ограничения. Это не заявление о полном сервисном parity: protected streaming, lyrics, subscriptions, DRM и account mutations остаются честно `BLOCKED`/`UNSUPPORTED`/`PARTIAL`.

## 1. Baseline и reference identity

| Объект | Проверенное значение |
|---|---|
| Repository | `yakushevhk/YandexMusic` |
| Baseline branch/tag | `main` = release `v1.0.3` |
| Baseline exact SHA | `4afbcc87286ccef0fb9e37e9c7bed7a129d4b078` |
| Audited source | baseline + parity-closure patch из этого PR; exact final SHA указывается в PR/final report, потому что self-referential SHA нельзя корректно записать внутрь того же commit |
| App version | `1.0.3` |
| Official Linux client update feed | `https://desktop.app.music.yandex.net/stable/latest-linux.yml` |
| Official client version/file | `5.133.2`, `Yandex_Music_amd64_5.133.2.deb`, size `93,919,270` bytes |
| Official `.deb` SHA256 | `5e26fe32548eb3f111fffe52b5612bf72cfab42b79eaec5988c8298bbe7e77af` |
| Official runtime build log | version `5.133.2`, build `5.133.2/858726efdc041e764f22fd8895e6e5b1e40b0e1b` |
| Test platform | Linux x86_64, X11 `2560×1920`, software-rendering VM (`/dev/dri` absent), PulseAudio socket available, no physical audio hardware (`/dev/snd` absent) |

Official client запускался легально из публичного `.deb`, без входа и без запуска protected music. На этой VM он показывает только regional unavailability; поэтому live authorized upstream comparison и upstream playback measurements глобально `BLOCKED`. Визуальные требования сверялись с уже легально доступными static resources/documentation/clean-room observations. Это ограничение не подменяется выдуманным parity.

## 2. Compliance boundary

Фактически применённые правила аудита:

- реальный owner-authorized credential оставался только в protected local store `~/.config/yandexfast/token` с mode `0600`; он не печатался, не копировался и не переносился;
- real account использовался только read-only для sign-in/navigation/catalog metadata; аудио не запускалось, likes/playlists/subscription/history не изменялись;
- никакие tokens/cookies/account identifiers/catalog titles/cover URLs/protected artwork/audio/lyrics не включены в опубликованные evidence;
- интерактивные player/state-changing проверки выполнены на locally generated synthetic non-musical WAV tones и generated PNG artwork;
- не выполнялись DRM bypass, token extraction, geo bypass, evasion, scraping protected music или reconstruction/transcription audio;
- publication evidence содержит synthetic metadata (`Synthetic Fixture`, `Synthetic Tone …`) или aggregate counts only.

## 3. Почему предыдущие PASS/BLOCKED claims были перепроверены

Старые документы утверждали широкую catalog/search/library недоступность `451`. Свежий owner-authorized read-only probe это опроверг для **metadata/navigation** в текущем account/region: search, chart, rotor settings/stations, library tabs и detail endpoints вернули HTTP 200/nonempty aggregate results. Поэтому матрицы не были скопированы вслепую: затронутые строки пересмотрены, часть переведена в scoped `PASS`, часть честно оставлена `PARTIAL`, а service playback/lyrics/mutations не были переоценены.

| Старый claim | Свежий результат | Корректировка |
|---|---|---|
| Search/catalog глобально blocked `451` | generic search submit вернул 40 accessible result list items; direct endpoint aggregate: 20 tracks, 10 albums, 10 artists, 4 playlists | rows 28/34 обновлены; 34 остаётся `PARTIAL`, потому что не все типы result activation исчерпывающе прокликаны |
| Suggest недоступен | `/search/suggest` HTTP 200, 16 aggregate suggestions | row 32 `PARTIAL`: endpoint доказан, live suggestion keyboard/mouse selection не доказана |
| Detail routes blocked | playlist detail opened with 24 list items; artist detail opened with 50 list items; album endpoint returned one volume/four tracks | rows 40/44/46 стали scoped `PASS`; action/mutation sub-controls остаются ограничены |
| Library grid tabs blocked | playlists 564, albums 41, artists 181, podcasts 194 clickable accessible nodes; tracks 26 list items | rows 74–78 стали scoped `PASS` для loading/navigation, не playback |
| Stations blocked | stations route 64 clickable nodes; direct endpoint 691 aggregate stations | row 130 scoped `PASS`; station playback по-прежнему не доказан |
| Wave settings blocked | `/rotor/wave/settings` HTTP 200, one context block/three restriction groups | row 32 в UI audit scoped `PASS` для metadata; playback не включён |

## 4. Найденные и исправленные дефекты

| # | Дефект | Как воспроизведён | Исправление | Regression/evidence |
|---|---|---|---|---|
| D1 | Chart page был пустым, когда canonical landing успешно загружался: `YandexClient::home()` возвращался раньше и не заполнял `chart` | real probe после исправления показывает 100 chart list items; до исправления страница Chart была пустой при nonempty direct endpoint | canonical home теперь дополнительно запрашивает chart и merge-ит его в `HomeData` | unit test `canonical_home_keeps_chart_tracks`; `real-readonly-probe.json` |
| D2 | Встроенные release notes показывали `Что нового в Unreleased` вместо последнего released version | before capture `before-release-notes-unreleased.png` | `latest_changelog()` пропускает heading `Unreleased` и выбирает первый numbered release | unit test `latest_changelog_skips_unreleased_section`; `before-after-release-notes.png` |
| D3 | Track rows визуально кликались, но Linux AT-SPI не видел их как accessible actionable rows | pyatspi tree не содержал list-item row actions | outer `ListItem` получил `Role::ListItem`, descriptive label и consolidated activation handler | core harness finds `Synthetic Fixture — Synthetic Tone Alpha` and opens track modal |
| D4 | Settings switches имели generic `Enabled`/`Disabled` names без useful control identity/state | AT-SPI snapshot содержал generic labels и не давал pressed state | `canonical_switch` получает descriptive localized label и `aria_toggled` | AT-SPI role `toggle button`, state transitions `False->True` / `True->False`; captures `25*` |
| D5 | После активации playback focus оставался на hero/row, поэтому plain `Space`/стрелки могли повторно активировать control вместо player transport | initial harness показал реактивацию hero вместо seek/pause | row/hero playback activation возвращает focus в root | core harness: pause freezes, forward seek moves, playback position advances |
| D6 | Fullscreen queue сжимал poster half-pane из-за flex shrink/min-width; artwork наезжал на заголовок и rows очереди | before capture `before-queue-layout-overlap.png` | primary now-playing pane стал fixed half-width `flex_shrink_0`; additional queue/lyrics panel получил `min_w_0` | unit invariant `now_playing_additional_panel_keeps_primary_half_width`; `before-after-queue-layout.png` |
| D7 | Auth harness ошибочно считал исчезновение exact label `Войти` успешным входом, хотя после cancel UI показывает `Повторить` | audit of manifest/screenshots: retry click был `False`, final capture оставался login screen | harness теперь explicitly проверяет `Повторить`, кликает её и ждёт main shell `Поиск` | `auth-01…05` captures и manifest |
| D8 | Shuffle/repeat/mute/like/dislike transport controls не публиковали toggled/pressed state assistive tree, хотя visual active state менялся | final settings tree показывал descriptive buttons без `pressed` state | transport controls получают `aria_toggled` по их semantic state | core harness проверяет `pressed` у shuffle/repeat/mute после keyboard activation |
| D9 | Full `cargo test` был недетерминирован из-за parallel race на process-wide mock API base | первый full run: `canonical_home_keeps_chart_tracks` получил 0 chart tracks, а local mock audio получил connection refused | tests, overriding API base, теперь используют один shared cfg(test)-mutex | targeted tests pass; final full suite result recorded in verification gates |

## 5. Интерактивная fixture matrix

`scripts/ui_fixture_audit.py` использует isolated config/cache, fake local device token `local-device-fixture-token`, generated WAV/PNG fixtures и no real network catalog dependency. Token string — не credential; он нужен только чтобы приложение вошло в deterministic local fixture mode.

Core scenario: **17 checks / 0 FAIL**, 39 sanitized captures and five AT-SPI tree snapshots. The fresh run exercised sidebar navigation, search empty/query/filter/Escape/retry, library tabs, accessible track-row modal, fixture playback start, pause freeze, keyboard seek, next/previous, shuffle/repeat/mute pressed-state exposure, Up/Down volume adjustment, queue overlay, fullscreen player and hover controls, mini-player return, Wave settings, player overflow, settings/EQ expansion, lite/crossfade/light-theme switch state transitions, advanced settings scrolling, hotkeys dialog and about dialog.

Auth scenario: **4 checks / 0 FAIL**, five captures. It proves login start, device-code screen with synthetic secret redaction, cancel, explicit retry activation and deterministic local success shell. No real account service is contacted in this scenario.

Important control-level results now proven by the final core run:

- fixture playback position advanced to `4.0` permille-equivalent slider units before pause; pause remained frozen at `14.11111111111111`; Right seek moved it to `361.22222222222223`;
- shuffle, repeat and mute expose `pressed` in AT-SPI after activation;
- volume Up increased the volume slider and volume Down decreased it;
- settings toggles expose localized descriptive names and state changes (`False->True`, `True->False`) instead of generic Enabled/Disabled labels.


## 6. Real read-only authorized probe

`scripts/real_readonly_probe.py` запускался с explicit `YANDEXFAST_ALLOW_REAL_READONLY_PROBE=1`. Он использует обычный protected local token store, но ничего из него не выводит. В JSON сохраняются только aggregate accessibility counts.

| Probe point | Aggregate result | Status |
|---|---:|---|
| Launch/window | window mapped | PASS |
| Home navigation | 48 clickable / 60 total nodes | PASS |
| Search submit | 40 list items / 231 clickable / 247 total | PASS |
| Search filter cycle | 20 list items / 46 clickable / 58 total | PASS |
| First search row single click | detail modal opened | PASS |
| Library Tracks | 26 list items / 45 clickable / 56 total | PASS |
| Library Playlists | 564 clickable / 578 total | PASS |
| Library Albums | 41 clickable / 53 total | PASS |
| Library Artists | 181 clickable / 193 total | PASS |
| Library Podcasts | 194 clickable / 206 total | PASS |
| Playlist large-card detail | opened; 24 detail list items | PASS |
| Album large-card detail | opened; 1 detail list item | PASS |
| Artist large-card detail | opened; 50 detail list items | PASS |
| Chart | 100 list items / 111 clickable / 122 total | PASS |
| Chart first row single click | detail modal opened | PASS |
| Stations | 64 clickable / 75 total | PASS |
| Wave page | 12 clickable / 23 total | PASS |
| Non-music page | 58 clickable / 72 total | PASS |
| Settings | 16 clickable / 27 total | PASS |

Direct endpoint aggregate probe: search HTTP 200 (`20/10/10/4` tracks/albums/artists/playlists), album detail HTTP 200 (`1` volume/`4` tracks), artist detail/tracks HTTP 200 (`10` tracks), playlist detail HTTP 200 (`2` probed playlists, `3` and `7` track refs), suggest HTTP 200 (`16` suggestions), wave settings HTTP 200 (`1` block/`3` groups), rotor stations HTTP 200 (`691` stations). Это metadata proof, не playback proof.

## 7. Responsive/theme/auth evidence

Responsive evidence was rerun after the final transport/accessibility patch in both themes. Each theme has **20 fresh captures**: initial loading/home plus `home`, `search`, `library/player`, `queue/player`, `now-playing` and `settings` at **900×800**, **1120×800** and **1440×800**. Both responsive runs pass fixture playback startup and resize completion: dark `position=4.0`, light `position=4.44444465637207`; both **0 FAIL**.

Light/dark evidence uses the same synthetic queue, generated artwork and local fixture account label. No protected music, account identifiers or external cover art appear. Auth evidence uses fixture transport and the visible device-code area is explicitly redacted in publication captures. Release-notes before/after and queue-layout before/after composites are matched-size PNGs in the evidence root.


## 8. Performance

Fresh release-binary probe (`target/release/yandexfast`, synthetic non-musical fixture, Linux X11 software VM) passed:

| Scenario | Result |
|---|---:|
| Startup to mapped X11 window | `1.249` seconds |
| Home idle | `205.9` MiB RSS / `158.9` MiB PSS / `0.79%` CPU of one core over 5 seconds |
| Library scroll burst | `223 ms` input-to-first-changed-capture upper bound; `207.4` MiB RSS / `160.4` MiB PSS / `39.16%` CPU of one core |
| Fixture playing | `216.5` MiB RSS / `167.7` MiB PSS / `4.97%` CPU of one core over 5 seconds |
| Fixture paused | `216.5` MiB RSS / `167.8` MiB PSS / `1.19%` CPU of one core over 5 seconds |

Official reference `5.133.2` on the same VM was measurable only in unauthenticated regional-unavailability idle state: 8 processes, `802.2` MiB RSS, `346.7` MiB PSS, `2.6%` CPU of one core over 5 seconds. Because the official client never reached authorized service UI here, this is only a coarse idle resource reference, not a meaningful same-workload startup/playback comparison. Energy measurement is `UNSUPPORTED` on this VM; no macOS/GPU values are inferred from Linux llvmpipe numbers.

Linux package/build check passed locally: release binary built with `cargo build --release --locked --bin yandexfast`; tar structure contains `./yandexfast`, `./README.md`, `./LICENSE`, `./Inter-LICENSE.txt`; local verification archive size `26,386,171` bytes, SHA256 `362b021e4d59b6fcb262e4e8e0e4cb9df63abbf28a0b10ef1ad77f860c089cf6`. This is a validation artifact hash, not a new published release hash.


## 9. Verification gates

| Gate | Result |
|---|---|
| `cargo fmt --check` | PASS |
| `python3 scripts/check_i18n.py` | PASS — `387` translated UI strings, `471` Kazakh entries, `471` Uzbek entries |
| `cargo test --locked` | PASS — `122 passed / 0 failed` |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo build --release --locked --bin yandexfast` | PASS |
| `git diff --check` | PASS |
| `bash -n scripts/*.sh` | PASS |
| Synthetic core UI/AT-SPI E2E | PASS — `17/17` checks, 39 captures |
| Synthetic auth UI E2E | PASS — `4/4` checks, redacted fixture-only device-code captures |
| Responsive dark/light UI E2E | PASS — both playback/resize checks pass at `900/1120/1440×800`, 20 captures per theme |
| Real read-only navigation/metadata probe | PASS — aggregate-only results in section 6 |
| Direct catalog endpoint metadata probe | PASS — HTTP 200/nonempty aggregate-only results in section 6 |
| Release performance probe | PASS — exact final release binary results in section 8 |
| Linux package structure + SHA256 verify | PASS — exact local validation archive structure and checksum recorded in `linux-package-check.json` |
| `cargo audit` | exit `0`; no vulnerability findings; 8 unmaintained-dependency warnings across 898 locked crates (`chrono`, `instant`, `paste`, `rustls-pemfile`, `ttf-parser`, `zbus_names`, `zvariant`, `zvariant_derive`) |


## 10. Оставшиеся BLOCKED / UNSUPPORTED / PARTIAL

| Категория | Текущее решение |
|---|---|
| Protected service playback | `BLOCKED`: не запускался и не доказывался; synthetic tones доказывают только local transport |
| Lyrics/word-sync against real service | `BLOCKED`: protected/service data не использовались |
| Likes/dislikes/playlist writes/rotor feedback on real account | `BLOCKED` для real account; локальные mutation logic tests остаются fixture/mock-only |
| Offline downloads | `UNSUPPORTED`: сознательно отсутствуют; memory-only streaming не является download |
| Native macOS/Windows interactive UI | `BLOCKED` на этой Linux VM; CI/build artifact checks не равны interactive parity |
| Narrator/VoiceOver/physical assistive technology | `PARTIAL`: Linux AT-SPI subset проверен, полные native screen-reader stacks нет |
| Suggest selection | `PARTIAL`: endpoint HTTP 200, но live keyboard/mouse selection не доказана |
| Search activation всех типов entities | `PARTIAL`: track modal proven; album/artist/playlist result activation не исчерпывающе прокликаны |
| Detail action buttons requiring service playback/mutations | `PARTIAL`/`BLOCKED` по строкам; visual shell не выдаётся за working service action |
| Energy measurement | `UNSUPPORTED` в этой VM: нет поддерживаемого power/energy interface |
| Official live authorized upstream comparison | `BLOCKED`: official client region-blocked на VM |

## 11. Evidence inventory

Machine-readable evidence хранится в `docs/audit-evidence/parity-closure-20261226/`:

- `manifest-core.json` — checks, click/key/capture records, stderr tail;
- `manifest-auth.json` — auth cancel/retry/success checks;
- `manifest-responsive-dark.json` / `manifest-responsive-light.json` — 900/1120/1440 captures and playback/resize checks;
- `real-readonly-probe.json` — aggregate-only real authorized navigation proof;
- `catalog-readonly-endpoint-probe.json` — aggregate-only endpoint proof;
- `performance-manifest.json` — release performance measurements.

Screenshots хранятся в `docs/screenshots/parity-closure-20261226/` и разбиты на `core/`, `auth/`, `responsive-dark/`, `responsive-light/`, `release-notes/` плюс matched before/after composites. Все current-state images свежие; старые `docs/screenshots/v1/` оставлены только как transport history и не используются как доказательство текущего состояния.
