# Бенчмарки и сравнение с официальным клиентом

Замеры ниже — не маркетинговые средние значения, а контрольные измерения текущей сборки в конкретной тестовой среде. Они нужны, чтобы видеть порядок потребления ресурсов и находить регрессии.

## Среда измерения

- Дата свежего second-polish замера: 26 декабря 2026; первый closure-замер выполнен в тот же день раньше, а более старые строки измерены 17–22 декабря 2026.
- ОС: Linux `x86_64`, X11 `2560×1920`, VM без `/dev/dri`; рендеринг идёт через программный `llvmpipe`.
- CPU/RAM: 8 логических ядер, 32 ГиБ RAM.
- Версия YandexFast: `1.0.3` + parity-closure/second-polish patches, exact release build из audited source tree; исторические строки `0.4.x`–`1.0.x` оставлены для сравнения.
- Версия официального клиента: `5.133.2`, публичный `Yandex_Music_amd64_5.133.2.deb`, SHA256 `5e26fe32548eb3f111fffe52b5612bf72cfab42b79eaec5988c8298bbe7e77af`.
- CPU указан в процентах одного логического ядра: `100%` означает один полностью занятый поток/ядро, а не всю систему. Для строк `0.4.4` используется instantaneous sampling по `/proc/<pid>/stat`; простой `ps %cpu` показывает cumulative average за всю жизнь процесса и после скролла/загрузки обманчиво завышен.
- RSS — суммарный resident memory всего дерева процессов; интервал замера — 5–8 секунд после стабилизации экрана.

Важно: это Linux-замер в software rendering. Он не является замером официального macOS-клиента на реальном Mac и не должен переноситься на GPU-системы напрямую.

## Стек официального клиента 5.133.2

Стек определён статически по официальным macOS/Linux артефактам без входа в аккаунт:

| Компонент | Версия / реализация |
| --- | --- |
| Оболочка | Electron `38.2.2` |
| Chromium | `140.0.7339.133` |
| Node.js | `22.19.0` |
| V8 | `14.0.365.4` |
| Автообновление | `electron-updater ~6.6.2`, provider `generic`, URL `https://desktop.app.music.yandex.net/stable/` |
| Прочие заметные зависимости | `electron-log`, `electron-store`, `node-cron`, `semver`, `uuid`, `file-type` |
| macOS framework'и в bundle | Electron Framework, Squirrel, Mantle, ReactiveObjC |

YandexFast, для сравнения, использует Rust + `gpui-kit`/GPUI для UI, `rodio`/`cpal` для аудио и `reqwest`/`rustls` для HTTP без встроенного Chromium.

## Размер дистрибутива

| Клиент | Артефакт | Скачиваемый размер | Установленный / распакованный размер |
| --- | --- | ---: | ---: |
| YandexFast `1.0.3` night-closure validation build | Linux tar.gz | `26,385,456` bytes / ~25.2 МиБ | extracted release binary `68,976,624` bytes / ~65.8 МиБ |
| Официальный клиент `5.133.2` | Linux amd64 deb | `93,919,270` bytes / ~89.6 МиБ | extracted `/opt/Яндекс Музыка` `352,626,653` bytes / ~336.3 МиБ |
| Официальный клиент `5.133.2` | macOS universal dmg | не измерялся на этой Linux VM | не измерялся на этой Linux VM |

Локальный Linux archive structure check прошёл: tar содержит нужные `./yandexfast`, `./README.md`, `./LICENSE`, `./Inter-LICENSE.txt`; SHA256 локального проверочного архива `dbc760b462e5e440ba72d1e5bd41ae31be0ff24d12a79fe143856b00f721076d`. Это не published-release hash, потому что audited source tree ещё не является release tag.

## Owner-acceptance замер exact final Linux release binary

Дата: 27 декабря 2026. Метод: synthetic non-musical fixture, isolated config/cache, loopback metadata/audio, X11 `1280×800`; RSS/PSS читаются из `/proc`, CPU — percent of one logical core. Machine-readable manifests/logs: `docs/audit-evidence/owner-acceptance-20261227/performance-1/` и `performance-1000/`.

| Metric | 1 fixture row | 1000 fixture rows |
|---|---:|---:|
| startup to mapped window, s | 1.226 | 1.224 |
| home idle RSS/PSS, MiB | 199.7/153.6 | 201.4/155.4 |
| home idle CPU, % one core | 0.79 | 1.00 |
| navigation input latency p50/p95/max ms | 93.5/154.7/154.7 | 151.1/242.8/242.8 |
| library scroll input-capture p50/p95/max ms | n/a | 214.0/219.0/219.0 |
| library scroll CPU, % one core | 40.1 (input with no scrollable rows) | 45.8 |
| playing RSS/PSS, MiB | 207.5/159.8 | 227.0/179.3 |
| playing CPU, % one core | 5.17 | 5.16 |
| paused RSS/PSS, MiB | 207.5/159.8 | 227.0/179.3 |
| paused CPU, % one core | 0.99 | 1.19 |
| 32-volume burst dispatch/settle ms | 1664/1716 | 1748/1809 |
| peak observed RSS/PSS MiB | 207.6/159.9 | 227.1/179.4 |

Linux validation archive for this audited binary: `26,466,662` bytes, SHA256 `cf744c9206bfd8798395b5644bbb49416309b5e790cc7c7d4892169f5b2b291c`; extracted binary `69,161,712` bytes, SHA256 `8440e9ecc886159fb3c7149539db4c943a15b9130c0dc7911c7d133bc00d8f8c`. The extracted package launched a real X11 window in `1.422s` and reached the synthetic fixture shell. This is a validation artifact, not a published release.

## OWNER-AUDIT 2030 latency decomposition and volume-write correction

Дата: 27 декабря 2026. Baseline — exact binary `8440e9ecc886159fb3c7149539db4c943a15b9130c0dc7911c7d133bc00d8f8c`; candidate — `af8e42830c5d77df1e69afa59657e4574babbd206cc8aaa8f26fa65458993b85`. Метод и raw JSON: [OWNER_AUDIT_2030_2026-12-27.md](OWNER_AUDIT_2030_2026-12-27.md) и `docs/audit-evidence/owner-audit-2030/`.

| Metric | baseline | candidate | interpretation |
|---|---:|---:|---|
| navigation post-input AT-SPI p50/p95, ms | 79.0/128.8 | 70.7/105.9 | noise-only comparison; navigation code unchanged, no speed-win claim |
| navigation post-input pixel p50/p95, ms | 52.9/118.9 | 58.1/141.8 | capture-dominated/noisy; no speed-win claim |
| no-op image capture p50/p95, ms | 162.9/180.3 | 162.8/194.5 | capture cost explains much of old pixel latency |
| 32 separate xdotool processes dispatch, ms | 1592.2 | 1447.5 | harness scripting cadence, not app queue latency |
| one batched xdotool process dispatch, ms | 64.4 | 34.5 | lower bound for scripted input delivery in same harness |
| batch post-input terminal-volume upper bound, ms | 110.6 | 82.5 | observation upper bound including AT-SPI query completion, not exact app latency |
| settings.json atomic replacements in batched burst | 33 | 4 | direct write-amplification reduction after boundary no-op fix |
| settings.json atomic replacements in separate-process burst | 33 | 4 | same reduction independent of input cadence |
| final volume | 100% | 100% | PASS |

Исторические строки `32-volume burst dispatch/settle` выше остаются raw harness observations, но их нельзя интерпретировать как app-side queue latency: separate-process xdotool cadence уже занимает примерно `1.4–1.6s`. Exact end-to-end speed win для candidate не заявлен; доказанный результат — устранение redundant boundary writes и сохранение terminal volume/transport regressions.

## Свежий DAY-AUDIT замер exact final Linux release binary

Дата: 27 декабря 2026. Метод: synthetic non-musical fixture, isolated config/cache, loopback metadata/audio, X11 `1280×800`; RSS/PSS читаются из `/proc`, CPU — percent of one logical core. Machine-readable manifests: `docs/audit-evidence/day-audit-20261227/performance-manifest-1.json` и `performance-manifest-1000.json`.

| Metric | 1 fixture row | 1000 fixture rows |
|---|---:|---:|
| startup to mapped window, s | 1.230 | 1.228 |
| home idle RSS/PSS, MiB | 199.5/153.4 | 200.2/154.2 |
| home idle CPU, % one core | 0.99 | 0.60 |
| navigation latency p50/p95/max ms | 129.9/183.1/183.1 | 94.5/205.3/205.3 |
| library scroll capture p50/p95/max ms | n/a | 224.0/243.0/243.0 |
| library scroll CPU, % one core | 48.14 (input with no scrollable rows) | 53.74 |
| playing RSS/PSS, MiB | 210.2/162.5 | 215.0/167.3 |
| playing CPU, % one core | 5.77 | 5.77 |
| paused RSS/PSS, MiB | 210.3/162.5 | 215.0/167.3 |
| paused CPU, % one core | 1.39 | 1.39 |
| 32-volume burst dispatch/settle ms | 1725/1785 | 1574/1632 |
| peak observed RSS/PSS MiB | 210.3/162.5 | 215.0/167.3 |

Linux validation archive for this audited binary: `26,422,690` bytes, SHA256 `a2783aa3c0ba1d45053efb66c92c1a09d3c090d42ea6e37520c408341263fc11`; extracted binary `69,058,288` bytes, SHA256 `ea8aa3e4821abc472cc538bca90a6c2dc5ed2b6228bd2d960ea845d23598a07f`. This is a validation artifact, not a published release.

## Свежий second-polish замер YandexFast 1.0.3 + parity/second-polish patches

Метод: exact release binary после второго polish-pass, corrected synthetic non-musical fixture, isolated config/cache, X11 `1280×800`; RSS/PSS читаются из `/proc` по дереву процессов, CPU — percent of one logical core. Полный machine-readable manifest: `docs/audit-evidence/second-polish-20261226/performance-manifest.json`.

| Сценарий | Процессы | RSS | PSS | CPU | Дополнительно |
| --- | ---: | ---: | ---: | ---: | --- |
| Startup to mapped X11 window | 1 | — | — | — | `1.257` секунды |
| Home idle, 5 секунд | 1 | `206.1` МиБ | `159.2` МиБ | `1.20%` одного ядра | synthetic local fixture shell |
| Library scroll burst | 1 | `207.3` МиБ | `160.3` МиБ | `52.41%` одного ядра | input-to-first-changed capture upper bound `220 ms`; capture cost включён |
| Fixture playing, 5 секунд | 1 | `217.2` МиБ | `168.5` МиБ | `5.57%` одного ядра | generated non-musical WAV only |
| Fixture paused, 5 секунд | 1 | `217.2` МиБ | `168.5` МиБ | `1.39%` одного ядра | generated non-musical WAV only |

Scroll CPU вырос относительно первого closure probe потому что corrected fixture теперь классифицирует music tracks как music и detail/list data richer; это тот же метод и тот же host, но не официальный same-workload comparison. Официальный reference limitation ниже не изменился.

## Первый closure-замер YandexFast 1.0.3 + parity patch

Метод: exact release binary, synthetic non-musical fixture, isolated config/cache, X11 `1280×800`; RSS/PSS читаются из `/proc` по дереву процессов, CPU — percent of one logical core. Полный machine-readable manifest первого closure probe: `docs/audit-evidence/parity-closure-20261226/performance-manifest.json`.

| Сценарий | Процессы | RSS | PSS | CPU | Дополнительно |
| --- | ---: | ---: | ---: | ---: | --- |
| Startup to mapped X11 window | 1 | — | — | — | `1.249` секунды |
| Home idle, 5 секунд | 1 | `205.9` МиБ | `158.9` МиБ | `0.79%` одного ядра | synthetic local fixture shell |
| Library scroll burst | 1 | `207.4` МиБ | `160.4` МиБ | `39.16%` одного ядра | input-to-first-changed capture upper bound `223 ms`; capture cost включён |
| Fixture playing, 5 секунд | 1 | `216.5` МиБ | `167.7` МиБ | `4.97%` одного ядра | generated non-musical WAV only |
| Fixture paused, 5 секунд | 1 | `216.5` МиБ | `167.8` МиБ | `1.19%` одного ядра | generated non-musical WAV only |

Reference comparison: официальный Electron client `5.133.2` на той же VM в unauthenticated regional-unavailability idle состоянии занимал 8 процессов, `802.2` МиБ RSS, `346.7` МиБ PSS и `2.6%` одного ядра за 5 секунд. Это только coarse idle resource reference: официальный клиент не дошёл до authorized service UI из-за regional block, поэтому startup/playback/resource parity по одинаковому контенту честно `BLOCKED`, а не экстраполируется. Machine-readable reference: `docs/audit-evidence/parity-closure-20261226/official-region-blocked-reference.json`.

## Потребление ресурсов в Linux VM

| Сценарий | Процессы | RSS | CPU |
| --- | ---: | ---: | ---: |
| Официальный клиент `5.131.0`, окно входа, без аккаунта | 9 | ~880.8 МиБ | ~1.2–1.5% |
| YandexFast `0.9.2` exact final local release, «Моя Волна» играет FLAC progressive stream, `Авто`→`Эконом` на software rendering, окно 1320×860 | 1 | ~398.8 МиБ | ~18.36% одного ядра |
| YandexFast `0.9.2` exact final local release, «Моя Волна» на паузе после визуально подтверждённой паузы, `Авто`→`Эконом` на software rendering, окно 1320×860 | 1 | ~398.8 МиБ | ~2.39% одного ядра |
| YandexFast `0.9.1` exact final local release, «Моя Волна» играет progressive stream, `Авто`→`Эконом` на software rendering после исправления плавности, окно 1320×860 | 1 | ~295.6 МиБ | ~14.18% одного ядра |
| YandexFast `0.9.1` exact final local release, «Моя Волна» на паузе после стабилизации, `Авто`→`Эконом` на software rendering, окно 1320×860 | 1 | ~295.6 МиБ | ~1.16% одного ядра |
| YandexFast `0.9.1` feature-identical pre-version local release, «Моя Волна» играет progressive stream, ручной живой `Баланс` на software rendering после исправления плавности, окно 1320×860 | 1 | ~321.6 МиБ | ~472.5% одного ядра |
| YandexFast `0.9.1` feature-identical pre-version local release, «Моя Волна» на паузе после стабилизации, ручной `Баланс` на software rendering, окно 1320×860 | 1 | ~321.6 МиБ | ~2.0% одного ядра |
| YandexFast `0.9.0` final-feature local release до последнего resilience-only rebuild, авторизованная Home idle после стабилизации большого аккаунта, окно 1320×860 | 1 | ~291.3 МиБ | ~0.7% одного ядра |
| YandexFast `0.9.0` exact final local release, «Моя Волна» открыта и progressive stream играет, `Авто`→`Эконом`, окно 1320×860 | 1 | ~303.5 МиБ | ~11.7% одного ядра |
| YandexFast `0.9.0` final-feature local release до последнего resilience-only rebuild, «Моя Волна» играет progressive stream, ручной живой `Баланс` на software rendering, окно 1320×860 | 1 | ~298.8 МиБ | ~547.1% одного ядра |
| YandexFast `0.9.0` exact final local release, «Моя Волна» на паузе после стабилизации, окно 1320×860 | 1 | ~303.5 МиБ | ~1.5% одного ядра |
| YandexFast `0.3.0`, экран входа, без аккаунта | 1 | ~155 МиБ | ~1–2% |
| YandexFast `0.4.0`, авторизованная Главная после остановки воспроизведения, окно 1920×1015 | 1 | ~344 МиБ | ~0.75% |
| YandexFast `0.4.0`, «Моя Волна» играет, `Авто` → `Эконом` на software rendering, окно 1920×1015 | 1 | ~344 МиБ | ~7.5% |
| YandexFast `0.4.0`, «Моя Волна» играет, ручной режим `Полные`, окно 1920×1015 | 1 | ~348 МиБ | ~392% |
| YandexFast `0.4.3`, авторизованная Главная idle после стабилизации (старая методика `ps`) | 1 | ~225 МиБ | ~0.2% |
| YandexFast `0.4.3`, «Моя Волна» играет, `Авто` → `Эконом` на software rendering (старая методика `ps`) | 1 | ~308 МиБ | ~6.2% |
| YandexFast `0.4.4`, авторизованная Главная idle после стабилизации, instantaneous CPU | 1 | ~231 МиБ | ~0.3% |
| YandexFast `0.4.4`, «Моя Волна» играет progressive stream, `Авто` → `Эконом` на software rendering, instantaneous CPU | 1 | ~324 МиБ | ~8.8% |
| YandexFast `0.5.0`, «Моя Волна» играет progressive stream, статичная baked scene, `Баланс` на software rendering, окно 1320×860 | 1 | ~238 МиБ | ~21.8% одного ядра после прогрева |
| YandexFast `0.6.1`, «Моя Волна» играет progressive stream, `Авто` → `Эконом` на software rendering, окно 1600×1300 | 1 | ~357 МиБ | ~26.3% одного ядра |
| YandexFast `0.6.1`, «Моя Волна» играет progressive stream, живой фон `Баланс` на software rendering, окно 1600×1300 | 1 | ~362 МиБ | ~208.7% одного ядра |
| YandexFast `0.6.2` release, «Моя Волна» играет progressive stream, `Авто` → `Эконом` на software rendering, окно 2200×1856 | 1 | ~314 МиБ | ~40.7% одного ядра |
| YandexFast `0.6.2` release, «Моя Волна» играет progressive stream, живой фон `Баланс` на software rendering, окно 2200×1856 | 1 | ~326 МиБ | ~336.6% одного ядра |
| YandexFast `0.6.3` release, «Моя Волна» играет progressive stream, `Авто` → `Эконом` на software rendering, окно 1720×1300 | 1 | ~348 МиБ | ~27.3% одного ядра |
| YandexFast `0.6.3` release, «Моя Волна» играет progressive stream с karaoke, живой фон `Баланс` на software rendering, окно 1720×1300 | 1 | ~349 МиБ | ~208.8% одного ядра |
| YandexFast `0.6.4` release, «Моя Волна» играет progressive stream, `Авто` → `Эконом` на software rendering после стабилизации, окно 1680×1240 | 1 | ~329.1 МиБ | ~23.4% одного ядра |
| YandexFast `0.6.4` release, «Моя Волна» играет progressive stream с karaoke, живой фон `Баланс` на software rendering, окно 1680×1240 | 1 | ~329.1 МиБ | ~184.2% одного ядра |
| YandexFast `0.6.5` release, новая центральная «Моя Волна» играет progressive stream, `Авто` → `Эконом` на software rendering после стабилизации, окно 1680×1240 | 1 | ~312.2 МиБ | ~25.0% одного ядра |
| YandexFast `0.6.5` release, новая центральная «Моя Волна» играет progressive stream, живой фон `Баланс` на software rendering, окно 1680×1240 | 1 | ~316.5 МиБ | ~193.5% одного ядра |
| YandexFast `0.6.6` release, «Моя Волна» играет progressive stream, `Авто` → `Эконом` на software rendering после стабилизации, окно 1680×1240 | 1 | ~262.5 МиБ | ~22.6% одного ядра |
| YandexFast `0.6.6` release, «Моя Волна» играет progressive stream, живой фон `Баланс` на software rendering, окно 1680×1240 | 1 | ~310.5 МиБ | ~210.0% одного ядра |
| YandexFast `0.6.6` release, авторизованная Главная на паузе после стабилизации | 1 | ~327.7 МиБ | ~0.9% одного ядра |
| YandexFast `0.6.6` release, авторизованная Главная idle без текущего трека | 1 | ~297.1 МиБ | ~0.8% одного ядра |
| YandexFast `0.6.7` release, авторизованная Главная idle без текущего трека, окно 1920×1480 | 1 | ~318.9 МиБ | ~0.4% одного ядра |
| YandexFast `0.6.8` release, авторизованная Главная idle после стабилизации, окно 1680×1240 | 1 | ~290.3 МиБ | ~0.5% одного ядра |
| YandexFast `0.6.8` release, «Моя Волна» играет progressive stream, `Авто` → `Эконом` на software rendering после стабилизации, окно 1680×1240 | 1 | ~314.2 МиБ | ~27.1% одного ядра |
| YandexFast `0.6.8` release, «Моя Волна» на паузе после стабилизации, окно 1680×1240 | 1 | ~314.2 МиБ | ~1.3% одного ядра |
| YandexFast `0.6.9` release, авторизованная Home idle после стабилизации, окно 1280×800 | 1 | ~269.3 МиБ | ~0.8% одного ядра |
| YandexFast `0.6.9` release, «Моя Волна» играет progressive stream после стабилизации, окно 1280×800 | 1 | ~287.1 МиБ | ~19.6% одного ядра |
| YandexFast `0.6.9` release, «Моя Волна» на паузе после стабилизации, окно 1280×800 | 1 | ~287.1 МиБ | ~2.1% одного ядра |
| YandexFast `0.7.0` release, светлая тема, авторизованная Home idle после стабилизации, окно 1280×800 | 1 | ~275.1 МиБ | ~0.6% одного ядра |
| YandexFast `0.7.0` release, светлая тема, «Моя Волна» играет progressive stream с synced lyrics после стабилизации, окно 1280×800 | 1 | ~289.3 МиБ | ~18.9% одного ядра |
| YandexFast `0.7.0` release, светлая тема, «Моя Волна» на паузе после стабилизации, окно 1280×800 | 1 | ~289.3 МиБ | ~1.2% одного ядра |
| YandexFast `0.7.1` release, светлая тема, авторизованная Home idle после чистого запуска и стабилизации, окно 1280×800 | 1 | ~273.5 МиБ | ~0.6% одного ядра |
| YandexFast `0.7.1` release, светлая тема, «Моя Волна» играет progressive stream с synced lyrics после стабилизации, окно 1280×800 | 1 | ~361.8 МиБ | ~13.4% одного ядра |
| YandexFast `0.7.1` release, светлая тема, «Моя Волна» на паузе после стабилизации, окно 1280×800 | 1 | ~361.8 МиБ | ~1.4% одного ядра |
| YandexFast `0.7.2` release, светлая тема, авторизованная Home idle после чистого запуска и стабилизации, окно 1280×800 | 1 | ~276.5 МиБ | ~0.4% одного ядра |
| YandexFast `0.7.2` release, светлая тема, «Моя Волна» играет progressive stream с synced lyrics после стабилизации, окно 1280×800 | 1 | ~331.3 МиБ | ~15.3% одного ядра |
| YandexFast `0.7.2` release, светлая тема, «Моя Волна» на паузе после стабилизации, окно 1280×800 | 1 | ~331.3 МиБ | ~1.1% одного ядра |
| YandexFast `0.7.3` release, светлая тема, авторизованная Home idle после чистого запуска и стабилизации, окно 1280×800 | 1 | ~280.4 МиБ | ~0.4% одного ядра |
| YandexFast `0.7.3` release, светлая тема, «Моя Волна» играет progressive stream без karaoke после стабилизации, окно 1280×800 | 1 | ~294.6 МиБ | ~10.4% одного ядра |
| YandexFast `0.7.3` release, светлая тема, «Моя Волна» на паузе после стабилизации, окно 1280×800 | 1 | ~294.6 МиБ | ~1.2% одного ядра |
| YandexFast `0.7.4` release, светлая тема, авторизованная Home idle после чистого запуска и стабилизации, окно 1280×800 | 1 | ~280.3 МиБ | ~0.3% одного ядра |
| YandexFast `0.7.4` release, светлая тема, «Моя Волна» играет progressive stream после стабилизации, `Авто`→`Эконом`, окно 1280×800 | 1 | ~304.5 МиБ | ~8.0% одного ядра |
| YandexFast `0.7.4` release, светлая тема, «Моя Волна» на паузе после стабилизации, окно 1280×800 | 1 | ~304.5 МиБ | ~1.0% одного ядра |
| YandexFast `0.7.4` release, «Моя Волна» играет progressive stream, ручной живой `Баланс` на software rendering, окно 1280×800 | 1 | ~308.7 МиБ | ~66.1% одного ядра |
| YandexFast `0.7.5` release, светлая тема, авторизованная Home idle после чистого запуска и стабилизации, окно 1280×800 | 1 | ~288.6 МиБ | ~0.4% одного ядра |
| YandexFast `0.7.5` release, светлая тема, «Моя Волна» играет progressive stream после стабилизации, `Авто`→`Эконом`, окно 1280×800 | 1 | ~314.1 МиБ | ~8.6% одного ядра |
| YandexFast `0.7.5` release, светлая тема, «Моя Волна» на паузе после стабилизации, `Авто`→`Эконом`, окно 1280×800 | 1 | ~314.1 МиБ | ~0.8% одного ядра |
| YandexFast `0.7.5` release, «Моя Волна» играет progressive stream, ручной живой `Баланс` на software rendering, окно 1280×800 | 1 | ~327.3 МиБ | ~64.8% одного ядра |
| YandexFast `0.7.5` release, «Моя Волна» на паузе, ручной живой `Баланс` на software rendering, окно 1280×800 | 1 | ~327.4 МиБ | ~23.6% одного ядра |
| YandexFast `0.7.6` release, тёмная тема, авторизованная Home idle после чистого запуска и стабилизации, окно 1280×800 | 1 | ~281.0 МиБ | ~0.2% одного ядра |
| YandexFast `0.7.6` release, тёмная тема, «Моя Волна» играет progressive stream после стабилизации, `Авто`→`Эконом`, окно 1280×800 | 1 | ~268.4 МиБ | ~8.5% одного ядра |
| YandexFast `0.7.6` release, тёмная тема, «Моя Волна» на паузе после стабилизации, `Авто`→`Эконом`, окно 1280×800 | 1 | ~268.9 МиБ | ~1.2% одного ядра |
| YandexFast `0.7.6` release, «Моя Волна» играет progressive stream, ручной живой `Баланс` на software rendering, окно 1280×800 | 1 | ~296.1 МиБ | ~252.9% одного ядра |
| YandexFast `0.7.7` release, тёмная тема, авторизованная Home idle после чистого запуска и стабилизации, окно 1280×800 | 1 | ~279.5 МиБ | ~0.6% одного ядра |
| YandexFast `0.7.7` release, «Моя Волна» играет progressive stream после стабилизации, `Авто`→`Эконом`, окно 1280×800 | 1 | ~287.2 МиБ | ~19.0% одного ядра |
| YandexFast `0.7.7` release, «Моя Волна» играет progressive stream, ручной живой `Баланс` на software rendering, окно 1280×800 | 1 | ~281.0 МиБ | ~523.8% одного ядра |
| YandexFast `0.7.7` release, «Моя Волна» на паузе, ручной живой `Баланс` на software rendering, окно 1280×800 | 1 | ~289.9 МиБ | ~381.5% одного ядра |
| YandexFast `0.7.7` release, стартовый экран «Моей Волны», ручной живой `Баланс` на software rendering, окно 1280×800 | 1 | ~262.4 МиБ | ~348.7% одного ядра |
| YandexFast `0.7.8` release, светлая тема, авторизованная Home idle после чистого запуска и стабилизации, окно 1280×800 | 1 | ~285.2 МиБ | ~0.4% одного ядра |
| YandexFast `0.7.8` release, «Моя Волна» играет progressive stream после стабилизации, `Авто`→`Эконом`, окно 1280×800 | 1 | ~317.4 МиБ | ~9.0% одного ядра |
| YandexFast `0.7.8` release, «Моя Волна» играет progressive stream, ручной живой `Баланс` на software rendering, окно 1280×800 | 1 | ~317.0 МиБ | ~522.9% одного ядра |
| YandexFast `0.7.8` release, «Моя Волна» на паузе, ручной живой `Баланс` на software rendering, окно 1280×800 | 1 | ~309.3 МиБ | ~372.6% одного ядра |
| YandexFast `0.7.9` release, «Моя Волна» играет progressive stream, `Эконом`, окно 1280×800 | 1 | ~268.9 МиБ | ~12.2% одного ядра |
| YandexFast `0.7.9` release, «Моя Волна» играет progressive stream, ручной живой `Баланс` на software rendering, окно 1280×800 | 1 | ~297.6 МиБ | ~518.4% одного ядра |
| YandexFast `0.7.9` release, «Моя Волна» на паузе, ручной живой `Баланс` на software rendering, окно 1280×800 | 1 | ~297.6 МиБ | ~421.0% одного ядра |
| YandexFast `0.7.11` release, «Моя Волна» играет progressive stream, ручной живой `Баланс` на software rendering, окно 1280×800, steady pass | 1 | ~390.7 МиБ | ~440.5% одного ядра |
| YandexFast `0.7.11` release, авторизованная Home после паузы и навигации, окно 1280×800 | 1 | ~390.7 МиБ | ~2.5% одного ядра |
| YandexFast `0.7.12` local exact, свежая авторизованная Home idle после полной стабилизации большого аккаунта, окно 1280×800 | 1 | ~278.5 МиБ | ~0.4% одного ядра |
| YandexFast `0.7.12` local exact, «Моя Волна» играет progressive stream, `Авто` → `Эконом` на software rendering, окно 1280×800, steady pass | 1 | ~340.9 МиБ | ~9.6% одного ядра |
| YandexFast `0.7.12` local exact, «Моя Волна» играет progressive stream, ручной живой `Баланс` на software rendering, окно 1280×800, steady pass | 1 | ~343.1 МиБ | ~485.4% одного ядра |
| YandexFast `0.7.12` local exact, «Моя Волна» на паузе после стабилизации, ручной `Баланс` на software rendering, окно 1280×800 | 1 | ~298.2 МиБ | ~1.0% одного ядра |
| YandexFast `0.7.12` local exact, авторизованная Home после паузы, навигации и дополнительной стабилизации, окно 1280×800 | 1 | ~291.4 МиБ | ~1.1% одного ядра |
| YandexFast `0.8.0` local exact, авторизованная Home idle после полной стабилизации большого аккаунта, окно 1280×800 | 1 | ~283.2 МиБ | ~0.7% одного ядра |
| YandexFast `0.8.0` local exact, «Моя Волна» играет progressive stream, `Авто` → `Эконом` на software rendering, окно 1280×800 | 1 | ~292.7 МиБ | ~11.3% одного ядра |
| YandexFast `0.8.0` local exact, «Моя Волна» играет progressive stream с karaoke, ручной живой `Баланс` на software rendering, окно 1280×800 | 1 | ~297.4 МиБ | ~448.3% одного ядра |
| YandexFast `0.8.0` local exact, «Моя Волна» на паузе после стабилизации, ручной `Баланс` на software rendering, окно 1280×800 | 1 | ~297.4 МиБ | ~1.0% одного ядра |

Строки `0.9.2` получены на exact final local release binary `9e80e4fe5840ff1fb0b0db697cfbc57b1d14e49b6a9c4bcb58c43ed02f11a79a`, size `67,252,384` bytes, в живом authenticated config. Холодный запуск до mapped window в Xvfb занял `153 мс`; active FLAC Wave `Авто`→`Эконом` дал `398.8 МиБ` RSS / `18.36%` одного ядра, а paused Wave после визуально подтверждённой паузы — `398.8 МиБ` / `2.39%` по instantaneous `/proc/<pid>/stat`; stdout/stderr были `0` байт, audio cache `0`. Замер сделан на конкретном FLAC-треке с уже загруженными artwork/cache structures, поэтому его нельзя напрямую сравнивать по RSS с другим треком/сессией без контроля содержимого памяти.

Строки `0.9.1` получены в живом authenticated config после исправления плавности Волны. Exact final local release binary `5a5f964655052d312a1e824c03e882a78a48b2d78079c9e8eac594c0616f8678` дал active `Авто`→`Эконом` `295.6 МиБ` / `14.18%` одного ядра и paused `295.6 МиБ` / `1.16%` по instantaneous `/proc/<pid>/stat`; stdout/stderr были `0` байт, audio cache `0`. Ручной Balanced `472.5%` / `329304 KiB` (~321.6 МиБ), paused `2.0%` измерен на feature-identical pre-version binary до version/changelog rebuild и остаётся pessimistic llvmpipe upper bound. Независимый lossless side-crop показал резкое снижение frame-to-frame strobe: максимальные diff чистых боковых регионов `4.07/3.24`, p95 `2.95/2.01`, maximum brightness step `0.0108/0.0082`; при этом brightness range `0.101/0.063` и mean 1s drift `0.028/0.021` сохраняют видимую музыкальную реактивность. Auto/Eco на llvmpipe остаются намеренно статичными, Minimal — sparse/reduced, поэтому их capture не сравним с Balanced напрямую.

Строки `0.9.0` получены в живом authenticated config: холодный запуск, active/paused `Эконом` замеры сняты на exact final local release binary `49b8385c891ec4392a9571027ba93af300fd2b093ea45b7d26be1db1bcf17380`, а Home idle/manual Balanced — на финальной feature-сборке до последнего resilience-only rebuild, не менявшего render/audio hot path. Холодный запуск exact final binary до mapped window в Xvfb занял `137 мс` (предыдущие прогоны близких `0.9.0` builds до последних network-resilience/embedded-changelog пересборок — `136–214 мс`); active objective capture перед финальным notification/smart-cover polish дал `29.69` фактических обновления/с при capture 56 fps и `44.13%` заметно изменившихся пикселей за 2 секунды, а settled paused capture остался почти pixel-static (`0.02%` mean visible pixels, brightness std `0.0`) и CPU `1.3–1.7%`. В active `Эконом` основная цена (~12–15% одного ядра) идёт не от движения ауры, а от full-window software compositing при обычных playback updates; manual `Баланс` намеренно непрерывный и остаётся pessimistic GPU-oriented upper bound на llvmpipe.

Строки `0.8.0` получены на exact final local release binary `b1a810218ead3dcd1e4dd6616f595ac8be14d84f319a379afc3c8b79c60b14bb` в fresh isolated authenticated config/cache. Холодный запуск до mapped window занял `168–250 мс` в четырёх повторных прогонах; первые `3.8–8.2%` CPU на Home относятся к parallel metadata/cover loading большого аккаунта, а после полной стабилизации thread profile оставил около `0.5–0.7%` одного ядра. Objective lossless x11 capture живой Волны в ручном `Баланс` дал `20.22` фактических обновления/с при цели `30` на llvmpipe, `44.41%` заметно изменившихся пикселей aura-crop за 2 секунды и brightness range `0.121`; paused capture той же области дал ровно `0` изменений во всех 60 кадрах. Manual Balanced CPU по-прежнему является pessimistic software compositing upper bound, а не ожидаемой ценой на GPU/macOS.

Строки `0.7.11`/`0.7.12` выше получены одним и тем же navigation harness на exact release binaries: оба прогона открывали Волну, затем Settings/Home/Library/Chart/Stations/Search/Queue и повторяли steady pass. В таком сопоставлении RSS после Stations/Wave снизился примерно с `390.7` МиБ у `0.7.11` до `338–343` МиБ у раннего и финального exact `0.7.12`, главным образом за счёт station icons `120x120`; CPU живого Balanced остался в том же pessimistic llvmpipe порядке (`440.5%` у `0.7.11`, `416.5–485.4%` в повторных exact `0.7.12` прогонах одного ядра), потому что его доминирует software compositing, а не decode музыки. Thread profile `0.7.12` подтверждает это напрямую: на Home playing восемь llvmpipe-потоков дают около `16%` из `18.9%` total, а `cpal_alsa_out` только `0.66%`; на Wave playing llvmpipe даёт примерно `475%` из `488.8%` total. Поэтому различия нескольких процентов между отдельными страницами нельзя трактовать как регрессию без повторного контроля трека и окружения. RSS в steady pass остаётся стабильным (`342.8→343.1` МиБ в финальном manual pass) и не растёт как утечка, но включает уже декодированные artwork/texture assets после навигации. Пауза проверена отдельным settled-замером: transport визуально был triangle/paused, aura pixel-static по прежнему invariant кода, а wave-paused CPU составил `1.0%` одного ядра.

Официальный клиент не входил в аккаунт в этой VM, поэтому честного сравнения воспроизведения музыки здесь нет. Сравнение входа/idle уже показывает базовую цену Electron/Chromium: примерно в 5.7 раза больше RSS, чем у YandexFast на экране входа. RSS `0.4.0` в авторизованном полноэкранном сценарии выше ранних измерений из-за большого числа уже декодированных обложек и размера окна; он всё ещё заметно ниже официального Electron-клиента на comparable idle-сценарии.

## Скорость загрузки большой библиотеки

На тестовом аккаунте с ~4376 лайкнутыми треками ранняя параллельная загрузка metadata chunks сократила первое появление плейлистов примерно с 56 до ~13.3 секунд. В `0.4.3` metadata всех тысяч треков перестала запрашиваться при входе, а в `0.4.4` сама большая лента стала virtual list: GPUI материализует только видимые строки, следующие metadata-страницы по 120 догружаются у нижнего края, а `LibraryData` лежит за `Arc`, поэтому frame render не копирует тысячи `Track`. В smoke-тесте коллекция из ~4390 лайков открылась с первыми 120 строками сразу, прокрутка к концу автоматически догрузила страницу до 240. Для обложек действует ограничение не более 240 priority-URL за проход и не более 8 concurrent downloads, причем видимые sidebar/row covers идут раньше крупных album/artist variants.

## Что было найдено и исправлено по результатам бенчмарка

1. На software rendering дороже всего стоит не MP3/FLAC decode, а полноэкранная перерисовка GPUI при анимациях.
2. В `Авто` на Linux без `/dev/dri` теперь включается `Эконом`: статическая vapor aura-сцена без ambient-моушна и редкое обновление прогресса.
3. Мигающий caret в поле поиска заставлял перерисовывать всё окно и держал ~50–65% CPU; на software rendering caret теперь постоянный (`steady`), а сфокусированный поиск опустился до ~0.4% CPU.
4. Непрерывные `Полные` анимации остаются доступны вручную и предназначены прежде всего для систем с GPU; на software rendering они ожидаемо дорогие. До `0.5.0` даже retained fullscreen nebula-слои были дорогими: каждый слой создавал большой SVG alpha-mask, а изменение энергии/размера заставляло пересобирать masks. В regression-замере непрерывная сцена доходила до ~400–500% CPU нескольких llvmpipe-потоков, а пауза воспроизведения падала до ~1.4%, то есть узким местом был compositing, а не decode музыки. В `0.5.0` фон заранее запекается в маленькую opaque PNG-текстуру `320×180`, поверх неё остаётся один accent pulse в половинном raster size, `Auto` на GPU выбирает `Баланс` вместо continuous Full, а playback updates в `Баланс` снижены до 1 Гц. Итоговый smoke-замер той же Волны: ~238 МиБ RSS и ~21.8% CPU одного ядра после прогрева в software rendering. В `0.6.1` поверх baked scene возвращено видимое движение, но уже не как full-window перерисовка: aurora-sprite только меняют transform/opacity (`4 fps` в `Баланс`, `8 fps` в `Полные`). В `0.6.5` они стали двумя широкими приглушёнными слоями, чтобы движение читалось как облако, а не отдельные цветные шарики. В software rendering принудительный `Баланс` вырос до ~208.7% CPU одного ядра на 1600×1300 и до ~336.6% на большом окне 2200×1856; в контрольном `0.6.4` на 1680×1240 с karaoke он составил ~184.2%, а `Авто`/`Эконом` — ~23.4%; контрольный `0.6.5` после пересборки Волны дал ~193.5% в живом `Баланс` и ~25.0% в `Авто`/`Эконом` на том же окне. Рост почти пропорционален площади окна и является pessimistic llvmpipe upper bound, потому что software compositing заново смешивает весь кадр даже при маленьких moving sprites; `Авто` на такой VM намеренно остаётся статичным `Эконом`. На macOS/GPU эти sprites двигаются compositing'ом и не должны воспроизводить старую continuous SVG-нагрузку. В `0.7.4` aurora/constellation particle layers удалены: живая сцена использовала два-три заранее декодированных bitmap-кадра с opacity crossfade (`4 fps` в `Баланс`), поэтому instantaneous upper bound ручного `Баланс` на software VM снизился примерно до `66.1%` одного ядра на 1280×800, а стандартный `Авто`→`Эконом` при воспроизведении занял `8.0%`. В `0.7.5` к crossfade добавлены заметное масштабирование/смещение слоёв и медленный ambient-режим на паузе. В `0.7.6` прежний slideshow-cап `5/2 fps` заменён на `30/20 fps` в `Баланс` и `60/30 fps` в `Полные`: objective x11 capture на llvmpipe вырос с фактических `5.64` до `19.53–20.13` обновлений/с при цели `30`, а максимальный статичный интервал сократился с `8` до `3–4` кадров при capture 30 fps. В `0.7.7` компактный организм заменён полноэкранной облачной аурой из двух bitmap-слоёв; objective capture ручного `Баланс` на той же VM показывает `18.72` фактических обновления/с при цели `30`, максимум `4` статичных captured frames подряд и `36.98%` заметно изменившихся пикселей за две секунды. Это подтверждает непрерывность и видимость движения, но fullscreen compositing на llvmpipe закономерно дороже: ручной `Баланс` занял `523.8%` одного ядра как pessimistic software upper bound, поэтому режим предназначен для GPU. Обычный `Авто` на Linux VM по-прежнему выбирает статичный `Эконом`: exact `0.7.7` занял `19.0%` при воспроизведении, `0.6%` на Home idle, а объективный crop не изменился ни в одном из 150 захваченных кадров. В `0.7.8` diffuse bitmap-облако заменено круглой vector aura из cached monochrome sprites: raster resolution уменьшен до `0.82` финального размера с компенсирующим upscale, rotation/scale/alpha идут через scene-sprite transformations без пересборки view tree, а live PCM tap меняет яркость/масштаб слоёв. Exact release в ручном `Баланс` достиг `25.31` фактических обновлений/с при цели `30`, максимум `2` статичных captured frames подряд и `32.93%` заметно изменившихся пикселей за две секунды; annular brightness активной Волны изменялась в диапазоне `75.04–88.6` против почти неподвижной паузы, что подтверждает видимую музыкальную реакцию. Цена на llvmpipe остаётся высокой (`522.9%` одного ядра), потому что software compositing обрабатывает большой moving sprite stack каждый кадр; режим по-прежнему предназначен для GPU. `Авто`→`Эконом` в exact `0.7.8` занял `9.0%`, а aura-only crop дал ровно `0` изменений во всех 90 кадрах после стабилизации. В `0.7.9` дорогая первая растеризация огромных vector Gaussian blur SVG заменена четырьмя предрасчитанными vapor alpha-textures: на Linux VM холодный переход в Волну показал сформированную сцену уже через `0.35` секунды. Raw aura-only capture дал `25.97` фактических обновлений/с на llvmpipe с максимум `3` статичными captured frames и `36.98%` заметно изменившихся пикселей за две секунды; `Эконом` exact `0.7.9` снова дал ровно `0` изменений во всех 90 кадрах и занял `12.2%` одного ядра при воспроизведении. В `0.7.10` ambient-движение на паузе и inactive-экране удалено полностью: exact local build дал ровно `0` изменений aura-only crop во всех 90 кадрах на паузе и в inactive Balanced, а paused CPU упал с `421.0%` до `1.0%` одного ядра на llvmpipe. Активный `Баланс` остаётся преднамеренно дорогим на software rendering (`555.3%` одного ядра как pessimistic upper bound), потому что движение теперь реально следует за музыкой; `Эконом` при воспроизведении занял `11.6%` и его aura-only crop снова остался pixel-static во всех 90 кадрах.
5. Обложки больше не зависят от точного размера в URL: если `100x100` ещё не скачан, UI может временно использовать уже кэшированный `400x400` вариант и наоборот, а failed CDN responses получают cooldown и отложенные retry без блокировки остальных изображений.
6. В `0.4.3` аудиобайты перестали копироваться второй раз для анализатора спектра. В `0.4.4` текущий трек использует progressive in-memory reader: воспроизведение стартует по мере поступления байт, prefetch следующего трека ждёт 2.5 секунды и отменяется при быстром переключении, а далёкая перемотка длинных книг/выпусков перезапускается через HTTP Range без хранения всего префикса. В instantaneous smoke-замере воспроизведение Волны заняло ~324 МиБ RSS и ~8.8% CPU одного ядра на software rendering; рядом был активен один `yf-progressive` worker. Это не идеально контролируемый A/B с `0.4.3` по тому же треку, поэтому сравнивать нужно только порядок величин.
7. Первые строки большой коллекции могли остаться серыми, потому что bounded prefetch сначала ставил десятки крупных album/artist covers. В `0.4.4` видимые sidebar и row `100x100` covers получают приоритет, а крупные варианты загружаются позже или точечно на detail-странице.
8. Перечисление аудиоустройств через cpal оказалось в горячем render-path настроек. В `0.5.0` список кэшируется и обновляется только при входе в настройки, а background wave texture считается заранее в worker-thread и использует atomic rename, поэтому переключение трека не создаёт main-thread stutter.
9. В `0.6.6` убраны три скрытых источника постоянной работы: player thread не шлёт одинаковые paused/idle `Position` events, UI clock опрашивает каналы каждые 600 мс вместо 250 мс только в спокойном состоянии, а volume drag пишет settings один раз на release. Найденные cover paths memoized, поэтому render большого списка не повторяет по несколько filesystem `exists` lookups на каждую обложку. Контрольный `Авто` остался на уровне `0.6.5` (~24.4% против ~25.0% одного ядра), но idle/paused pipeline выполняет заметно меньше сообщений и дисковых записей; release profile дополнительно использует thin LTO.

## Как повторить замер

1. Запустите приложение и дождитесь стабильного состояния экрана.
2. Снимайте суммарный RSS/CPU всего дерева процессов минимум 3 раза по 5 секунд.
3. Указывайте ОС, GPU/наличие `/dev/dri`, размер окна, экран, режим анимаций, состояние входа и воспроизведения.
4. Не сравнивайте напрямую software rendering с GPU-системой или macOS без явной оговорки.
