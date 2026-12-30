# История изменений (Changelog)

Все значимые изменения в проекте фиксируются в этом файле. Формат основан на [Keep a Changelog](https://keepachangelog.com/ru/1.1.0/), а версионирование соответствует [Semantic Versioning](https://semver.org/lang/ru/).

## [Unreleased]

### Добавлено
- Blood parity round with official 5.133.2: официальный OAuth implicit flow (браузер + `music-application://` callback, Device Flow fallback), `/account/about` с аватаром, `/search/instant/mixed`, `/collection/sync` + батчевый multipart `/tracks` (по 500 id), официальные like/dislike, pins (`/pins`, `/pin/*`), deep links `yandexmusic://` и single-instance; Now Playing/медиа-клавиши macOS (`MPNowPlayingInfoCenter`/`MPRemoteCommandCenter`), `/plays` + `/streams/progress/sync` с восстановлением позиции, кроссфейд на двух AVPlayer и скорость для не-музыки; контекстные меню «⋯»/правый клик, полноэкранный плеер, очередь с reorder/remove, создание/переименование плейлиста и добавление/удаление треков, сохраняемые pins; Vibe-шейдер официальной модели с hue/energy/like-pulse, `--vibe-fallback`, официальный атлас из 124 иконок, полировка светлой темы; тесты 34/34, `--clicktest` PASS 0–62.
- Blood-версия для macOS (`blood/`): полноценный нативный клиент на Blood 0.0.28 + BloodKit (Metal/AppKit) с настоящим API вместо прежнего синтетического прототипа — OAuth Device Flow с переиспользованием токена Rust-клиента, главная/чарт, поиск, библиотека, деталки плейлистов и альбомов, стриминг через AVFoundation и очередь. Дизайн выровнен под оригинал (чёрный фон, плавающая панель, жёлтое «солнце»-лого и плеер-пилюля), палитра тёмной темы — как в Rust-клиенте. Сеть — фоновый воркер на системном curl; подпись get-file-info совпадает с Rust (codecs в подписи без запятых). Подробно: `docs/blood.md`.
- Blood-дизайн переделан по дизайн-системе YM (`css/tokens.css`, `components.css`, `screens.css`): токены `#121212/#1B1B1B/#333/#FFFF05`, рейл 224px с пунктом «Моя волна», плеер-блок 80px с полным транспортом YM (dislike…like, tools lyrics/queue/settings/volume), типографика hero/page/section 48/32/24, деталка плейлиста с градиентной шапкой, hero-обложкой 204px, локальным поиском по трекам и glass-кнопками, коллекция секциями с двухколоночными сетками строк, полноэкранный экран «Моя волна» (vibe) с настроениями и плазменным фоном. Иконки перерисованы примитивами под оригинальные глифы.

### Исправлено
- Blood: официальный клиент 5.133.2 скачан и разобран через REA (`docs/parity-official/*`); Blood переключён на официальные macOS-заголовки/ключ подписи и развёрнутый формат ответов API; встроены шрифты YS Music Headline/YS Text с fallback SF; анимация «Моей волны» переписана на Metal-шейдер `WAVE`; «Моя волна» переведена на настоящие Rotor-сессии с дозагрузкой и feedback-событиями; добавлены реальные тексты песен (LRC/TEXT) с оверлеем и seek по строкам; добавлены настройки качества HQ/Lossless/LQ с бейджем в плеере и сохранением настроек (тема/качество/громкость); официальные горячие клавиши (K/M/F/D/N/P/R/S/L/J); исправлены клики в заголовке окна, перекрытие кликов масками, гонка curl-auth.conf между воркерами, удаление битого кэша обложек, откат лайков при ошибке, инфо артиста; добавлен `--clicktest` end-to-end прокликивания (PASS); тесты 18/18.
- Blood, аудит шестью агентами (паритет с Rust, ядро, хитбоксы, дизайн, текст, kit): исправлен краш при `seek` во время неизвестной длительности (`clamp(lo>hi)`); закрытие/сброс AVPlayer при смене трека, показ асинхронной ошибки потока и повторный запрос по Play, повтор запроса потока при сбое, проверка `https://`; shuffle строит перемешанный порядок, repeat/prev/next исправлены; гейт клавиш/колеса под модалками, клики внутри очереди/громкости не закрывают диалог и не проваливаются под плеер, высота очереди исправлена, клик по «Моей волне» в сайдбаре работает; поиск больше не рисует поле дважды, фокус снимается кликом вне, дебаунс не ждёт зависший запрос; деталка не рисует две кнопки истории, фильтр треков не клонирует/не лоуэркейсит весь список каждый кадр, explicit-бейдж резервирует ширину; удалённые глифы shuffle/♪ заменены векторными иконками, атлас 103px display (6144px), обложки 16×16 (256 слотов) с синхронизацией GPU, дисковым кэшем по хешу URL и ретраем ошибок (раньше ошибка помечала слот 0); два сетевых воркера (API + обложки) и неограниченные каналы, `-L`, лимит ответа, русские ошибки, epoch сессии против устаревших ответов; лайки/дизлайки пишутся в API, любимые треки загружаются полностью (4449, один POST), добавлены деталка артиста и открытие «Любимых треков»; токен пишется атомарно с `0600`, после выхода ставится маркер против повторного подхвата Rust-токена; ошибки коллекции показываются с повтором; исправлена светлая тема (белый текст на белом плеере, seek, ховеры, Vibe), панель 684px с зазором 12px до плеера, рейл/профиль по сетке YM, колоночные сетки YM, гаттер-маски от вылезания скролла, Vibe геометрия/типографика/поддержка/бейдж; документация и тесты (16/16).
- Blood: обложки больше не перевёрнуты вертикально (строки декодера разворачивались не в ту сторону), числовые id из лендинга и плейлистов парсятся как текст (раньше альбомы «Новых релизов» были пусты, а треки плейлистов — без id), у error-заглушек треков без `durationMs` время показывается как `--:--`, клик по строке чарта больше не no-op.
- Canonical home landing больше не отключает Chart data: `YandexClient::home()` дополнительно загружает `/landing3/chart` и сохраняет треки Chart route при успешном skeleton landing.
- Встроенные release notes выбирают первый numbered release и пропускают editorial-only `Unreleased` heading.
- Fullscreen now-playing queue/lyrics layout сохраняет fixed half-width primary pane: poster не наезжает на queue rows при длинных synthetic titles.
- Linux AT-SPI accessibility: track rows exposed as actionable `list item`; settings and transport toggles publish descriptive localized names plus toggled/pressed state; playback activation restores root focus so Space/arrows control player transport/seek instead of reactivating hero or row.
- Test isolation: tests overriding process-wide mock API base now share one cfg(test)-mutex, eliminating parallel cargo-test races.
- Second polish: выбор темы «Как в системе» корректно следует текущей system light/dark appearance; appearance/search-filter rows expose localized accessible names and toggled state.
- Second polish: после deferred-close context-menu action root keyboard focus восстанавливается, поэтому последующие hotkeys не теряются в удалённом menu control.
- Second polish: nested album/queue/playlist row controls останавливают propagation и больше не открывают accidental track modal; synthetic playlist detail поддерживает deterministic local rename/reorder/remove без обращения к real account mutation APIs.
- Second polish: sleep timer 15/30/60/after-track хранит точный selected mode вместо approximate remaining-time inference; track rows, library/podcast filters, player/detail/settings choices expose selected/toggled accessibility state.
- Second polish: library back/forward controls остаются доступны после возврата из detail route; hotkey dialog rows exposed as named Linux AT-SPI list items.
- Night closure: search input/debounce/suggestions/results now use explicit generation + account-epoch + exact-query invalidation; stale errors/results clear immediately, and a pending debounce cannot force navigation back after leaving Search.
- Night closure: track deep-link completion is guarded by generation, account epoch and navigation epoch, so stale completion cannot clear newer loading or trigger unintended playback.
- Night closure: search empty states are filter-specific/localized for All/Tracks/Albums/Artists/Playlists/Books, and deterministic loopback-only metadata transport covers latency/error/empty/retry/recovery/offline simulation without external traffic.
- Night closure follow-up: search suggestions are cleared immediately on normalized query change and bound by query/suggestion-generation/account epoch in rendering and click acceptance; empty, one-character, debouncing and paused input states are explicit/accessible instead of false `Nothing found` before a response.
- DAY/owner audit: player commands/events используют bounded observable queues (64/128), latest-wins volume/seek coalescing и explicit terminal/refusal states; compact-resize and Back/Forward navigation восстанавливают root focus, когда активированный control был unmounted, поэтому Ctrl+F/Ctrl+3 и другие global shortcuts не теряются.
- DAY/owner audit: semantic high-contrast error/notice overlays clamp width в narrow layouts, compact Home hero адаптируется без потери reachable controls, normal/sticky Home tabs публикуют AT-SPI `pressed`, а no-op volume keys у clamp boundary больше не перезаписывают settings/duplicate transport commands.
- OWNER-AUDIT 0035: deterministic synthetic fixtures и physical mouse/keyboard evidence закрывают local dynamic control mappings для continue/mix/chart/smart collections/detail Play/empty search/library/settings без внешних сервисов; auth/network/protected playback rows остаются explicit blocked/unsupported.
- Dependency audit: transitive `zbus` lineages обновлены до patched `6.9.0` и `5.19.1`; upstream zbus `5.19.1` явно содержит backport fix RUSTSEC-2026-0724 и проходит five focused unknown-header/unknown-flag tests. На момент local validation RustSec advisory-db ещё не merged maintainer PR обновления metadata, поэтому scanner output сохранён отдельно как stale-metadata false positive rather than hidden pass.
- Local validation: loopback-only Rotor session/start/refresh/track-seed, synthetic LRC mini/fullscreen lyrics и offset controls physically verified; fullscreen lyric rows expose accessible names. Test-only API override now requires both explicit queue fixture и syntactically valid loopback base before bypassing the normal wave fixture. Exact local candidate gates: physical all-controls `254 PASS / 6 BLOCKED / 2 UNSUPPORTED / 0 FAIL`, 147/147 tests, clippy/fmt/i18n/shell/Python, playback recovery 2/2, package launch 2/2, 1-vs-1000 performance probe and clean-copy reproducible validation (147/147 tests, fresh release build 3m18s) PASS; inventory control evidence `167 PASS / 3 BLOCKED / 1 UNSUPPORTED` из 171.
- Final release audit: volume, EQ preamp и десять EQ frequency sliders получили localized accessibility names; физическая vertical-drag проверка подтверждает изменение всех 12 значений без unnamed AT-SPI slider nodes.
- Final release audit: `THIRD_PARTY_LICENSES.html` теперь генерируется через `cargo-about`, включается в Linux/macOS/Windows release archives и проверяется в archive-structure validation.

### Доказательства
- Fresh synthetic-fixture closure audit: core `17/17` checks PASS, auth `4/4` PASS, responsive dark/light at `900/1120/1440×800` PASS; evidence in `docs/screenshots/parity-closure-20261226/` and `docs/audit-evidence/parity-closure-20261226/`.
- Second physical click/keyboard manual polish matrix: `145 PASS / 6 PARTIAL / 6 BLOCKED / 5 UNSUPPORTED / 0 FAIL` across 162 rows; evidence in `docs/screenshots/second-polish-20261226/` and `docs/audit-evidence/second-polish-20261226/`.
- Focused night-closure deterministic matrices: shell `25 PASS / 2 PARTIAL / 1 UNSUPPORTED / 0 FAIL` across 28 rows and search/deep-link `17 PASS / 1 PARTIAL / 0 FAIL` across 18 rows; evidence in `docs/screenshots/second-polish-20261226/night-closure/` and `docs/audit-evidence/second-polish-20261226/night-closure/`.
- Focused search input-state follow-up matrix: `22 PASS / 1 PARTIAL / 0 FAIL` across 23 rows; evidence in `docs/screenshots/second-polish-20261226/night-closure/search-state/` and `docs/audit-evidence/second-polish-20261226/night-closure/search-state/`.
- Final release audit exact Linux binary: physical all-controls `254 PASS / 6 BLOCKED / 2 UNSUPPORTED / 0 FAIL/PARTIAL` across 262 rows, dynamic local controls `33/33 PASS`, token-removal retry `3/3 PASS`, locale matrix `112/112 PASS`, geometry/reference matrix `82/82 PASS`, playback recovery `2/2 PASS`, extracted package launch `2/2 PASS`; evidence/checksums in `docs/audit-evidence/final-release-20261228/` and report `docs/FINAL_RELEASE_AUDIT_2026-12-28.md`.
- Final source/control inventory: 16 pages, 44 keyboard actions, 171 button-like sites, 10 input states, 3 slider states; control evidence `163 PASS / 7 BLOCKED / 1 UNSUPPORTED / 0 PARTIAL`, zero dynamic-review/source-only gaps.
- Clean reproducible clone validation of exact audited commit passed fmt, 146/146 tests, clippy, i18n, shell/Python checks and fresh release build (`3m29s` build); log in `docs/audit-evidence/final-release-20261228/clean-clone.log`.
- Owner-authorized real-account verification remained strictly read-only metadata/navigation with aggregate counts only; no protected playback, mutations, account identifiers, catalog titles, tokens, cookies, cover URLs or protected artwork/audio were published.

## [1.0.3] - 2026-12-27

### Исправлено
- Canonical seek interaction теперь разделяет interaction identity, generation и committed target: duplicate/stale `Release` без нового `Change` не создаёт второй backend seek и не очищает уже valid pending target. Повторный input в ту же точку во время ещё не подтверждённого commit считается idempotent duplicate, а новый target в той же generation получает новую interaction и wins as latest intent.
- Pending seek во время delayed backend preparation больше не имеет timeout до фактической dispatch: bounded `1.5s` timeout начинается только после отправки seek command в backend. После dispatch backend position events несут monotonic seek revision, поэтому stale pre-seek position не может очистить latest target, а stale `Ended` не может trigger unintended next/crossfade. Automatic resume по-прежнему применяется только когда нет explicit user seek.
- Prepare-error lifecycle стал truthful: ошибка подготовки потока очищает pending seek/preview вместо переноса stale target в retry; track generation/account reset по-прежнему отменяет interaction. Non-finite/zero duration или target остаются no-op. Crossfade не стартует, пока активен seek preview.
- Backend `PlayerEvent::Position`/`Ended` теперь включают seek revision. Обработка ack перенесена после drain player events в tick, чтобы уже queued backend acknowledgment учитывался до timeout/catch-up decision. Дизайн, палитра, navigation и geometry не менялись.

### Доказательства
- Exact helper-level fail-before на v1.0.2: повторный synthetic `Release` возвращал второй `Some(42.75)`; после исправления duplicate возвращает `None`. Actual GPUI paused double-click/rapid-click на текущем UI не эмитит duplicate `Release`: instrumentation дала ровно один `slider-release` и один backend seek, поэтому UI duplicate остаётся helper-level limitation, а не воспроизведённым GPUI defect.
- FIFO delayed-load regression: 80% target остаётся на preview после старого `1.5s` timeout, relative keyboard seek пересчитывается от pending target к примерно `21.315s`, backend получает ровно один seek и UI не snapback (`1016px → 1016px → 599/603px → 599/603px`). Matrix delayed `0/0.5/2/5s`: immediate loaded mouse+keyboard даёт два intentional commands; pause/resume loading — один open/zero seeks; latest pending — один seek; next generation — alpha+beta opens и zero seeks.
- Deterministic injected 2s prepare error показал input ordering `slider-change/slider-release` перед `prepare-error`; retry после замены synthetic bytes не получил ни одного stale backend seek. Near-end seek `44.595s` вызвал crossfade на Synthetic Tone 2 ровно с одним seek и двумя fixture opens. Automatic resume без user seek остаётся одним `30.000s` backend seek.
- Desktop/Wave/Now Playing/collapsed mini/expanded mini screenshots показывают одинаковый paused state около `0:15/0:45`; captures `76`–`103` добавлены в `docs/screenshots/v1`, включая `560×420`, `960×600`, `1280×800` dark/light RU/EN keyboard matrix.

## [1.0.2] - 2026-12-26

### Исправлено
- Rapid transport regression: pause или resume во время delayed backend load больше не проходит через restart path только потому, что player ещё пустой. Последний user pause intent применяется после `Load` в channel order, поэтому immediate pause не приводит к повторному открытию/запуску трека.
- Seek во время delayed backend load больше не теряется и не перетирается saved resume position: последний user target сохраняется одним pending value, применяется ровно один раз после подготовки player и имеет приоритет над automatic resume.
- Committed drag/keyboard/media seek preview теперь остаётся единым position source на desktop, fullscreen, expanded mini и collapsed mini до тех пор, пока backend position не достигнет цели; stale position events не возвращают thumb/timecode назад. Preview очищается по backend catch-up или bounded timeout, а generation/track/account reset по-прежнему отменяет stale interaction. Internal shared slider state синхронизируется с committed target без emission нового seek event, поэтому не появляется duplicate seek.
- Direct user seek paths (`previous restart`, OS media `SetPosition`, bookmark click) используют тот же queued generation-aware path, а zero/missing duration остаётся disabled/no-op.

### Доказательства
- Synthetic non-musical delayed-large-file regression на v1.0.1 воспроизвёл два fixture open и playing state после immediate pause; после исправления fixture открывается один раз и player остаётся paused. FIFO delayed-backend regression на v1.0.1 терял 80% seek (`0:00/0:12` до и после backend); после исправления preview/position остаётся около `0:09/0:12` до и после backend.
- Добавлены captures `60`–`75` в `docs/screenshots/v1`: fail/pass loading pause/seek, fullscreen shared preview, mini shared state, generation next во время pending drag, narrow `560×420`/`960×600` dark/light RU/EN keyboard matrix.

## [1.0.1] - 2026-12-26

### Исправлено
- Canonical drag preview теперь отделён от playback position: `SliderEvent::Change` обновляет только local preview fraction/timecode/wash/thumb, backend seek вызывается один раз из соответствующего `Release`, а не на каждом drag movement. Preview очищается при release/cancel-equivalent, смене generation/track и account reset; zero-duration input disabled. Keyboard/assistive step semantics сохраняет one commit per GPUI Release.
- Desktop seek input вынесен выше интерактивного player content без изменения визуального дизайна или палитры: transparent accessible slider получает события по всей canonical hit strip, включая левую/правую зоны и narrow layout. Wave/expanded/mini time display использует тот же preview position; custom Wave direct-seek handlers удалены, поэтому нет второго пути мгновенного backend seek во время drag.
- Для isolated synthetic regression добавлен test-only Wave fixture path, активный только при уже существующем `YANDEXFAST_TEST_QUEUE_FIXTURE`; production/service behavior не меняется.

### Доказательства
- Добавлены regression screenshots `30`–`35` в `docs/screenshots/v1`: paused desktop drag preview before release, fullscreen Wave preview, RU/EN narrow layouts, zero-duration hover и keyboard seek after release.

## [1.0.0] - 2026-12-26

### Изменено
- Desktop player приведён к единой canonical timeline/seek модели официального клиента: удалён неcanonical bottom-player waveform progress и связанный переключатель визуального режима, поэтому больше не существует двух одновременных progress indicators. Осталась одна полноразмерная subtle background progress wash с корректным clipping внутри rounded player capsule.
- Hover/focus/active seek переписан по extracted official CSS/JS geometry: интерактивная полоса `4px`, played fill canonical yellow, thumb `12px` центрируется на progress и clipping выполняется rounded player container, invisible accessible slider input получает `6px` overhang с обеих сторон и `16px` hit height. Добавлены canonical popover timecodes, включая original-compatible `0:00/0:00` hover state на empty player: elapsed следует/clamp-ится возле thumb по measured-width formula, duration остаётся у правого края и скрывается по exact current-label-width overlap rule; typography/padding/gap приведены к extracted label-s `13/18` medium, `10px` и `8px`.
- Исправлен mouse-seek keyboard regression: после release slider root focus восстанавливается, поэтому arrow/J/L seek снова работает без потери focus guards для typing/modal/focused controls.
- Sidebar navigation сверена с extracted official CSS module: canonical `204/72px` rail сохранён, nav item width образуется точным `192px` контейнером, vertical/horizontal padding `12px` + right `24px`, icon box `24px`, icon/text gap `12px`, hover/focus fill white `.08`, selection остаётся color emphasis без persistent pill. Shortcut badges переведены в overlay и больше не изменяют inline text reservation или вызывают layout jumps.
- Immersive Wave geometry использует canonical sidebar estimate `204/72` и breakpoint `768px`; transparent sidebar сохраняет утверждённый saturated yellow/orange/red/magenta flame без затемнения или смены палитры. Home hero сохраняет exact `56vh` с minimum `500px`.
- Small-viewport adaptive behavior исправлено без изменения canonical desktop design: на `560×420` player controls/sidebar/account остаются reachable, volume popover скрывается только в micro fallback, а нижний scroll clearance проверен отдельно.
- Wave settings sheet теперь закрывается по Escape и участвует в overlay blocking вместе с outside-click close; панель больше не остаётся поверх последующих экранов после keyboard navigation.

### Документация и доказательства
- README полностью переписан для `v1.0.0`: реальная матрица возможностей/ограничений, install/download/badges, concise build/test instructions, exact platform/artifact caveats и свежие UI screenshots вместо устаревших promotional captures.
- Добавлена новая strict feature-parity таблица `docs/UI_PARITY_AUDIT.md` на 60 строк: reference behavior, implementation evidence и честный `PASS/BLOCKED/UNSUPPORTED` без превращения сервисных ограничений в PASS. Текущий UI-parity count: `49 PASS / 9 BLOCKED / 2 UNSUPPORTED`.
- Устаревшие root `docs/screenshots` перенесены в `docs/audit-evidence/legacy-screenshots` как историческая evidence для старых версий; user-facing screenshot resources теперь находятся в свежем `docs/screenshots/v1`.
- Fresh synthetic UI evidence включает `560×420`, `768×480`, `960×600`, `1280×800`, `1440×900`, `1920×1080`, `1x/2x`, dark/light, RU/EN/KK/UZ, nohover/hover/Ctrl, mouse seek, keyboard seek, queue, fullscreen hover, Wave settings, EQ, mini player и lower scroll clearance. Quantitative seek proof: mouse middle seek дал yellow span `718px`, после `Right` span вырос до `1181px`.

### Проверка и ограничения
- Локальные gates перед публикацией: `cargo fmt --check`, `python3 scripts/check_i18n.py`, `cargo test --locked`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --release --locked`, `git diff --check`.
- Все аудио/UI проверки выполнены на isolated synthetic non-musical WAV fixtures. Fixture доказывает local UI/transport/storage/error handling, но не сервисный playback Яндекса.
- Catalog/search/Rotor/service playback/lyrics остаются внешне ограничены `451` и `403 no-rights`; live original comparison на VM region-blocked. Protected audio/lyrics/assets, DRM/geo bypass, real auth и account mutations не использовались.
- macOS universal artifact остаётся ad-hoc signed и not notarized; full interactive macOS/Windows runtime не заявляется без native devices.

## [0.9.5] - 2026-12-25

### Исправлено
- Account reset при logout/смене аккаунта теперь инвалидирует playback generation и очищает account-scoped prefetch cache/keys, envelope, buffer probe, pending resume, lyrics/queue selection, media/cover-track state и stream recovery markers. Prepared-audio cache keys и prefetch fences включают `account_epoch`, а completion из старой prefetch generation больше не может удалить новую in-flight запись после logout/login B даже при одинаковом track ID.
- Ошибка удаления локального token file больше не исчезает после logout reset: login screen показывает persistent warning и safe local Retry. Retry повторяет только удаление локального файла, не делает сетевых/account mutations и исчезает после успеха; поведение `YANDEX_MUSIC_TOKEN` остаётся явно описанным.
- HTTP Content-Range length теперь вычисляется checked arithmetic с отказом от malformed/overflow значений. Progressive memory-only buffering получил explicit cap 256 MiB: превышение завершает поток понятной terminal error вместо бесконтрольного роста или restart-loop, а scoped synthetic regression доказывает bounded prefix + explicit failure.
- Updater разделён семантически: ручной «Проверить» только запрашивает metadata и показывает доступную версию, а download/install начинается только после отдельной кнопки «Установить»; auto-update по-прежнему выполняет установку сам. Переключатель честно сообщает, что выключение не отменяет уже начатую загрузку/установку. Install path preflight включён, а checksum/missing asset/timeout/unwritable-path failures переведены в explicit Russian errors без ложного успеха.
- Release workflow теперь fail-closed проверяет exact `vX.Y.Z` tag ↔ commit SHA ↔ Cargo version, отсутствие уже опубликованного release для этого tag, зелёный exact-SHA CI на Ubuntu/macOS/Windows, ожидаемый набор из четырёх архивов, структуру Linux/Windows/macOS archives и SHA256 перед публикацией. Это не меняет опубликованные tags и не разрешает retag existing release.
- macOS packaging стал fail-closed: universal binary обязан содержать `arm64` и `x86_64`, `Info.plist` lint-ится, ad-hoc `codesign` и `codesign --verify --deep --strict` обязаны завершиться успешно, ZIP проходит `unzip -t`, DMG — `hdiutil verify`; отсутствие notarization явно остаётся documented limitation.
- Тёмная procedural Wave flame получила deterministic post-resize soft blur only for dark sprites: upper magenta contour больше не читается как hard polygonal patches на near-black canvas, а measured angular contour, horizontal sparks и warm fallback palette сохранены. Proprietary shader/video/raster assets не копировались.

### Проверка и ограничения
- Local gates перед публикацией: `cargo fmt --check`, `python3 scripts/check_i18n.py`, `bash -n scripts/package-macos.sh`, YAML parse release workflow, `cargo test --locked` 100/100, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --release --locked`.
- Fresh native fixture regression использовал isolated synthetic non-musical WAV queue без protected catalog/audio/lyrics, real auth или account mutations: dark RU flame 1280×800, queue/Now Playing/seek transport, settings updater copy, English light compact 800×600 keyboard focus, synthetic token deletion failure + safe retry.
- Как и раньше, fixture доказывает только local transport/UI/storage/error handling, не сервисный playback Яндекса. External catalog/search/Rotor/service playback/lyrics blockers (`451`, `403 no-rights`, live original region block) остаются BLOCKED/UNSUPPORTED и не превращаются в PASS. macOS/Windows full runtime не заявляется: они проверяются CI/artifact structure до появления native devices.

## [0.9.4] - 2026-12-25

### Исправлено
- Progressive restart больше не смешивает bytes из старого source с новым поколением Range stream: failed factory discard-ит invalid generation buffer и паркует старый source до новой generation/cancel; source `read` error больше не убивает restart-capable worker навсегда, а truncated/empty EOF завершается explicit terminal error вместо бесконечного ожидания.
- HTTP `206` Range validation дополнена known total/`Content-Length`/body-completeness проверками: short close-delimited body становится explicit `UnexpectedEof`, total mismatch и length mismatch отклоняются до streaming, а valid exact synthetic range продолжает работать.

### Ограничения проверки
- Этот patch supersedes tagged но не опубликованный `v0.9.3`: release workflow для `v0.9.3` был отменён до создания GitHub Release, потому что независимый review нашёл residual progressive-range defects во время сборки artifacts.
- Проверки используют только synthetic non-musical bytes/local HTTP fixtures; они не доказывают service playback Яндекса и не используют protected catalog/audio/lyrics, DRM/geo bypass, real auth или account mutations. Внешние `403/451` ограничения остаются задокументированы в `docs/READY_MATRIX.md`.

## [0.9.3] - 2026-12-25

### Добавлено
- Isolated deterministic queue fixture (`YANDEXFAST_TEST_QUEUE_FIXTURE`) for local synthetic non-musical media: library shelves, long-form remember-position tracks and queue behavior can be regression-tested without protected catalog audio, real-auth or service mutations.
- Internal canonical concert detail pages (включая canonical single-column «Популярные треки» по 5 строк, когда `/artists/<id>/tracks` доступен в регионе): concert cards теперь открывают `/concert/<uuid>` внутри приложения вместо внешнего браузера. Страница загружает official endpoints `/concerts/<id>/info` и `/blocks/place`, показывает hero `212×304` aspect `0.701`, ticket date, localized event kind/date/price (`от 8 000 ₽`), описание, exact map block `16:9/max-height 224/width 50%` и carousel «Все концерты» из `/artists/<id>/blocks/artist-concerts`.
- Music playlist cards на Home теперь показывают canonical likes counter из outer `liked_playlist_item.data.likesCount`: heart `xxs` + entity-s medium count под двухстрочным title, как `CardLikes` официального `PlaylistCard`; больше не отбрасывается серверное число лайков у editorial/personal playlist entities.
- Home получил canonical composite sticky tabs из official Landing: после ухода полных tabs с covers/subtitle за viewport поверх лендинга появляются title-only controls (`40px`, padding `10/24`, controls-m bold `14/20`, active `.08`/hover `.12`), а click по любому sticky/static tab по-прежнему reset-ит scroll к началу как в оригинале.
- Internal `/mixes` теперь canonical server-driven страница подборок: `/landing/block/mixes?fullList=true`, localized title RU/EN/KK/UZ, responsive 2–7 column grid, square secondary cards radius `l=12px`, top header и exact 3-cover STACK collage. Попутно исправлен `/entities` MixCard: он не secondary-card, а transparent square с plate `60%`, subcover `8px`, radius `s=6px`, hover scale `1.05` и title `20/24` (`14/20` mobile).
- `/non-music/editorial/playlist/<id>` теперь использует canonical resource chain оригинала: сначала `non-music/editorial/playlist/<id>` для title+uid/kind entities, затем batch `/playlists` страницами по `20` с `resumeStream=false`; при региональном `451` batch endpoint автоматически fallback-ится на доступный block-entities payload, поэтому страница остаётся рабочей.
- `/entities` loading state заменён на extracted EntityCardShimmer grid: default count `10`, responsive same entity grid columns, cover aspect-square radius `l=12px`, root gap `8px`, info reserve `3×20px`, single title shimmer `75%×18px` radius `20px` и pulse sync с canonical non-music shimmer.
- BlockEntities container дополнен canonical bottom-pinned footer: как в official flex-column `height:100%; justify-content:space-between`, пустые entity pages держат footer внизу, а populated grid при этом сохраняет normal scroll через `min-height` вместо фиксированной высоты.
- Internal `/entities` link parsing generalized to every official blockType slug (`new-releases`, `personal-artists`, `new-playlists`, `mixes-music` и т.д.) и query form `/entities?blockType=...&blockId=...`, поэтому future/current view-all routes не падают во внешний browser только из-за неизвестного slug.
- Entity-type polish по extraction: artist cards в `/entities`/shelves теперь используют canonical round cover+shadow и centered two-line title без выдуманного genre subtitle; playlist cards сохраняют official artists/customDescription+likes модель. Covers всех entity cards получили exact Paper shadow `0 ±1px/4px` с theme-inverted `--ym-shadow-xl=.48` и `--ym-shadow-s=.24`. `MIX_CARD_ITEM` внутри `/entities` отделён от shelf `MixesGridMixCard`: реализован generic MixCard — full square secondary surface `.08→.12`, radius `8px`, vertical padding `10%`, horizontal `10px`, contained cover `56%` и centered bold title `20/20` (`14/20` mobile), до `100` server items.
- Canonical BlockEntities sticky header: `/entities` больше не прокручивает заголовок вместе с grid. Извлечённая official TextHeader модель перенесена в Rust: fixed header `--header-height=60px`, desktop content inset `96px`/mobile `80px`, back control + h1 `32/32` наверху, compact sticky h2 `22/26` после scroll, click по sticky header возвращает к началу; пустые server entity pages с title больше не показывают ложную ошибку.
- Canonical BlockEntities generalized: внутренние `/entities` теперь поддерживают editorial compilations, chart albums, podcast mixes route и server playlist catalogues; playlist/artist entities парсятся без внешнего fallback, covers prefetch общий для всех supported types, likes/track counts берутся из outer item payload. Entity grid приведён к extracted official layout: container breakpoints `618/815/1010/1206px` → `3/4/5/6` columns и exact `7` columns на viewport `>=1920px`, gap `24px` desktop/`12px` compact.
- Выбор языка интерфейса появился уже на экране входа, поэтому казахский/узбекский можно включить до авторизации.
- CI теперь проверяет, что каждая строка, проведённая через UI translator, имеет казахский и узбекский перевод (`scripts/check_i18n.py`).

### Изменено
- Home/non-music landing block spacing уточнён по `SkeletonBlock` CSS оригинала: headers получают desktop padding `12px` сверху и `16px` снизу, track containers — отдельный `16px` inline inset вместо generic `24px`; заодно уточнены exact Intl weekday abbreviations для KK/UZ и padding/colors concert date cell.
- «Топ концертов» переведён на актуальный official `WebNextNewConcertCard` (experiment у текущего аккаунта `on`): aspect-ratio `0.701`, ширины `170–210` и 5/6/7 колонок на desktop breakpoints, cover radius `m=8`, canonical `960x690_noncrop`, yellow ticket date `64×72` с month/day/weekday, metadata под обложкой (`title`, localized event kind + rating, city) вместо старого overlay/rank layout.
- NEUROMUSIC buttons на Home пересобраны по extracted CSS оригинала: carousel item `min-width:300/max-width:340`, точные thirds на `1240–1550` и quarters на `1550–1920`, title `headline-xs 20px` bold, `xxs=20px` play icon, canonical BlockHeader + hover controls вместо custom full-width row.
- Второй проход дизайна по официальному desktop-канону: экран входа стал полноэкранным welcome-экраном с оригинальной generated concert-stage сценой, официальными пропорциями логотипа/типографики и одной основной кнопкой входа; «Коллекция» открывается canonical overview с hero «Мне нравится», двухколоночным preview и server-derived порядком полок любимых исполнителей, плейлистов, альбомов, подкастов и книг; настройки «Моей волны» перенесены в правый floating popover `430×670` и используют серверные restriction seeds/images `/rotor/wave/settings`; нижний плеер получил full-width background progress wash и canonical hover-reveal для buffer/waveform/seek controls.
- Третий polish-проход официального desktop-канона: player capsule теперь занимает всю ширину desktop shell под sidebar, как в актуальной desktop grid раскладке; sidebar получил горизонтальный generated yellow SVG wordmark и compact mark, canonical строки навигации `48px` с radius `24px`; плеер получил exact average-cover HSL background, sonata order `like → shuffle → transport → repeat → dislike`, hover-only top-edge seek strip, vertical volume popover `84×216` и звуковой popup с header `24/26` и canonical качеством `Превосходное → Оптимальное → Экономичное`, canonical enable toggle, preamp slider и десятью canonical frequency sliders высотой `9rem` `60–16k` (canonical upward dropdown со всеми 19 official presets, exact curves/localized names и independent custom persistence; DSP использует official ten-band lowshelf/peaking/highshelf chain с `Q=1`); sidebar pin rows приведены к canonical `40px` cover/`13/18` controls-s metrics, а collapsed nav hitbox — к `48×48`; fullscreen «Сейчас играет» переработан под extracted official modal: flat average-cover background, canonical poster `400/384/336px`, hover-only poster controls, split sync-lyrics/queue режим `25vw/50vw` с official queue insets `9vh` и centered scroll padding `max(50vh-9vh-player/2,9vh)`, centered bold synced lyrics `max(32px,2.5vw)` с active scale `1.2`, opacity cascade `1/.3/.1` и canonical close/context/queue/sync/like placement; основные страницы используют title `32/32` и desktop padding `32px`; welcome/sidebar получили generated center/left brand assets с русской и английской canonical компоновкой логотипа, а auth heading больше не даёт лишний третий перенос на desktop width. Entity cards получили canonical hover-control layer поверх cover: scrim `.64`, pin top-right, filled play `48px` bottom-left, menu/like `32px` bottom-right, exact entity-s `13/18` medium typography, three-line `60px` text reserve, direct play context без click-through в detail, responsive carousel width `170–210px` по official breakpoints `1240/1400/1690/1920` и скрытые native scrollbars у horizontal carousels; block headings приведены к heading-m `24/26` bold. Entity detail pages альбома/плейлиста/артиста получили canonical header grid: cover `204×204` (`168px` mobile), gap `24px`, title `48/48` или `26/28` по official length threshold `25`, metadata label-m `14/20`, exact averageColor gradient `340px` с alpha `.7/.15`, circular secondary pin/like/overflow controls `40px` и primary Listen pill `40px`.
- Canonical non-music track rows polish: open-playlist episodes теперь предзагружают exact `100x100` episode covers, используют official `40px` cover cell с radius xs `4px`, adaptive white/black `.08` hover scrim и direct filled 24px play/pause glyph без non-canonical circular backing; generic invented `Книга/Подкаст` chip убран. Podcast secondary line приведён к official PodcastMeta: parent podcast title plus localized publication date (`Сегодня/Вчера` или localized day-month), а не «Неизвестный исполнитель».
- Server-driven `MIXES_GRID` в «Книгах и подкастах» теперь разбирает canonical item payload (`title`, `weblink`, first cover/color) и рендерит official category cards: square responsive item `170–210px`, plate `60%`, offset subcover `calc(100%-16px)×8px` с theme border `.08` и server color, `8px` cover overlap, radius `6px`, centered bold title `20/24` с clamp в две строки, responsive columns `5/6/7` и hover scale `1.05` поверх plate.
- Editorial compilation shelves в «Книгах и подкастах» теперь открываются как canonical internal BlockEntities page по `/entities/editorial-compilation/<id>`/`non-music-editorial-compilation/<id>`: приложение вызывает official `/landing/block/<id>/entities?page=0&pageSize=100`, показывает server title, responsive entity grid с canonical hover controls/chart metadata и back/forward navigation вместо external browser fallback. Open-playlist BlockHeader cover приведён к exact shared `BlockHeader` geometry оригинала: `58×58px` image container, radius `s=6px` и CDN size `80x80` вместо неcanonical `64px/400x400`.
- Заголовки server-driven non-music блоков получили canonical BlockHeader link behavior: если skeleton отдаёт `viewAllAction`, heading `24/26` показывает right-arrow `24px` с gap `4px` и hover translate `8px`; playlist headers используют internal `/users/<uid>/playlists/<kind>` navigation, а unsupported editorial compilation links открываются как external fallback.
- `CONTINUE_LISTEN` в «Книгах и подкастах» реализован по canonical server payload оригинала: root skeleton подключает `/landing-blocks/non-music/continue-listen?type=ALL`, разбирает `lastPlayed` с album/playlist context, `durationTotal/durationLeft`, stream progress и base items `bookshelf/newEpisodes` с первыми двумя covers/colors. Раздел использует exact three-card layout `84px` с responsive `3/2+1` columns, max card `548px`, gaps `16/8px`, title `24/26` или compact `16/24`, chevron hover-shift `8/6px`, fixed official purple/magenta base backgrounds `#60357e/#912061`, independently regenerated geometric illustrations `83×82`, one/two-cover stack `58/48px` с opacity `.5`, audiobook remaining-time formatter и circular progress ring `14px` в pure yellow `#ff0` поверх plus-pressed white `.24`; play control возобновляет текущий episode или запускает last-played track, а заголовок и count/time strings используют exact RU/EN/KK/UZ wording.
- Server-driven non-music landing переведён на canonical lazy architecture официального клиента: root `CONTINUE_LISTEN` занимает один из двух initial preload slots, поэтому каждая вкладка предзагружает только первый editorial block; остальные server blocks сохраняются как skeleton placeholders с exact measured heights (`promotions 342`, compilation `316`, open playlist `310`, chart `322`, mixes `240`) и догружаются parallel/per-block только при приближении к viewport вместо immediate full `/landing/block` pass. Переключение вкладок сбрасывает scroll к началу, как в official landing controller.
- Non-music episode rows докопаны до canonical `PodcastMeta`/`ListeningProgress` официального клиента: horizontal card radius стал exact `s=6px`, stream progress больше не рисуется жёлтой bar-копией под текстом, а перенесён в right-side grid zone как monochrome circular progress `14px/stroke2` (`#e6e6e6` active dark, `#1a1a1a` light; inactive `#4d4d4d`/`black 24%`) с exact remaining-time formatter и check state; `CONTINUE_LISTEN` time formatting исправлен по official `formatTimeLeft(..., false)` без лишнего prefix для <1h.
- `CONTINUE_LISTEN` polished further по exact CSS/JS оригинала: bookshelf/new-episodes illustrations теперь render at canonical contained `60×59` inside padded content instead of oversized full-bleed art, two-cover stack uses exact diagonal offsets (`+10px/+10px`, second cover `opacity .5`), card radius switches `12px→8px` at the official `<=768px` breakpoint, and the independent new-episodes illustration recreated as high-resolution layered magenta geometry (`332×328`) rather than a crude low-res zigzag.
- Non-music editorial promotions получили exact `Cover withShadow` оригинала: paired vertical shadow `0 ±1px/4px` с `--ym-shadow-s` (`white 24%` dark, `black 24%` light), а hover overlay усилен до более близкой аппроксимации canonical `brightness(1.2)`.
- Lazy skeletons в Books & Podcasts больше не generic square-cards для всех блоков: extracted official shimmer layouts теперь различают editorial promotions (`1.5` wide covers `radius12`, exact title/subtitle widths), open playlists (`56px` rows, `40px` covers, two-column shimmer) и entity shelves (`square cover + 75%-width pill title`), с exact theme shimmer gradient (`rgba(41,41,41,.5) → rgba(94,94,94,.3)` dark / light inverse) и pulse animation.
- Wave aura пересобрана как единая canonical fixed-brand flame: viewport-sized cropped square, measured irregular hot contour с широкой левой mass, concave right-middle neck и smaller right extension, yellow/orange/red/magenta distribution, thin horizontal streaks и отдельная bright-light композиция; palette/mood больше не окрашивают flame. Multicolor sprite рендерится как direct cached WebP `img`, потому что GPUI SVG pipeline monochrome-tintирует embedded raster, а embedded bytes больше не копируются на каждый render.
- Wave flame получила extracted fallback motion model официального клиента: четыре deterministic one-second morph keyframes crossfade-перетекают по triangular weights на canonical `25fps`; цикл `4s` во время активного playback и `5s` в idle/paused ambient режиме, как playbackRate `1/.8` у official video. Фирменное пламя больше не замирает на паузе в GPU quality modes, а `Эконом`, software-rendering `Авто` и system Reduce Motion сохраняют статичный кадр.
- Второй reverse-проход Wave flame заменил hand-tuned contour approximation на independent shader-model rasterizer: три noise-displaced radial layers, angular triangular-noise spark LUT, canonical radii/widths/strengths/offsets/rotations, half-resolution simplex-noise cache, measured representative shader-time window, corrected canonical-frequency horizontal framing и restrained baked audio envelope, empirical warm fallback palette и разные canonical scalar backgrounds `.0705/.9607`. Третий rasterizer-проход исправил alpha semantics: shader RGB уже composited от themed background, поэтому WebP теперь хранит straight-alpha inverse compositing; широкая low-alpha дымка больше не затемняется второй раз, а hot core/haze совпадают по ширине с official fallback. Procedural keyframes имеют organic horizontal sparks, morphing yellow/white hot mass, orange/red body и magenta upper/right fringe без копирования proprietary shader source, raster pixels или video.
- «Книги и подкасты» перестали зависеть от заблокированного общего каталога `/landing3`: раздел переведён на canonical server-driven архитектуру оригинала `/landing/skeleton/non_music` + `/landing/block/...`, с localized skeleton через `Accept-Language` (`ru/en/kk/uz`), server order вкладок «Книги/Подкасты», parallel preload первых editorial blocks с progressive background completion остальных server shelves, promotions aspect-ratio `1.5`, album/chart shelves и canonical two-column open-playlist episodes (`4` rows per column, measured official block height `310px`). Это также восстанавливает реальное editorial-наполнение раздела даже когда broad catalog endpoints отвечают `451`.
- Vibe hero control получил canonical text treatment: заголовок `32/48` (`34px` от `1920px`) теперь использует multi-strip approximation official vertical alpha-gradient `.92→.72` вместо uniform alpha, icon сохраняет exact `.72`, hitbox получил official responsive min-width `370/350/300/250`; standalone Customize приведён к тому же canonical pill `24/14px`, white `.08/.12` и filter icon, что и Home hero.
- Fallback overlay Волны выровнен по exact oversized media square из официального CSS: inset content-color shadow `30px` и bottom gradient `100px` следуют за центром/размером flame, а не hero rectangle. Автоматические ошибки Home/Library больше не дублируются техническими toast поверх canonical unstable/inline states.
- Account menu приведён к external Yandex User-ID канону: desktop panel `320px`, official row/submenu metrics и dark/light tokens, localized language/appearance submenus, real circular Passport avatar `56px` в меню и `34px` в sidebar через Yandex ID metadata; image clipping исправлен на уровне самого `img`, поэтому rounded/circular covers больше не остаются квадратными.
- Player controls для canonical new-wave layout исправлены на exact visual order `dislike → shuffle → previous/play/next → repeat → like`.
- Canonical landing tabs получили overlapping circular cover stack: до трёх `36px` обложек с exact `-10px` overlap, сохранены canonical `58px` pill metrics и hidden horizontal scrolling.
- Micro-polish canonical unstable artwork и Vibe aura: independently generated split-heart теперь использует procedural fine-grain metallic texture и asymmetric tonal separation ближе к extracted official monochrome reference без копирования proprietary assets; hero aura получила procedural horizontal flame silhouette с тонкими streaks, fixed orientation, magenta upper/right fringe и orange/red lower body по extracted official fallback вместо rotating diffuse vapor.
- Четвёртый polish-проход exact track rows: строки треков приведены к официальному `CommonTrack` канону — высота `56px`, radius `8px`, inline padding `8px`, entity-m `14/20` medium, exact list hover `white/black .08`, cover `40×40` с radius `4px` и composite scrim, album rows используют numbered `28×28` cell, controls bar получил hitboxes `40×40` и gap `16px`, duration заменяется context ellipsis на hover, unliked heart скрыт до hover, hover cover/number заменяется filled circular play/pause glyph `24px`; context menu приведён к exact generic popover `275px` с label-m rows `36px`, radius `16/8px`, leading icons `20px` и bottomEnd-like anchor от кнопки ellipsis без выхода за правый край.
- Пятый polish-проход canonical Track Modal: desktop click behavior приведён к официальному `CommonTrack` — одиночный click по строке открывает правую track sheet, двойной click запускает/перезапускает трек, а hover play на cover/numbered cell остаётся отдельным playback control с `stopPropagation`; persistent desktop background текущей строки убран, потому что в official client он mobile-only. Добавлена canonical right-side Track Modal шириной `430px` с inset `16px`, radius `16px`, close control `24/32`, centered dynamic title `48/48↔26/28`, artist meta, primary Listen pill с play icon и circular secondary like/overflow `40px` на exact secondary backgrounds `.08/.12`; sheet загружает album metadata, lyrics и до восьми similar tracks, показывает album card `58px` с official track/episode count, lyrics preview `16/24` на четыре строки с fade и localized `Читать полностью`/`Толық оқу`/`To‘liq o‘qish`, а similar tracks используют те же canonical `56px` track rows в двух колонках. Modal не блокирует desktop content pass-through и не закрывается при старте playback, как в official desktop sheet без overlay experiment.
- Шестой polish-проход carousel controls: карточные секции Home/Search/Collection/Artist получили canonical `BlockHeader` controls из официального клиента — две outline round arrows `36px` с gap `10px`, transparent background, `2px` border `#4d4d4d`/hover `#737373` и `20px` arrow icons, скрытые до hover по секции и полностью скрытые ниже viewport `768px`. Horizontal carousels теперь используют persistent GPUI `ScrollHandle`, программно scroll по half carousel width с throttle `420ms`, disabled edge state и smooth `300ms` ease-out движение вместо мгновенного jump; native scrollbar остаётся скрытым.
- Седьмой polish-проход carousel/search tabs: arrow scrolling теперь повторяет official `scroll-snap-type:x mandatory`/`scroll-snap-align:start` — interior positions выравниваются к началу ближайшей карточки, а clamped scroll на правом/левом краю сохраняет exact edge offset, поэтому лента реально доходит до последней карточки вместо остановки на ближайшем interior snap point. Фильтры Search приведены к exact official SearchPage tabs: horizontal scrollable row height `36px` с gap `8px`, pill background/border `#333`, hover `#4d4d4d`, `2px` outline, radius pill, max width `200px`, horizontal padding `16px`, controls-m `14/20` bold `#e6e6e6` и selected border pure yellow `#ff0` dark / blue `#0449c8` light вместо generic ghost buttons.
- Восьмой polish-проход Search header/input: Search переведён на canonical fixed header официального клиента — input и filter tabs остаются на месте при прокрутке результатов, а внутренний scroll принадлежит только results area. Извлечённая spacer scale исправлена на exact `xxl=24px`/`xl=20px`: desktop header получил top margin `24px`, input/filter margins `24px` и gap `20px`, что даёт official `64px` без фильтров и `120px` с фильтрами. Search input приведён к exact generic Input/SearchInput: min-height `40px`, radius pill, horizontal padding `12px`, gap `8px`, default 1px stroke `#4d4d4d` dark / black `.3` light, hover 2px stroke `#808080` dark / `#737373` light, focus background white `.08` dark / black `.07` light, focus 2px stroke `#e6e6e6` dark / black light, label-m `14/20` medium, search icon `24px` и exact localized placeholders `Трек, альбом, исполнитель` / `Track, album, artist` / `Трек, альбом, орындаушы` / `Trek, albom, ijrochi`.
- Девятый polish-проход Settings: страница настроек приведена к exact official subpage/list канону — sticky header `80px` с title `32/32`, контентная колонка `482px`, desktop padding `24px`/mobile `16px`, major item spacing `32px`, title `16/24` bold `#e6e6e6`, description `12/18` medium white `.5`. Boolean controls переведены с ghost chips на canonical switch rows: track `32×20`, thumb `16px` с inset `2px` и travel `12px`, unchecked background white `.08`/black `.07`, checked pure yellow `#ff0` с black thumb; первая партия покрывает Interface, Crossfade, track notifications, word-sync lyrics и auto-update. Скролл настроек перенесён во внутренний results container, поэтому заголовок остаётся fixed как в официальном subpage layout. Повторный extraction secondary-outline tokens исправил ранее перепутанные hover colors: exact dark hover `grey`/`#808080`, light hover `#737373`; carousel arrows переведены на exact opaque stroke/icon colors включая disabled `#333`/black `.12` и `#4d4d4d`/black `.24`, а unchecked Settings thumb — exact white `.5`/`.64` в обеих темах.
- Десятый polish-проход desktop player controls: центральный sonata cluster приведён к exact official geometry — outer order `like → shuffle → previous/play/next → repeat → dislike`, outer gap `32px` desktop/`16px` до `1280px`, central transport gap `4px`; hitboxes/icons измерены по generic Button + explicit icon classes: like/dislike `44px` с icon `24px`, shuffle/repeat `32px` с icon `24px`, previous/next `44px` с icon `20px`, play `40px` с icon `20px`. Rust перешёл с generic icon-buttons (которые force `.75×hitbox` icon size) на base accessible buttons, поэтому hitbox, glyph size, keyboard focus и accessibility label одновременно совпадают с canonical metrics.
- Одиннадцатый polish-проход desktop player meta/volume: правая группа плеера приведена к exact official composition `sync lyrics → queue → sound settings → volume` с gap spacer-l `16px`; text buttons получили canonical `32px` hitboxes и `24px` glyphs, queue/sync-lyrics корректно disabled при отсутствии entity/lyrics, а base controls сохраняют fixed hitboxes без flex shrink. Vertical volume hover popover исправлен по extracted ChangeVolume CSS: visible wrapper `44×216px` (внутри invisible hover container `84×216`), radius xxl `24px`, border secondary-outline `#4d4d4d` dark / black `.3` light, exact padding `12/8px`, popover background `#1a1a1a` dark / `#f5f5f5` light и alignment над центром volume button.
- Двенадцатый polish-проход Sound settings/Equalizer sheet: звуковой popup переработан в exact canonical right-side sheet официального desktop client — width/max-width `430px`, bottom/right inset `16px` внутри content root, transparent overlay без dimming, header `24/26` с exact `20/16px` padding и icon close, square full-width quality rows `24/12px` с hover white `.08`, trailing check `20px` и exact descriptions `12/18` white `.5`. Equalizer получил canonical collapse behavior: sliders/preset selector unmount при выключенном toggle; wrapper использует top margin `24px`, bottom margin `32px`, horizontal padding `24px`, expanded content top/row gaps `16px`, slider area `144px` и canonical switch `32×20`. Preset selector исправлен по extracted Dropdown CSS: transparent outlined reference `46px` radius `32px` вместо filled secondary button, upward dropdown со смещением `-40`, width `378px`, max-height `500px`, background `#292929`, radius `12px`, square rows `16px` padding, label-s `13/18` и trailing check только у выбранного preset.
- Тринадцатый polish-проход player metadata/empty state: нижний desktop player приведён к exact official symmetric layout — info/meta получают одинаковые flexible side regions вместо фиксированных `400/320px`, поэтому sonata центрируется объективно по центру окна; player root использует exact `8px` horizontal padding без root gap, info card — gap `8px` и end padding `16px`, cover `64×64` radius `8px`. Metadata приведена к canonical TrackMeta: title/artists `14/20` medium, title `#fff`, artists white `.5`, context-menu button inline after title; убраны неcanonical quality badge, content-type chip и третья mini-lyrics строка. Пустой player теперь как в официальном клиенте не показывает искусственный “Nothing playing” placeholder; cover hover получил exact black `.5` fullscreen overlay с circular `40px` control, а single/double click по metadata открывает Track Modal/fullscreen player по canonical behavior.
- Четырнадцатый polish-проход Main Home/landing: hero Моей волны приведён к exact official composition — высота `56vh` с минимумом `500px`, полное bleed-заполнение content panel без внутреннего card radius, canonical `32/48` black title (`34px` на `>=1920px`) и `24/40px` play glyph. Убраны неcanonical quick-cards и floating pills из hero; «Для вас/Тренды» перенесены в official landing tab strip сразу под hero, с exact `58px` tabs, `36px` cover, `20/22` heading title, `13/18` subtitle, transparent unselected state и white `.08` selected state. Табы теперь переключают landing-контент на месте: персональные shelves отделены от trend shelves; убран artificial max-width cap и spacing приведён к `24/16px` canonical flow. Дополнительно кнопка «Настроить» в hero теперь открывает canonical Vibe Settings modal на месте, а не route navigation; панель получила exact Main Home popover `#1a1a1a` 90%, width cap `410px`, почти full-height геометрию `7/7/9px`, radius `16px`, padding `12px`, heading-s `22/32`, outside-press close, text-only context pills `12/20px`, diversity cards `102px`, exact mood/settings typography и корректное absolute-positioning кнопки «Настроить» без смещения центрального play control. Ошибка landing теперь использует canonical `UnstableMusicScreen` `50vh` с локализованным exact copy, центрированной типографикой `26/28 + 16/20` и отдельно сгенерированной monochrome-heart графикой `164px` вместо копирования proprietary artwork. Sidebar account widget приведён к canonical UserProfile: height `80px`, avatar `34px`, gap `16px`, username controls-m `14/20`; убраны non-canonical chevron и строка «Без Плюса». Sidebar logo доведён до exact official composition `171×48`: верхняя строка больше не растягивается на ширину нижней, RU/EN используют canonical proportions viewBox. Добавлен canonical persistent collapse control: narrow edge pill `16×28px`, hover-only visibility, exact `204/72px` expanded/collapsed sidebar и icon-only collapsed navigation. Sidebar pins исправлены по official pinsCollection semantics: показываются только pinned entities, добавлены pinned albums/artists с canonical subtitles/covers, убран persistent bookmark glyph. Standalone Wave inactive state переписан под canonical VibeBlock без лишнего yellow CTA/copy cluster; Books & Podcasts стал отдельной dedicated страницей без Collection tab strip. Hero aura дополнительно пересобрана по extracted official fallback video: compact irregular yellow/orange flame core с magenta edge вместо diffuse purple nebula; sprite сгенерирован процедурно, official media не копируется. Также применены exact CSS-слои official VibeAnimation: opacity `.8`, edge/bottom content fade вместо diagonal scrim. Pins scroll container получил exact hidden-scrollbar/fade/insets, а unstable artwork заменён более близкой independently generated asymmetric chrome split-heart approximation. Добавлен canonical footer со ссылками/legal disclaimer/copyright на Home, Collection/NonMusic и Settings с exact extracted RU/EN/KK/UZ strings. Hero aura дополнительно сжата до horizontally elongated fixed-orientation flame, а sidebar icons заменены на ближайшие canonical metaphors: sparkle/note/book/heart. Центральный Vibe control приведён к exact extracted secondary default button geometry/filter icon/alpha tokens. Sidebar logo разделён на white service line + yellow Music wordmark ближе к extracted official composition. Settings перестроены в canonical sparse list: Lite/Equalizer/Crossfade сверху, остальные extended controls за row «Дополнительные настройки», footer bottom-pinned. Books & Podcasts error surface приведён к canonical unstable screen без лишнего subtitle/empty card. Settings получили canonical centered Hot keys/About dialogs и official media-key mapping (`K/M/F/D/N/P/J/L/W/arrows`), volume mute теперь использует distinct muted icon. Account menu получил canonical Support/Theme/Language actions; light theme исправлен по extraction: bright Vibe aura без black frame, black vibe controls и sidebar logo с black backing/yellow star. Navigation приведена к actual new-wave desktop model: Search/My Vibe/For you and Trends/Books & Podcasts/My Collection; Stations/Chart/Settings убраны из sidebar, а ошибки/notice перенесены в canonical bottom-center BaseNotification без красного текста.

- Sidebar navigation получила independently recreated canonical filled metaphors официального desktop-клиента: irregular My Vibe burst, solid music note, book/podcast composite и heart-over-tray Collection с filled selected состоянием; proprietary sprite geometry не копировалась. Иконки закреплены `flex-shrink:0`, чтобы длинные localized labels не сжимали их до невидимости.
- Desktop playerbar получил independently recreated canonical control/meta metaphors официального клиента: like/dislike hearts (dislike с diagonal slash), solid previous/next/play/pause, sync-lyrics stem+lines, playQueue bullets+lines, settings horizontal sliders и compact volume/volume-off speaker shapes. Desktop sonata side regions переведены с вычисленных fixed widths на official `flex:1` layout с shrink-resistant центральным cluster; compact/narrow fallbacks сохранены. Empty/disabled состояние получило exact tokens `#4d4d4d` text и `#333/#ccc` disabled play background с `#4d4d4d/#a3a3a3` glyph. Cover fullscreen overlay получил exact official diagonal expand metaphor и radius `6px` вместо generic maximize glyph. CHART_ALBUMS в «Книгах и подкастах» получил canonical podcast chart cards: exact chart column `28px` под обложкой, position/progress arrow, real likes count и album-cover radius `6px`; promotions hover теперь приближает exact `brightness(1.2)` мягким white-overlay. Non-music player meta получила canonical speed control перед syncLyrics: numeric `1x/1.25x/1.5x/1.75x/2x` button циклит официальную последовательность одним кликом. Для non-music sonata добавлены canonical rewind controls `-15s/+30s` после shuffle и перед repeat, с independent vector numeric glyphs. Proprietary sprite vector paths в git не копировались.

### Исправлено
- Account-scoped callbacks теперь fenced by `account_epoch`: delayed Home/sidebar/liked/library/search/Wave responses от предыдущего аккаунта не могут перезаписать данные после logout/relogin; logout честно сообщает ошибку удаления token file и документирует priority `YANDEX_MUSIC_TOKEN` из environment.
- Progressive Range seek больше не зависает на repeated failed offset: failure возвращается explicit error, другой offset может восстановиться без stale bytes, а HTTP `206` принимается только с exact valid `Content-Range` start/length; `200/416` остаются explicit errors.
- Fresh native UI parity pass исправил четыре локальных дефекта: sync-lyrics control скрыт для треков без lyrics вместо false error panel, light player fallback соответствует canonical near-white surface, circular artist cards больше не отбрасывают rectangular shadow, Search не дублирует page-level API error transient toast.
- Local private storage hardened: bounded reads/writes, schema1 migration, atomic mode-600 commits, private mode-600 corrupt-file backup/recovery with an explicit startup repair warning, partial clear reporting, Unicode/NFKC search deduplication, bounded history/positions/bookmarks and separate `music:`/`longform:` keys. Write/load failures now surface instead of silently discarding user state; failed writes preserve the previous file. OAuth token persistence uses the same bounded atomic private-write model and reports save failure instead of swallowing it.
- Device Flow audit failure closed: explicit state machine with single-flight generation/cancellation, visible keyboard-focused cancel, bounded deadlines/polls, deterministic local injected transport, retry and protection from late success/error after cancel/logout.
- GPUI keyboard audit failure closed: logical Tab/Shift+Tab focus traversal and focus-visible styling for essential controls, fixed Enter/Space activation being swallowed by global shortcuts, representative modal/menu focus trap/restoration, wave-station access and Menu/Shift+F10 selected-track context menu.
- Sidebar truncation now reserves less inactive shortcut space: Russian labels remain fully visible while long KK/UZ labels still ellipsize cleanly.
- Added the complete evidence-backed `docs/READY_MATRIX.md` audit, deterministic queue regression coverage, contact sheets and silent native click-through recording.
- Kazakh/Uzbek long sidebar labels now truncate with ellipsis instead of hard clipping or compressing icons.
- Queue control now opens the canonical fullscreen right-side queue when playback is active; its rows use the full half-screen width with readable titles/artists, and Ctrl+Q closes back to the originating page.
- `W` keyboard toggle now closes fullscreen Now Playing back to the exact page it was opened from instead of depending on unrelated navigation history.
- Settings scroll теперь реально достигает Updates/diagnostics/footer даже с fully expanded advanced settings: intrinsic scroll content no longer shrink-compresses overflow.
- Queue page больше не dead-end: Ctrl+Q/queue control toggles back to the exact page/detail from which queue was opened.
- `/entities` sticky header again detects negative GPUI scroll offsets correctly: compact title/back header appears after scrolling and click-to-top works.
- Detail drill-down теперь сохраняет полноценную browser-like history даже при переходе Album→Album/Concert→Concert; back/forward восстанавливает entity и scroll position вместо потери промежуточной страницы.
- Settings advanced section снова скроллится при 1280×800: intrinsic-height scroll content больше не обрезает язык/интерфейс/playback controls.
- Library 451/error state получил compact retry control вместо dead-end empty state.
- Minimum-width player 768×650 больше не обрезает правые controls: lyrics/queue скрываются в compact chrome, sound overflow остаётся доступным.
- Search route теперь автофокусирует поле при переходе из sidebar, а 451/сетевой failure показывает explicit blocked-state с retry вместо ложного «Ничего не найдено».
- Track Modal/context/settings overlays получили hit occlusion; single-click Track Modal открывается после double-click grace, поэтому double-click снова запускает трек, а click outside context menu не пробивает в underlying row.
- Fullscreen Now Playing/Lyrics закрывает Track Modal/context menu, не оставляя поверх fullscreen посторонний sheet.
- Sticky Home tabs больше не живут внутри transformed scroll-content: overlay вынесен в sibling-layer и получил `occlude()`, поэтому клик по stuck tab не пробивает в underlying chart/track row и не открывает случайный Track Modal.
- Main landing доведён до official loading semantics: initial skeleton preload, progressive lazy blocks, hidden `LOAD_AND_SHOW` requests, reset scroll при смене tab, exact responsive concerts posters с rank/date/city/venue/rating, canonical artist-only music album subtitles и corrected desktop `%%` poster sizing.
- Home переведён на canonical server-driven `/landing/skeleton/main`: nested tabs с server title/subtitle/covers, parallel block loading с exact `countWeb` (`limit` для chart), real OPEN_PLAYLIST/CHART_TRACKS/EDITORIAL_COMPILATION/NEUROMUSIC shelves, internal `/entities` view-all и localized KK/UZ/EN/RU metadata через `Accept-Language`; legacy custom home sections больше не смешиваются с canonical landing.
- Hero My Vibe control дополнен exact `playVibe/pauseVibe` glyph geometry `28px` вместо обычного Lucide play/pause; canonical размер не зависит от breakpoint, а hover scale `1.05` остаётся GPUI-ограничением.
- `/entities` content inset исправлен фактически, а не только декларативно: canonical `96px` теперь находится внутри scrollable content, поэтому первая grid row действительно начинается под static TextHeader, как в оригинале.
- `/mixes` collage cards исправлены по exact official `MixCard`: DOM/source order `covers[2]→covers[1]→covers[0]`, а отсутствующие cover entries больше не повторяют последнюю обложку — показывается canonical image fallback с note glyph `75%`.
- `/entities` TextHeader пересобран по canonical static/sticky модели: верхний h1 `xl 32/32` с padding `24px`, отдельный sticky h2 `s 22/26` высотой `60px`, threshold scroll `10px`, gradient backdrop и скрытие static layer без перехвата hit-test.
- Settings list rows дополированы по `SettingsListButtonItem`: exact `xs` arrow `24px`, muted enabled color и hover translate `xxs=6px`; title остаётся canonical `label-l 16/24 bold` с line clamp.
- Flame sprites ещё раз пересобраны по measured shader search: representative window `t=50` убирает saturated angular-noise plateaus/rectangular clipping, horizontal fit возвращён к widescreen `1.25`, а alpha floor `1/255` не даёт WebP encoder подменять RGB полностью прозрачных пикселей saturated runs при runtime scaling.
- Non-music landing теперь соблюдает extracted desktop `--subpage-sticky-header-height: 6rem`: после абсолютного h1 визуальный контент начинается с canonical 96px top inset; linked-header arrows получили exact muted `primary-text-enabled` вместо bright fg.
- Non-music landing tabs исправлены по extracted `Tab_tab_size_m`: compact height вместо faux-58px, padding `8/16`, controls `14/20` bold, active secondary `.08`, hover `.12`; header/content/footer выровнены на canonical desktop padding `24/10` вместо первого 32px pass.
- Canonical flame sprites устраняют extraction regression: idle envelope больше не использует завышенный playback-audio response, horizontal fit исправлен на measured `0.82`, поэтому пропали rectangular clipping artifacts и starburst-иглы; silhouette теперь ближе к compact official fallback blob.
- `UnstableMusicScreen` доведён до extracted metrics оригинала: canonical media square `164px`, title `28/28`, description `16/20` с max-width `400px` и bright text; independent metal-heart asset пересобран в dimensional layered composition с measured official transparent bounds.
- Footer приведён к extracted Footer CSS: desktop explicit text ограничен canonical `70%`, copyright links используют `label-m 14/20`, hover links переключается в theme-specific `--ym-controls-color-primary-text-hovered`, а `/entities` content использует exact asymmetric padding `24/10`.
- `EDITORIAL_PROMOTIONS` теперь сохраняет canonical `action.weblink/deeplink`: internal `/album/<id>` открывается внутри приложения, а внешние promo/appmetrica links больше не становятся dead-click и открываются как в оригинале.
- Entity cards больше не обрезают title одной строкой: official AlbumCard/EntityCard использует `lineClamp=2` и `contentLinesCount=3`, поэтому title теперь занимает до двух строк в уже зарезервированных canonical `60px` meta.
- `EDITORIAL_PROMOTIONS` sizing/shadow выровнены по CSS оригинала: card aspect-ratio `1.5`, responsive width `300–436px` (`3`-column clamp на desktop), radius `m=8px` вместо `l`, paired cover shadow exact `0 +1px/4px` `--ym-shadow-xl` + `0 -1px/4px` `--ym-shadow-s`.
- Казахская и узбекская локализации расширены на контекстные меню треков/плейлистов/альбомов/артистов/плеера/аккаунта, tray labels и состояния паузы, auth screen, placeholders полей, accessibility labels, detail-page actions/empty states, книги/подкасты, playback-кнопки, состояния Home/Chart/Library/Wave и нижние разделы настроек; переключение языка сразу обновляет tray и placeholders без перезапуска.
- Пустой ответ Rotor для «Моей Волны» теперь показывает понятную локализованную ошибку вместо визуально неработающей кнопки; Chart и Library различают загрузку, ошибку и действительно пустое состояние.
- Исправлена неточная казахская строка точной подсветки слов и орфография узбекского предупреждения о сроке device-кода.


### Ограничения проверки
- Релиз собран только из open-source кода/сгенерированных clean-room assets: protected audio, lyrics, branding/assets и download artifacts Яндекса не включены.
- Fixture/regression playback использует synthetic non-musical local media и доказывает локальный transport/UI/storage pipeline, но не сервисный playback Яндекса.
- Catalog/search/Rotor/lyrics/service playback и live authorized comparison оригинального клиента зависят от региона, прав аккаунта и внешних `403/451`; эти внешние ограничения остаются задокументированными blockers в `docs/READY_MATRIX.md` и `docs/UI_PARITY_AUDIT.md`.
- Не выполнялись real account mutations для likes/playlists/Rotor feedback; auth проверялся только через user-authorized UI/device flow без публикации токенов или персональных данных.

## [0.9.2] - 2026-12-22

### Добавлено
- В интерфейс добавлены казахский и узбекский языки: основная навигация, команды и значимая часть настроек/библиотеки/поиска/истории/статистики/страницы станций переведены; часть detail-страниц, серверные и технические строки безопасно остаются на русском fallback.
- Нижний плеер и «Моя Волна» теперь показывают компактный бейдж фактического качества потока: жёлтый `FLAC` для lossless-потока и нейтральный `NQ`/`LQ` для balanced/efficient потока (`HQ` остаётся для legacy/high-quality ответов API).
- Обычный `Space` теперь ставит воспроизведение на паузу и возобновляет его как в основном окне, так и в mini-player; существующий `Ctrl+Space` сохранён.

### Изменено
- Страница «Станции» переработана визуально: карточки получили живые обложки, цветовой акцент по seed станции, тип станции, описание, крупную play-кнопку и более выразительные состояния наведения.
- Sidebar-карточка аккаунта больше не рисует искусственный круг с инициалом, если `/account/status` не отдаёт реальную аватарку.

### Исправлено
- Синтетическая fallback-подписка неофициального API (`falllback_id`, нулевой заказ, `no-information`) больше не показывается как будто реальный срок окончания Plus с датой, которая постоянно сдвигается вперёд.
- `Space` внутри полей ввода снова вставляет обычный пробел и не проглатывается глобальной клавишей pause/resume.
- `Ctrl+Shift+M` надёжно возвращает mini-player в основное окно после resize: root focus восстанавливается, а окно повторно активируется на следующем frame boundary.

## [0.9.1] - 2026-12-22

### Исправлено
- «Моя Волна» больше не дёргается при активном воспроизведении: периоды вращения vapor-слоёв зафиксированы, потому что зависимость периода от музыкальной энергии ломала фазу shared animation clock и могла давать видимые скачки/откаты rotation.
- Музыкальная реактивность ауры переведена на rate-limited визуальный envelope с быстрой, но ограниченной атакой и более мягким спадом: low/mid/high/pulse по-прежнему меняют цвет, яркость и форму под музыку, однако alpha/scale больших спрайтов больше не стробят резкими скачками PCM-окон.

## [0.9.0] - 2026-12-22

### Добавлено
- Таймер сна получил плавное затухание громкости за последние 15 секунд; режим «после текущего трека/главы» специально отключает crossfade-переход, чтобы трек действительно заканчивался остановкой.
- «Моя Волна» получила новые визуальные варианты `Mist` и `Halo`, а также отдельный `Minimal` quality profile для почти статичного фона с минимальным CPU на слабых системах.
- Главная получила локальные умные коллекции: часто слушаемое, забытые любимые, возврат к старому и короткий фокус; обложки коллекций дополнительно различаются, чтобы полка не выглядела повторяющейся.
- Плейлисты теперь экспортируются сразу в JSON, CSV и человекочитаемый TXT, а import понимает JSON/CSV/TXT, числовые id, Yandex track links и текстовые строки `Исполнитель — название` через поиск без сохранения аудио.
- Command palette стал динамическим локальным hub: кроме действий он находит треки/альбомы/артистов/плейлисты из уже загруженной коллекции и истории, поддерживает `Ctrl+N`/`Ctrl+P`, стрелки и запуск выбранного результата.
- История прослушивания сгруппирована по временной ленте «Сегодня/Вчера/дата», а локальная статистика дополнена более наглядными карточками, daily chart, сравнением недель, топом артистов и треков.
- Клавиатурная навигация расширена как дополнительный слой поверх мыши: списки выбираются стрелками, `Enter` запускает трек, `Ctrl+Enter` ставит следующим, `Shift+Enter` — в конец очереди, а focused row показывает доступные действия.
- Карточка аккаунта показывает реальный тип подписки/Plus, срок окончания, цену/провайдера и permissions, когда эти поля приходят из `/account/status`.
- Tray/menubar получил действия Like/Dislike в дополнение к play/pause/previous/next/show/quit там, где платформа предоставляет tray service.
- Linux MPRIS теперь публикует Volume, обрабатывает SetVolume/SetShuffle, OpenUri внешних Yandex links, Raise и Quit; explicit `DBUS_SESSION_BUS_ADDRESS` тоже считается доступным session bus.
- Уведомления о смене трека переведены на нативный `notify-rust`/D-Bus путь без зависимости от внешнего `notify-send`, показывают обложку и на Linux предлагают действия `Нравится`/`Не нравится`; быстрые серии переключений debounce-ятся, поэтому отправляется только финальный трек.

### Исправлено
- Устранено возможное пересечение id строк треков между разными списками/секциями, из-за которого GPUI uniform list мог переиспользовать неправильный row state.
- MPRIS больше не исчезает в сессиях, где доступен `DBUS_SESSION_BUS_ADDRESS`, но нет стандартного `XDG_RUNTIME_DIR/bus`.
- MPRIS `PlayPause` теперь надёжно переключает pause/resume: состояние управляется синхронным playback intent, а не задержанным UI polling, поэтому повторный системный toggle снова запускает воспроизведение.
- Context menu для объектов главной/новых релизов больше не подсвечивает лишнюю дорожку от края окна до кликнутой карточки.
- Однократный transient TLS/connection reset при получении stream-info больше не отменяет запуск трека: idempotent lookup повторяется один раз в фоне, а если сеть всё же недоступна, баннер показывает человекочитаемое сообщение без технического URL/query/signature noise.
- Начальная загрузка большой библиотеки больше не остаётся навсегда пустой после одного transient API/network failure: клиент автоматически повторяет полную загрузку до двух раз с понятным notice и показывает ошибку только если повторы тоже не удались.

## [0.8.0] - 2026-12-22

### Добавлено
- Memory-only smart prefetch заранее подготавливает следующий трек в `Сбалансированном` или два следующих трека в `Быстром` режиме без скачивания аудио на диск и делает переключение почти мгновенным; устаревшие prefetch-буферы автоматически вытесняются, а длинные главы/миксы не резервируют десятки мегабайт памяти заранее.
- Mini-player получил расширенный режим: увеличенная обложка, точный seek slider, dislike/shuffle/repeat/lyrics и более плавная компоновка поверх старого компактного режима.
- «Сейчас играет» переработан в cinematic layout: крупная обложка с accent halo/ring, динамический фон по цветам трека и полный набор transport/queue/lyrics действий.
- Караоке-тексты получили ручную синхронизацию ±0.5 секунды, режим крупного текста и opt-in точную подсветку слов через открытый каталог LRCLIB с fallback на построчный LRC Яндекса; offset применяется также к compact wave lyrics и запоминается отдельно для каждого трека.
- Vapor/Neon/Cinema режимы «Моей Волны» различают скорость, плотность, мягкость и реактивность ауры; low/mid/high/beat теперь влияют не только на brightness, но и на размер, позицию, прозрачность, форму и скорость слоёв.
- Плейлисты можно создавать, переименовывать, удалять, делать public/private, редактировать описание и загружать PNG/JPEG обложку прямо из detail view. В editable playlists добавлен локально отзывчивый drag reorder треков с optimistic UI, server commit и rollback при ошибке.
- Queue/playlist rows поддерживают drag handle, Ctrl/Cmd multi-select, Shift range и bulk actions; треки можно добавлять в один из первых пользовательских плейлистов через context menu.
- Context menu расширено share/copy link/open in Yandex/pin/radio по треку или исполнителю; pin теперь поддерживает playlists, albums и artists в библиотеке.
- Library получила фильтр, сортировку `Сначала новые`/`По названию`/`Сначала старые` и закреплённые элементы сверху для playlists/albums/artists/podcasts.
- Search получил live autocomplete через `/search/suggest` с chips, мгновенным keyboard jump и сохранением поведения существующей истории/категорий.
- Command palette умеет запускать Волну без мыши; shortcut hints второго уровня и keyboard-first list actions: focused rows показывают `Enter`/`Ctrl+Enter` badges, `Ctrl+Enter` ставит трек следующим, `Shift+Enter` — в конец очереди, `Ctrl+Shift+L` переключает like.
- Настройки получили переключатель уведомлений о смене трека и расширенный diagnostics panel: FPS, CPU/memory, renderer, network counters, audio output, stream label, progressive buffer и prefetch counts; отчёт копируется одним действием.
- Linux/macOS/Windows track-change notifications отправляются только при реальном переходе на новый трек, а не при первом запуске или обновлении metadata.

### Изменено
- Cold start стал ленивее и параллельнее: sidebar playlists подгружаются отдельно от Home, полная Library откладывается после первого кадра, а liked playlist keys идут независимым запросом.
- Empty states и skeleton cards/track rows получили мягкие Яндекс-акценты, shimmer и более спокойную типографику.
- На очень низких окнах inline karaoke «Моей Волны» сокращается до одной активной строки без контекстных строк и прогресс-полоски, поэтому текст остаётся доступен без обрезания transport controls.

### Исправлено
- Обложки плейлистов меньше 100×100 пикселей отклоняются локально понятной ошибкой: такие файлы Yandex API может обрывать без HTTP response вместо валидного кода ошибки.

## [0.7.12] - 2026-12-22

### Исправлено
- Карточка аккаунта внизу sidebar больше не вытесняется и не обрезается длинным списком плейлистов: playlist rows стали компактными однострочными, а сам список теперь занимает только свободное flex-пространство между навигацией и account action с внутренним scroll. На очень низких окнах второстепенный список скрывается, а expanded sidebar переходит в compact vertical density вместо обрезания основной навигации или account action.
- Первый запуск воспроизведения больше не считает transient startup underrun, отказ realtime priority, смену default route или кратковременно занятое устройство фатальной ошибкой. Если output stream всё же умирает, плеер молча пересоздаёт устройство и восстанавливает трек с текущей позиции до двух раз подряд; только повторный fatal переходит в понятное состояние «устройство недоступно», поэтому transient `snd_pcm_avail_delay`/`EIO` больше не должен требовать второго клика play.
- На экране «Сейчас играет» состояние/текст песни теперь идёт перед блоком похожих треков: рекомендации больше не появляются выше отложенного сообщения «текст не найден».
- Plus badge в карточке аккаунта больше не растягивается на всю ширину; нижняя карточка получила понятный chevron, а account-chip в широком topbar стал кликабельным, открывает тот же account menu, имеет hover state, truncation и скрывается на узких окнах вместо переполнения.
- Устаревшие подсказки Settings уточнены: пауза «Моей Волны» всегда статична, а Nebula/Aurora/Comet описаны по их реальному влиянию на vapor/Now Playing background.
- Progressive buffer indicator больше не показывает почти пустую серую полосу после HTTP Range seek: заполненность считается от byte offset текущего restart window, а не только от размера свежего хвоста.
- Fallback на другое физическое аудиоустройство теперь сохраняет fatal-error callback, поэтому silent output recovery работает и после полного исчезновения первого устройства.

### Производительность
- Recursive scan обложек/wave cache больше не выполняется синхронно на каждый render Settings или debug overlay: размеры считаются один раз в background при запуске/входе в настройки и затем используются из памяти. На большом cache это убирает повторные десятки миллисекунд filesystem work из UI-thread render path.
- Enumerating cpal output devices также ушёл из synchronous navigation в background при входе в настройки.
- Station icons теперь запрашиваются как `120x120` вместо `300x300`: они остаются sharp на 2× display при размере карточки 58 px, но требуют заметно меньше сети, decode time и texture memory.
- Первая batch-сессия «Моей Волны» запрашивается заранее при входе и переиспользуется при открытии страницы без autoplay: нажатие «Запустить Волну» использует уже готовые треки вместо повторного API round-trip, а клик во время догрузки корректно запускает воспроизведение сразу после завершения запроса. Первый трек дополнительно prefetch-ится в память при явном открытии Волны, а в режиме `Быстрый` — уже после входа.
- `YandexClient` теперь переиспользует общий reqwest connection pool: повторные API/CDN TLS handshakes не оплачиваются заново для каждой страницы, stream-info lookup или progressive audio start.
- Первый audible frame больше не ждёт MP3 duration probing с двумя HTTP Range запросами к концу и началу потока: decoder стартует в sequential non-seekable режиме, а seekable decoder пересобирается лениво только при фактической перемотке. Seek forward/backward после этого сохраняет HTTP Range и не возвращает трек к нулю.

### Документация
- README дополнен описанием account card/account-chip и их меню; гигантская историческая benchmark-таблица свёрнута в краткую актуальную сводку, а полная история и методика остаются в `docs/benchmarks.md`.
- English overview синхронизирован с новым описанием account UI.

## [0.7.11] - 2026-12-22

### Исправлено
- Light mini-player, открытый напрямую из активной immersive «Моей Волны», больше не сохраняет чёрную title-bar полосу от тёмной сцены: immersive chrome по-прежнему остаётся чёрным в самой Волне, а обычный mini-player корректно следует светлой/тёмной теме интерфейса.

### Документация
- Полностью обновлён основной набор README-скриншотов по живой регрессии: Home, Search, Stations, Chart, Queue, Settings, shortcut hints, context menu, light/dark themes, adaptive rail, mini-player, Now Playing, podcasts и audiobook detail.
- Benchmarks дополнены актуальными размерами release artifacts `0.7.x` для Linux/macOS/Windows; verification фиксирует полный проклик и найденный/исправленный mini-player regression.

## [0.7.10] - 2026-12-22

### Исправлено
- Vapor-аура «Моей Волны» больше не живёт отдельной ambient-анимацией: на паузе и в inactive-состоянии она полностью статична, а движение появляется только во время реального воспроизведения. `Эконом` тоже гарантированно исключает любые timed transformations и music-reactive изменения.
- Live low/mid/high analysis больше не залипает почти в максимум на громкой музыке: нормализация RMS стала экспоненциальной, поэтому тихие и громкие моменты дают разные уровни энергии вместо одинаково насыщенного свечения.
- Палитра обложки снова реально применяется: cover cache использует нейтральное расширение `.img`, из-за которого `image::open` всегда отказывался декодировать JPEG/PNG по расширению. Теперь формат определяется по содержимому, поэтому цвет ауры меняется вместе с обложками треков.

### Изменено
- Добавлен отдельный onset/pulse detector поверх live PCM analysis: атаки баса и середины дают короткие заметные вспышки масштаба/яркости, а затем пульс плавно затухает. Реакция управляет не только размером, но и оттенком, насыщенностью и светлотой vapor-слоёв, поэтому разные моменты одного трека визуально различаются.
- Live PCM теперь почти полностью доминирует над offline waveform fallback: последний служит только лёгким стабилизатором, а не маскирует реальную динамику воспроизведения.
- Объективная проверка анимации расширена brightness/color variance и новым `scripts/analyze-wave-reactivity.py`, который сопоставляет захваченную яркость/цвет с logged low/mid/high/pulse и измеряет корреляцию, а не только наличие любых изменившихся пикселей.

## [0.7.9] - 2026-12-21

### Исправлено
- Устранён моментальный фриз при первом переходе в «Мою Волну» на macOS/GPU-системах: сцена больше не растеризует несколько огромных векторных SVG с runtime Gaussian blur в кадрах размером больше тысячи пикселей. Органическая форма теперь заранее запечена в четыре маленькие monochrome vapor alpha-textures, которые встраиваются в SVG как raster images, один раз декодируются в sprite atlas и дальше двигаются как scene-sprite transformations. Это убирает дорогую первую растеризацию и резко сокращает объём per-layer raster work.
- Края vapor-textures принудительно уходят в нулевую alpha, поэтому при вращении upscale sprites не появляются прямые швы или треугольные артефакты на границе tile.

### Изменено
- Точный круг/ореол заменён активным нерегулярным gaussian vapor ring: непрерывное кольцо остаётся читаемым, но не является геометрически ровным, а его форма собрана из мягких дымных blob-структур, Fourier/turbulence noise и широкого центрального провала. Слои вращаются в разные стороны быстрее прежнего, а дополнительный wisps-pulse даёт заметное дыхание яркости без пересборки интерфейса.
- Live PCM low/mid/high analysis сохранён и теперь управляет масштабом/яркостью vapor-слоёв: бас раскрывает общее кольцо, середина усиливает wisps и pulse, верх добавляет лёгкое расширение дымки. Пауза и стартовый экран остаются спокойным ambient-режимом, `Эконом` полностью статичен.

## [0.7.8] - 2026-12-21

### Изменено
- Полноэкранное diffuse-облако «Моей Волны» полностью заменено круглой генеративной аурой: тёмный центр, яркий органичный ореол, мягкие вращающиеся wisps и свечение, которое расходится и уходит в тёмные края сцены. Композиция остаётся крупной и immersive, но больше не выглядит размазанным облаком или статичной bitmap-картинкой.
- Аура построена из векторных closed-shape SVG слоёв с blur/gradient masks и двигается как scene-sprite transformation: вращение, масштаб и прозрачность обновляются без пересборки всего интерфейса. В `Баланс` целевая частота снова до 30 fps при воспроизведении и около 20 fps в ambient-режиме, в `Полные` — до 60/30 fps; `Эконом` остаётся статичным.
- Добавлен настоящий live audio tap перед выводом звука: PCM окнами около 100 мс разделяются на low/mid/high полосы, сглаживаются attack/release-инерцией и напрямую меняют масштаб и яркость ореола. Низкие частоты управляют общим дыханием и глубиной свечения, средние — выразительностью wisps и смещением rim, высокие — блеском rim, поэтому реакция заметна во время музыки и затухает на паузе.
- Настроения снова имеют предсказуемые палитры независимо от обложки: энергия — тёплый жёлто-оранжевый ореол, спокойствие — сине-фиолетовый, счастье — розово-красный, электроника — холодный неоново-синий. Обложка используется как fallback только когда настроение не выбрано.
- Растровое разрешение aura-sprites уменьшено относительно финального размера с компенсирующим upscale: мягкие blurred/gradient слои сохраняют тот же визуальный размер, но требуют заметно меньше texture memory и меньше работы software rasterizer'а. Дополнительные pulse/inner-rim слои остаются только в режиме `Полные`.

## [0.7.7] - 2026-12-21

### Изменено
- «Моя Волна» пересобрана из компактного центрального организма в полноэкранную облачную ауру: многослойное дымное plasma-поле заполняет immersive-сцену, интерфейс остаётся неподвижным поверх него, а левое негативное пространство широкого окна стало частью композиции.
- Облако использует два заранее декодированных bitmap-слоя с разными длительными периодами, opacity morphing, дыхание, drift и независимое масштабирование по осям. Движение выглядит медленной органичной сменой объёма, а не коротким повторяющимся циклом или вращением шарообразного объекта.
- Музыкальная реакция стала мягче и заметнее одновременно: low/mid/high envelopes интерполируются между аналитическими кадрами и получают attack/release-инерцию, после чего bass/mid/high плавно влияют на плотность, дыхание и смещение облака без резких эквалайзерных скачков.
- Настроения сохраняют разные облачные палитры: огненная энергия, сине-фиолетовое спокойствие, розово-красное счастье и неоново-синяя электроника. Cover-derived accent дополнительно тонирует верхний край сцены, тёмный titlebar Волны больше не остаётся белым в светлой теме, а sidebar в активной immersive-сцене стал заметно прозрачнее, чтобы облако визуально продолжалось через весь экран.
- Стартовый экран и пауза получили более читаемое медленное ambient-движение; `Баланс` по-прежнему целится в 30/20 fps playing/ambient, `Полные` — в 60/30 fps, а `Эконом` и software rendering в `Авто` остаются полностью статичными.

## [0.7.6] - 2026-12-21

### Исправлено
- Устранён эффект слайд-шоу у организма «Моей Волны»: `Баланс` обновляет живую сцену до 30 fps во время воспроизведения и до 20 fps в ambient-режиме паузы/стартового экрана, а `Полные` — до 60/30 fps вместо прежних 5/2 и 10/4 fps. Механика bitmap crossfade, дыхания, масштабирования и смещения сохранена, но движение теперь воспринимается как непрерывная анимация, а не редкая смена кадров.
- `Авто` по-прежнему выбирает плавную сцену на GPU и полностью статичный `Эконом` при software rendering; настройки теперь прямо объясняют fps-ориентиры режимов.

### Добавлено
- Добавлена объективная regression-проверка плавности `scripts/analyze-wave-animation.py`: она анализирует cropped video capture и выводит фактический update fps, длину статичных интервалов и долю заметно изменившихся пикселей. Unit-test фиксирует целевые fps-пресеты организма.

## [0.7.5] - 2026-12-21

### Исправлено
- Организм «Моей Волны» больше не выглядит статичным: к перекрёстной смене кадров добавлены заметное дыхание, мягкое смещение слоёв и живой morphing силуэта, поэтому движение видно не только в попиксельной проверке, но и при обычном взгляде на экран.
- В `Баланс` и `Полных` организм остаётся живым даже на стартовом экране и паузе, но переходит в более медленный ambient-режим; во время воспроизведения скорость и амплитуда увеличиваются. `Эконом` и системное Reduce Motion по-прежнему дают полностью статичный кадр, а `Авто` на software rendering не тратит CPU на анимацию.

## [0.7.4] - 2026-12-21

### Изменено
- «Моя Волна» полностью пересобрана визуально и структурно: вместо прежней central cover сцене теперь доминирует крупный органичный генеративный объект в духе официальной Яндекс Музыки, а вся страница стала цельным тёмным immersive canvas независимо от светлой или тёмной темы.
- Организм Волны собран из встроенных оригинальных прозрачных кадров и мягко перетекает между состояниями с ограниченной частотой обновления; в `Эконом`/software rendering он остаётся статичным, в `Баланс` и `Полные` перекрестные кадры создают заметное живое движение без возврата тяжёлых full-screen частиц и aurora-слоёв.
- Настроение теперь меняет не только музыку и заголовок, но и сам организм: энергичная волна остаётся огненной, спокойная становится сине-фиолетовой, счастливая — розово-красной, а электронная — насыщенной неоново-синей.
- Структура экрана пересобрана заново: на широком окне организм и метаданные образуют чистый двухколоночный layout, на узком — центрированную вертикальную сцену, а на низком окне — горизонтальный компактный режим; фоновая частица убрана в пользу едва заметной текстуры и затемняющего scrim.
- Progress-capsule получил более читаемый светлый moving edge с жёлтой обводкой; compact karaoke сохраняет максимум контекста, но уступает место controls на низких окнах.

## [0.7.3] - 2026-12-20

### Изменено
- «Моя Волна» получила более собранную анимационную хореографию: частицы образуют созвездие вокруг центральной сцены вместо равномерного шума, движутся по мягким тангенциальным траекториям и стали заметнее без увеличения количества спрайтов или fps.
- Структура активной Волны уточнена: заголовок теперь отражает выбранное настроение/жанр, появился компактный preview-блок следующего трека с переходом в очередь, а progress-capsule получил яркий moving edge на текущей позиции.
- Визуальное усиление сделано за счёт перераспределения уже существующих частиц и baked/aurora-слоёв: новых постоянных full-scene repaint-слоёв не добавлено, поэтому анимация остаётся лёгкой в Balanced/Auto.

## [0.7.2] - 2026-12-20

### Изменено
- Адаптивная плотность основных экранов: Home, Search, Library, Chart, Stations, Queue и Settings используют более компактные отступы на низких окнах, а заголовки масштабируются вместо обрезания или вытеснения контента.
- Home получил измеряемую responsive-сетку карточек: quick-cards идут в три колонки на широком окне, аккуратно перестраиваются на среднем и становятся полноширинными на узком; карточки «Продолжить прослушивание» больше не упираются в правый край.
- Строки треков и очереди адаптируются к реальной ширине контента: на узких окнах скрываются второстепенные artist/up/down controls, уменьшаются gaps и ширина duration, поэтому название и исполнитель остаются читаемыми.
- Detail-заголовки альбомов, артистов и плейлистов масштабируют обложку и типографику, а action-кнопки переносятся на новую строку; на низком окне вся шапка заметно лучше помещается до первой прокрутки.
- Compact Wave transport дополнительно ограничен шириной центральной колонки, поэтому progress-capsule и controls не выходят за край на 480–600 px.

## [0.7.1] - 2026-12-20

### Исправлено
- На очень низких окнах Волны inline karaoke больше не вытесняет нижние controls: при высоте viewport ниже 590 px текст скрывается из компактной сцены, а обложка/название/перемотка/play/pause остаются видимыми целиком; на обычной высоте karaoke по-прежнему отображается.
- Контекстные меню стали немного шире, поэтому пункт «Копировать название и исполнителя» полностью помещается без обрезания в светлой и тёмной темах.
- Недавние поисковые запросы теперь не только подставляют текст в поле, но и сразу выполняют поиск; запрос читается из актуального input state, а поколение поиска обновляется даже при programmatic fill, чтобы старый debounce/async response не перезаписал результат.

## [0.7.0] - 2026-12-20

### Добавлено
- В настройки интерфейса добавлена настоящая **светлая тема**: фон, карточки, списки, плеер, мини-плеер, контекстные меню, command palette, модальные окна, «Моя Волна», поиск и «Сейчас играет» переключаются целиком, а выбор сохраняется между запусками.
- Светлая тема использует отдельную контрастную палитру текста и при этом сохраняет фирменную ярко-жёлтую заливку основных кнопок, прогресса и ключевых controls; мелкие акцентные подписи автоматически становятся более тёмными, чтобы оставаться читаемыми на белом фоне.

### Исправлено
- Модальные backdrop'ы остаются затемняющими и в светлой теме, hover-состояния списков используют подходящий тёмный акцент, command palette стала непрозрачной, ambient-частицы Волны не превращаются в тёмные точки, текст на ярких feature-cards и карточке «Моя Волна» остаётся белым/контрастным, sidebar активной Волны получает более плотную светлую подложку, а технический бейдж качества в «Сейчас играет» больше не теряется на бледно-жёлтом фоне.

## [0.6.9] - 2026-12-20

### Изменено
- Боковая панель теперь автоматически становится компактным icon rail на окнах уже 900 px: разделы остаются доступны крупными иконками, номера горячих клавиш показываются прямо на них, а освободившееся место отдаётся контенту. Дублирующий account-chip в верхней строке поиска в таком режиме скрывается, потому что аккаунт остаётся внизу панели.
- Нижний плеер получил полноценную адаптивную раскладку: на средних окнах второстепенные действия переезжают в overflow-меню, перемотка становится шире, ±15 секунд уступают место раньше, а на очень узком окне сохраняются основные кнопки, очередь, лайк и доступ к скрытым действиям.
- В overflow-меню плеера теперь есть мышечный доступ к скрытым shuffle/repeat, ±15 секундам, мини-плееру, «Сейчас играет», радио по треку, тексту песни, дизлайку и громкости.
- «Сейчас играет» стало адаптивным: на узком и среднем окне обложка, название, центральные controls и панель текста располагаются вертикально и прокручиваются, а на широком — обложка увеличена и получила собственные prev/play/next. В очень низком окне обложка и типографика дополнительно уменьшаются, поэтому название и controls видны сразу, без обязательной прокрутки.
- Заголовки и подписи групп Rotor-станций переносятся вертикально на узком окне вместо обрезания у правого края.
- Контекстные меню используют более компактные строки в низких окнах и получили внутреннюю прокрутку, поэтому даже длинное overflow-меню не уходит за нижний край.

### Исправлено
- Горячие клавиши разделов больше не перестают работать после ввода в поиске: переходы `Ctrl/Cmd+1…6` возвращают фокус основному окну, а не оставляют его в уже скрытом поле ввода.
- На окне около 900 px «Сейчас играет» больше не превращает название трека в столбец отдельных букв и не даёт панели текста закрыть почти всю сцену.
- На окне 460–600 px нижний плеер больше не обрезает очередь и лайк: левая карточка трека уменьшается до обложки, а ключевые controls остаются видимыми.
- Длинная подсказка `Space` больше не переносится на две строки внутри маленького badge горячих клавиш.

## [0.6.8] - 2026-12-18

### Изменено
- Карточки Rotor-станций стали адаптивными: на узком окне они используют доступную ширину вместо одинокой фиксированной колонки, а на широком — равномерно заполняют сетку. Технические server-side теги вида `edmgenre` больше не показываются пользователю, если у станции нет человеческого описания.
- Вкладки «Моей музыки» на узком окне переносятся в две строки, поэтому «Подкасты», «История» и «Статистика» остаются доступными даже в окне около 800 px.
- Ошибки и уведомления теперь подстраиваются под ширину окна и переносят длинный текст на новую строку, не выезжая за правый край интерфейса. Command palette и окно «Что нового» тоже ограничены доступной шириной, а длинный changelog прокручивается внутри модального окна вместо обрезания под кнопкой.
- В нижнем плеере название трека получило отдельную строку и больше ширины, техническая подпись качества сокращена до коротких бейджей `HQ`/`Lossless`, а на узком окне они скрываются раньше.
- Частые жанровые slug'и Яндекса показываются по-русски (`русский рэп`, `электроника`, `фолк`, `кантри`), а длительность подкастов и аудиокниг длиннее часа форматируется как `2:46:47`, а не `166:47`.

### Исправлено
- Если трек закончился и очередь не перешла дальше, центральная кнопка больше не показывает ложную паузу: отображается Play, а повторное нажатие запускает трек с начала.
- Command palette очищает старый запрос при открытии, понимает английские имена команд (`lyrics`, `wave` и другие), показывает понятное состояние «Команда не найдена» и возвращает фокус основному окну после Enter/клика/Escape — горячие клавиши разделов не перестают работать. `Ctrl+Q` из поиска тоже возвращает фокус основному окну, поэтому следующие `Ctrl+1…6` сразу переключают разделы.
- Обложки треков теперь используют обложку первого альбома как fallback, если у самого трека API не вернул `coverUri`/`ogImage`.
- Удалённые или недоступные треки в плейлистах больше не выглядят обычными строками с ложными `0:00`: они приглушены, показывают `недоступен` и `—`, а при клике дают понятное уведомление вместо бесполезной попытки воспроизведения.
- Правый клик по центральной сцене Волны — обложке, названию и progress-capsule — открывает контекстное меню текущего трека, а не только по маленькому точному участку обложки.
- Пустой ответ lyrics API больше не приводит к совершенно пустой странице текста: показывается явное состояние «Текст не найден или ещё не запрошен».
- Ошибки аудиопотока CPAL/ALSA больше не пишутся десятками строк в stderr. Пользователь получает одно человеческое предупреждение, неисправный sink аккуратно освобождается, а клиент не тратит сеть и CPU на ложное «сетевое» переподключение.

## [0.6.7] - 2026-12-17

### Изменено
- Страница GitHub Release теперь заполняется соответствующим русским разделом `CHANGELOG.md` вместо одной технической compare-ссылки.

### Исправлено
- Контекстное меню у нижних строк коллекции и очереди теперь полностью поднимается над нижним плеером: расчёт учитывает реальную высоту строк, поэтому «Открыть в браузере» и нижние действия не обрезаются и не сливаются с плеером даже в маленьком окне.
- Правый клик по треку больше не проходит сквозь модальные окна onboarding/«Что нового»/command palette и не открывает скрытое контекстное меню под ними.
- HTML-сущности из описаний Яндекс API (`&#8212;`, `&amp;` и похожие) больше не показываются сырым текстом в карточках плейлистов и персональных подборок.
- Подпись ленивой загрузки в «Моей коллекции» стала человеческой: вместо технического «список виртуализирован» теперь прямо сказано, что остальные треки подгружаются при прокрутке.
- Ошибка недоступного аудио-устройства больше не показывает сырой технический текст CPAL/ALSA; интерфейс предлагает выбрать другое устройство в настройках звука.
- В компактном нижнем плеере длинный технический бейдж качества (`hq · aac-mp4 · 256 kbps`) больше не вытесняет название трека: качество показывается только в широком layout, где для него реально есть место.
- Строки треков теперь занимают всю ширину списка: правый клик и hover работают не только по обложке/названию, но и по пустой части строки, как в нативных музыкальных приложениях.

## [0.6.6] - 2026-12-17

### Изменено
- Интерфейс переведён на встроенный **Inter 4.1** с полной поддержкой кириллицы: Linux больше не зависит от широкого DejaVu Sans, а Windows/macOS не подставляют разные системные шрифты. Файлы шрифта урезаны до нужных алфавитов и символов, лицензия SIL OFL включена во все установочные артефакты.
- Мини-караоке в «Моей Волне» стало типографически чище: в низком окне остаётся одна крупная активная строка без стены мелких предыдущих и следующих строк и без визуально шумной мини-полосы прогресса; полный контекст по-прежнему открывается на странице текста.
- Полоса прогресса Волны теперь показывает сыгранную часть тёплым жёлтым фирменным заполнением поверх отдельной полосы буферизации, поэтому позицию видно даже когда поток уже полностью загружен в память.
- Обложка активной Волны увеличена в обычном и компактном расположении, а для очень низких окон добавлен отдельный бережный размерный режим.
- Нижний плеер раньше переходит в компактный режим на средней ширине окна: второстепенные кнопки скрываются до того, как начинают съедать перемотку, а метки времени стали крупнее и контрастнее.
- Пустая очередь теперь является настоящим центрированным поясняющим блоком вместо одинокой строки вверху страницы; техническая подсказка про множественный выбор и перетаскивание показывается только тогда, когда в очереди есть треки.
- Ярлыки горячих клавиш на элементах стали чуть крупнее и читабельнее, второстепенный текст получил более светлый оттенок, а встроенный список изменений — более комфортный размер, межстрочный интервал и настоящие маркированные строки вместо markdown-дефисов.
- Список аудиоустройств в настройках очищен от бесполезного синтетического ALSA null sink `Discard all samples`, дублирующих имён PulseAudio и технических `Rate Converter`/channel-mix plugin wrappers, которые визуально неотличимы друг от друга; реальные звуковые серверы и аппаратные устройства остаются доступными, а PulseAudio/JACK показываются короткими понятными именами.
- Длинные составные строки исполнителей в строках треков теперь жёстко ограничены доступной шириной и обрезаются многоточием до колонки альбома вместо визуального налезания на соседние колонки.
- Кнопки экспорта и импорта метаданных в плейлистах переведены на естественный русский: «Экспорт метаданных» и «Импортировать метаданные».

### Производительность
- Поток плеера больше не отправляет одинаковые события позиции в паузе или пустом состоянии 8 раз в секунду: активная позиция округляется до 100 мс, фоновый поток реже просыпается без работы, а команды Play/Pause/Seek по-прежнему обрабатываются без добавленной задержки.
- Главный цикл интерфейса стал адаптивным: активное воспроизведение, загрузка аудио, поиск и отладочная панель сохраняют опрос каждые 250 мс, а спокойное состояние — каждые 600 мс.
- Изменение громкости больше не переписывает JSON-файл настроек почти на каждый пиксель перетаскивания: звук применяется мгновенно, а на диск настройка сохраняется один раз при отпускании ползунка.
- Найденные локальные обложки запоминаются по URL, поэтому повторная отрисовка не выполняет до четырёх файловых проверок на каждую карточку; устаревшие записи безопасно инвалидируются после очистки кеша.
- Release-сборка переведена на thin LTO; встроенные шрифты урезаны, чтобы типографика не раздувала дистрибутив без необходимости.

## [0.6.5] - 2026-12-17

### Изменено
- **«Моя Волна» полностью пересобрана визуально**: вместо перегруженной композиции с гигантским именем артиста и отдельной technical-панелью теперь центральная сцена в духе оригинальной Яндекс Музыки — большой заголовок «Моя Волна», чистая обложка с аккуратной time-pill, широкая цельная progress-capsule с названием трека, компактные круглые like/dislike и минималистичные playback-controls.
- Управление очередью, обновлением Волны и focus mode вынесено в маленькие floating-кнопки у края сцены, поэтому под плеером больше нет лишней строки текстовых кнопок и служебного шума.
- Mood rail стал легче: карточки настроений выглядят как плавающие сценарии с крупными цветными образами, без тяжёлых рамок, маленьких технических подписей и жёсткого списка upcoming-треков; сама очередь по-прежнему доступна отдельной кнопкой.
- Фон Волны стал темнее и ближе к оригиналу: жёлтое свечение собрано в центре, magenta/purple уходит к краям, monochrome обложки больше не превращают сцену в грязно-коричневый фильтр. Живые aurora-слои расширены и приглушены, поэтому движение выглядит как переливающееся облако, а не отдельные цветные шарики.
- Karaoke-блок в Волне стал компактнее и не конкурирует с плеером за внимание.
- Начальный экран Волны теперь тоже использует большой заголовок «Моя Волна» и более чистую центральную композицию.

### Исправлено
- Progress-capsule в новой Волне реально перематывает трек и по одиночному клику, и drag-жестом; во время перетаскивания положение обновляется плавно, без старого активного выделения стандартного slider.
- Системные toast’ы фокус-режима и закрепления плейлиста переведены полностью на русский.

## [0.6.4] - 2026-12-17

### Добавлено
- В разделе «Подкасты» появились фильтры полки и рекомендаций: **«Все»**, **«Подкасты»** и **«Аудиокниги»**. Заголовок weekly-блока меняется вместе с фильтром, а пустой тип честно сообщает, что в избранном пока ничего нет.

### Изменено
- Нижний плеер стал заметно аккуратнее на узком окне: второстепенные shuffle/repeat, mini-player/now-playing, ±15 секунд и текстовые timestamps уступают место основным prev/play/next, очереди, лайку и широкой перемотке; длинные пустые подписи больше не налезают на controls.
- Hero-карточки книг/подкастов становятся компактнее на узких окнах, формы создания/импорта плейлистов переносятся на новую строку, а длинные заголовки альбомов, артистов, книг и плейлистов аккуратно занимают до двух строк вместо жёсткого обрезания.
- Карточки станций допускают двухстрочные названия, технические подписи `mood/activity seeds` заменены русскими человеческими описаниями, а fallback-подписи больше не показывают сырые kind-коды.
- В настройках выбор аудиоустройства компактнее переносится по строкам, cache/debug/issue-подписи переведены на русский, а шпаргалка горячих клавиш исправлена: есть `Ctrl/Cmd+6`, точные `Cmd`-сочетания macOS и честные ±15 секунд.
- Контекстное меню стало непрозрачным и получило более заметную рамку, поэтому строки больше не смешиваются с обложками и иконками под ним.

### Исправлено
- В пустой «Моей Волне» больше не висит одинокий заголовок «Дальше в Волне», если очереди ещё нет.
- Пустой play-button теперь не только приглушён визуально, но и действительно отключён до появления текущего трека.
- В локальной статистике неполная минута прослушивания показывается как `<1 мин` вместо обманчивых `0 мин` при ненулевом bar.
- Ошибки HTTP 429/concurrency-limit переведены в понятное сообщение о временном ограничении запросов Яндекса вместо сырого технического текста.
- Контекстное меню теперь закрывается при переходе в другой основной раздел по горячим клавишам или навигации и не остаётся поверх настроек/коллекции.
- Кнопка перемешивания на странице артиста переведена на русский в русском интерфейсе.
- Обложки похожих треков на экране «Сейчас играет» prefetch'атся вместе со списком и больше не остаются серыми placeholder'ами после загрузки metadata; сам блок похожих треков поднят выше длинного текста песни, левая сцена больше не уезжает вниз из-за длинной правой панели, текст скроллится внутри неё, а кнопка выхода честно называется «Закрыть».

## [0.6.3] - 2026-12-17

### Добавлено
- Настройки интерфейса в духе лучших desktop-клиентов, но в визуальном языке Яндекс Музыки: компактная панель, компактный список треков, отключение подсказок клавиш и выключение waveform-полосы в нижнем плеере. Все переключатели сохраняются локально и применяются мгновенно.
- Настройка автоматической проверки обновлений: пользователь может отключить фоновый update-check, а ручная проверка остаётся доступной отдельной кнопкой.
- Контекстное меню трека получило действие **«Копировать название и исполнителя»** — быстрый способ поделиться текстом без открытия браузера.
- Раздел «Подкасты» переработан по референсу официальной «Книги и подкасты»: сверху три цветные hero-карточки «Продолжить», «Моя полка» и «Новое для вас», ниже отдельная полка любимых книг/подкастов и рекомендации «Подкасты недели».
- В настройках появились «Хранение и приватность»: виден размер visual cache, можно открыть каталог, очистить обложки/фоновые текстуры или локальную историю/статистику/поиски. Токен, настройки, закладки и прогресс глав при этом не удаляются.

### Изменено
- Mood rows в «Моей Волне» стали маленькими градиентными artwork-tile вместо простых цветных точек; панель настроения больше не выглядит сплошной тёмной полосой поверх живого фона.
- «Альбомы» в коллекции теперь показывают музыкальные альбомы/синглы без смешивания с книгами и подкастами; последние живут в своей полке.
- Обложки полки и рекомендаций подкастов лениво prefetch'атся при открытии вкладки, а после ручной очистки visual cache клиент сразу повторно ставит в очередь текущую обложку и видимую коллекцию.
- На узком окне компактный список «Дальше в Волне» показывает только два ближайших трека, чтобы не спорить с центральной сценой.
- «Новое у любимых артистов» и карточки «Продолжить прослушивание» теперь явно prefetch'ат свои обложки, а не ждут случайного cache hit из других разделов.
- Подкасты недели больше не дублируют шоу, которые уже видны на верхней полке «Моя полка».
- Release pipeline получил main-scoped warmup для обоих macOS target cache: теги больше не должны начинать universal-сборку с холодного 20–30-минутного rebuild зависимостей.

## [0.6.2] - 2026-12-17

### Добавлено
- Контекстное меню трека расширено ежедневными queue-actions: **«Играть следующим»** и **«Добавить в конец очереди»**. Для варианта «следующим» сразу перезапускается bounded prefetch, чтобы переход не ждал сеть в конце текущего трека.
- В меню трека добавлен переход **«Открыть исполнителя»** по первому artist id из metadata трека.
- Раздел «Станции» получил прямую горячую клавишу `Ctrl/Cmd+6`.

### Изменено
- Шпаргалка быстрых клавиш больше не является центральным всплывающим окном. При удержании `Cmd` на macOS или `Ctrl` на Linux/Windows маленькие key-badges появляются прямо на элементах интерфейса: номера разделов в sidebar и suffix-клавиши на кнопках плеера. На macOS `Cmd` показывает только навигационные подсказки, а `Ctrl` — playback-подсказки, поэтому интерфейс не обещает несуществующие сочетания.
- Пустой нижний плеер теперь явно показывает состояние «Ничего не играет» с подсказкой выбрать трек/станцию/Волну, а центральные playback-controls визуально приглушены и отключены до появления текущего трека.
- README и supplementary English docs синхронизированы с фактическими shortcuts и правым кликом; screenshot gallery дополнена живыми capture shortcut-badges и контекстного меню.

### Исправлено
- Клик по «Понятно» во встроенном changelog/onboarding и по строкам контекстного меню больше не проваливается в карточку, трек или плейлист под overlay: оба слоя явно поглощают click propagation, а закрытие всё равно остаётся с короткой mouse-click grace-задержкой.
- Встроенный changelog больше не показывает пользователю сырые markdown-символы `**` и backticks внутри коротких release notes.

## [0.6.1] - 2026-12-17

### Добавлено
- Контекстное меню правой кнопкой мыши для треков, карточек альбомов/артистов и плейлистов: запуск, лайк, открытие альбома/исполнителя/плейлиста, закрепление плейлиста, копирование share-ссылки и открытие в браузере. Меню доступно для строк «Дальше в Волне», текущего трека в нижнем плеере и центральной обложки/названия в Волне.
- Нижний блок аккаунта в sidebar стал интерактивным: клик открывает compact account menu с настройками аккаунта, диагностикой, браузерным профилем и выходом.

### Изменено
- Фон «Моей Волны» снова живой: три заранее растрированных aurora-облака медленно двигаются, меняют масштаб/прозрачность и создают перелив поверх baked scene. Это compositing маленьких sprites, а не перерисовка полноэкранного SVG: на GPU в `Авто` используется сбалансированная живая сцена, на Linux software rendering `Авто` остаётся экономным статичным режимом.
- Mood rail и «Дальше в Волне» переработаны в более лёгкие компактные glass-rows; ширина rail теперь плавно зависит от размера контента, а на узком окне вместо неё используются compact chips без резкого разъезда центральной сцены.
- Заголовки Волны стали заметно компактнее, пустое состояние вместо гигантского `MY VIBE` предлагает «Выбери настроение», а karaoke/обложка лучше масштабируются на средних разрешениях.
- Progress-пилюля Волны перерисована как тонкая линия buffer/progress с маленькой жёлтой точкой: перемотка больше не выглядит как большой активный серый/жёлтый блок после клика.

### Производительность
- В Linux software rendering контрольный сценарий `Авто` остаётся статичным и держится около прежних `26%` одного ядра / `357 МиБ` RSS во время progressive playback.
- Принудительный `Баланс` с живой сценой в той же software VM занимает около `209%` одного ядра / `362 МиБ` RSS; это верхняя pessimistic-оценка llvmpipe. На macOS слои двигаются GPU-compositing'ом с cadence cap `4 fps` в `Баланс` и `8 fps` в `Полные`, поэтому не должны повторять старую continuous full-window SVG-нагрузку.
- Release cache больше не инвалидируется только из-за изменения `version` в `Cargo.toml`/`Cargo.lock`: fingerprint зависимостей всё равно проверяет Cargo, поэтому следующие macOS release builds должны переиспользовать уже собранные зависимости вместо полного 20–30-минутного rebuild.

## [0.6.0] - 2026-12-17

### Добавлено
- API-backed раздел **«Станции»**: `/rotor/stations/list` собирает реальные станции Яндекса по настроению, жанру и активности, а карточка сразу запускает соответствующую волну без локального выдумывания рекомендаций.
- Главная получила несколько персональных discovery-блоков: карусель «Продолжить прослушивание» (до трёх незавершённых элементов), «Давно не слушали», «Новое у любимых артистов» через `direct-albums` и кнопку **Discovery mix**, которая строит очередь только из серверного `similar-tracks` API.
- Волна получила чистый **Focus mode**: sidebar, нижний плеер, compact mood/upcoming rows и лишние панели скрываются, остаются сцена, обложка, karaoke и основные controls. Повторная кнопка возвращает обычный layout.
- Karaoke стало крупнее и теперь приближённо подсвечивает отдельные слова внутри активной строки; тайминги Яндекса по-прежнему строковые, поэтому слово оценивается пропорционально прогрессу строки, а не претендует на точный server-side word timing.
- В нижнем плеере отображаются реальные `quality · codec · bitrate` из `downloadInfo` (например `hq · aac-mp4 · 256 kbps`), а на широком окне под исполнителем показывается текущая мини-строка синхронного текста.
- Настройки воспроизведения расширены: длительность crossfade `0.7/1.5/3/6с`, режимы prefetch `Выкл/Баланс/Быстрый`, интенсивность фона Волны `60/100/130%` и горячие клавиши скорости/закладок `Ctrl+[`、`Ctrl+]`、`Ctrl+B`.
- Плейлисты в sidebar больше не ограничены пятью элементами: список прокручивается, поддерживает все плейлисты аккаунта и закрепление важных плейлистов вверху.
- Альбомы/книги/подкасты с `rememberPosition` получили агрегированный прогресс коллекции (`прогресс: X из Y · Z%`) и кнопку «Продолжить с N».
- Локальная статистика расширена daily chart за 14 дней, сравнением последних и предыдущих 7 дней, топом артистов и топом треков.
- Встроенный changelog «Что нового» показывается после обновления и доступен вручную из настроек; диагностический отчёт копируется без токена и персональных данных.
- Автоматическая очистка cache удерживает covers/wave в разумных пределах; аудио по-прежнему не пишется в `~/.cache/yandexfast/audio`.
- Очередь поддерживает drag-and-drop за handle `⋮⋮`, Ctrl/Cmd-click выбор нескольких треков, Shift-click диапазон и безопасное массовое удаление без удаления текущего играющего трека.
- Собственные плейлисты получили multi-select с копированием выбранного и массовым удалением, а также metadata export/import JSON в `config/exports`: переносится список треков, но не аудиофайлы.
- Sidebar можно переставлять из настроек стрелками вверх/вниз; порядок разделов сохраняется локально.
- Навигация стала browser-like: кнопки назад/вперёд в topbar, клавиши/мышь Navigate Back/Forward и история detail-страниц.
- В настройках есть opt-in debug overlay с FPS/CPU/RSS/cache и размерами окна; копируемый diagnostics report дополнен этими показателями.
- Окно запоминает размер, а mini-player — своё включённое состояние между запусками; tray menu показывает исполнителя, название и процент прогресса там, где tray доступен.
- Поддержаны ссылки `yandexfast://track/<id>`, `album`, `artist`, `playlist/<uid>/<kind>` и `open?url=<music.yandex...>`; macOS bundle регистрирует scheme через `Info.plist`, Linux — через пользовательский desktop entry.
- Сцена Волны получает deterministic hue конкретной mood/genre/activity-станции, если у трека нет палитры обложки, и плавный bitmap-crossfade между старой и новой сценой за 600 мс.

### Изменено
- Обычный экран «Сейчас играет» стал ambient: за содержимым используется та же запечённая недорогая сцена из палитры обложки, без возврата тяжёлых continuous SVG.
- Выбор аудиоустройства применяется сразу: текущий трек перезапускается с той же позиции вместо ожидания следующего трека.
- Crossfade теперь реально начинает overlap за выбранное число секунд до конца трека, а не всегда за фиксированные `0.72с`.
- Кнопка очереди в нижнем плеере, `Ctrl+Q` и команда palette открывают Queue и фокусируют текущий трек.
- Импорт metadata плейлиста точечно догружает полную metadata для старых элементов без `albumId`, чтобы не терять совместимые треки при server-side playlist mutation.

### Исправлено
- Важный regression seek/resume: если трек запускался с сохранённой позиции, приложение использует memory-only буфер вместо прыжка внутрь ещё недогруженного progressive AAC/MP4 stream. Это устраняет ложный ранний EOF и восстанавливает продолжение именно с нужной секунды; на диск аудио по-прежнему не записывается.
- При обрыве progressive stream до конца трека клиент до двух раз переподключается с последней позиции вместо молчаливого перехода к следующему треку.
- Focus mode больше не оставляет compact upcoming row поверх «чистой» сцены.
- Загрузка «Нового у любимых артистов» дополнительно запускается лениво при входе на Главную, чтобы раздел не зависел от одного раннего library callback.

## [0.5.0] - 2026-12-17

### Добавлено
- Command palette по `Ctrl/Cmd+K` с быстрыми переходами и playback-командами, keyboard navigation по трекам через `↑/↓` + `Enter`, горизонтальные trackpad gestures для prev/next/back, first-run onboarding и переключение основного интерфейса между русским и английским.
- Локальные история прослушивания и статистика (`history.json`/`stats.json`), карточка «Продолжить» на главной, недавние поиски и фильтры результатов по типам контента.
- Открытие ссылок `music.yandex.*` на треки, альбомы, артистов и плейлисты прямо из поиска.
- Аудио pro-controls: скорость `0.75×–2×`, таймер сна, ±15 секунд для книг/подкастов, локальные закладки позиции, трёхполосный DSP EQ и выбор аудиоустройства со следующего трека.
- Системные интеграции: macOS Now Playing/media keys, Linux MPRIS там, где доступен session bus, и Windows SMTC через native HWND; tray/menubar controls на поддерживаемых desktop shells; глобальные hotkeys `Ctrl/Cmd+Alt+Space/←/→`.
- «Подкасты недели» в библиотеке, похожие артисты и похожие треки, shuffle по артисту.
- Управление плейлистами расширено переименованием и reorder треков; порядок текущей очереди тоже можно менять стрелками.
- Wave/karaoke: 5 строк контекста, line progress, концертный полноэкранный блок, цвет фона от обложки, low/mid/high реактивность и три варианта анимации `Nebula`/`Aurora`/`Comet`; сам фон теперь запекается в одну лёгкую текстуру вместо шести тяжёлых full-screen SVG-слоёв.
- Лаконичная waveform-полоса над прогрессом, мини-плеер `Ctrl+Shift+M` с восстановлением прежнего размера окна, короткий crossfade-overlap при смене треков, мягкие fade-переходы страниц и release notes в статусе автообновления.

### Изменено
- Karaoke-блок Волны теперь кликабелен и открывает полный текст без повторной загрузки, если synced lyrics уже получены.
- `Ctrl+K` доступен не только на macOS, но и на Linux/Windows; шпаргалка по-прежнему показывает `Cmd` или `Ctrl` в зависимости от платформы.

### Исправлено
- Критичная производительность «Моей Волны»: убрана постоянная пересборка/перерисовка шести гигантских nebula SVG, `Auto` на GPU теперь использует сбалансированный профиль вместо continuous Full, playback updates в `Баланс` снижены до 1 Гц, а выбор аудиоустройств больше не перечисляет cpal devices на каждый render настроек.
- Linux headless-сессии без D-Bus больше не пытаются запустить MPRIS и не паникуют в фоне; обычный плеер продолжает работать без системной интеграции.
- Windows SMTC теперь получает native HWND из `raw-window-handle`; если handle недоступен, интеграция корректно отключается без panic при запуске.
- DSP EQ больше не ломает seek: фильтр корректно пробрасывает `try_seek` в decoder и сбрасывает внутреннее состояние фильтров после перемотки.
- Playlist controls переносятся на вторую строку на ограниченной ширине вместо визуального обрезания кнопки «Добавить играющий».
- Минимальный размер окна снижен до реального mini-player layout `460×180`; иначе оконный менеджер принудительно растягивал мини-плеер до `980×640` с лишней пустой областью.

## [0.4.5] - 2026-12-16

### Добавлено
- Удержание `Cmd` на macOS или `Ctrl` на Linux/Windows показывает центральную шпаргалку быстрых клавиш; на macOS навигация, поиск, лайк и радио дополнительно доступны через привычные `Cmd+1…5`, `Cmd+F`, `Cmd+L` и `Cmd+T`.
- Skeleton screens для Home, Search, Library и detail-страниц: во время сетевого отклика видны shimmering layout placeholders вместо ощущения зависшего пустого экрана.
- «Моя Волна» автоматически подгружает synced lyrics для треков с текстом (включая случаи, когда доступность указана только в `lyricsInfo`) и показывает karaoke-блок над исполнителем: предыдущая и следующая строки приглушены, а текущая крупно подсвечена жёлтым.
- В плеере появилась тонкая серая полоса progressive buffer поверх/перед жёлтой позицией воспроизведения; она показывает, какая доля байт текущего потока уже реально пришла в память.

### Изменено
- Нижние эквалайзерные бары убраны из «Моей Волны»; вместо них атмосферная nebula теперь охватывает весь immersive-экран, включая mood/queue rail, и использует более крупные переливающиеся слои.
- Пульс неба привязан к low/mid/high envelope текущего трека и удвоенному beat period, чтобы сильный heartbeat не выглядел как хаотичное мерцание; в Eco качество остаётся статичным.
- Карточки настроения Волны стали полноразмерными glass-панелями с градиентной сферой, коротким описанием и явным selected state; очередь «Дальше в Волне» получила компактные обложки, номера и hover-состояния.
- Responsive layout Волны пересчитан от реальной ширины контента без sidebar: заголовок, обложка и rail не обрезаются на средних и узких окнах, а compact-режим показывает уменьшенные карточки очереди.

## [0.4.4] - 2026-12-16

### Добавлено
- Настоящая виртуализация большой ленты «Мне нравится» через `uniform_list`: видимые строки рендерятся лениво, а коллекция автоматически догружается у нижнего края порциями по 120 треков с защитой от бесконечного retry после ошибки сети.
- Progressive streaming получил seek по HTTP Range: длинные главы аудиокниг и выпуски подкастов можно перематывать в середину без скачивания всего предыдущего часа аудио; поток по-прежнему живёт только в памяти процесса.
- Дизлайк текущего трека стал обратимым: приложение загружает список dislikes, подсвечивает состояние и умеет снимать дизлайк подтверждённым API `dislikes/tracks/remove`.
- В README, SECURITY, настройки, экран входа и модульные комментарии добавлены явные open-source/non-affiliation дисклеймеры: проект не является продуктом Яндекса, не аффилирован с ним и поддерживается владельцем репозитория через GitHub Issues.

### Изменено
- Медиатека хранится за `Arc`, поэтому обычный render больше не копирует тысячи `Track` и связанные строки на каждый frame; виртуальные строки читают только видимый диапазон, а полная очередь материализуется только при реальном запуске воспроизведения.
- Prefetch следующего трека стартует с небольшой задержкой и отменяется при быстром переключении, чтобы не качать уже ненужную очередь.
- При смене Range-позиции progressive-буфер освобождает старый префикс вместо удержания всего ранее скачанного аудио.

### Исправлено
- Пустые состояния поиска и detail-фильтра больше не показывают безжизненную пустую панель: пользователь видит объяснение и следующее действие.
- Фильтр detail-страницы проверен на переносе между коллекциями, а большие списки — на широком и узком окне.
- Progressive reader получил regression-тесты на чтение префикса, seek назад до конца загрузки и дальний Range seek.
- Автодогрузка использует metadata cursor вместо количества успешно разобранных треков, поэтому недоступные элементы не оставляют бесконечный footer; локальный лайк/анлайк корректно сдвигает эту границу без пропуска следующей страницы.

## [0.4.3] - 2026-12-16

### Добавлено
- Большая коллекция «Мне нравится» стала постраничной: сначала загружаются первые 120 треков, внизу видны счётчик `показано X из Y` и кнопка подгрузки следующей страницы, а полный список id сразу используется для корректных сердечек даже у ещё незагруженных треков.
- Основные кнопки плеера получили accessibility labels для shuffle, previous/play/next, repeat, очереди, текста и лайка.

### Изменено
- Стартовая загрузка ускорена: независимые секции библиотеки и блоки Home/Chart запрашиваются параллельно, а metadata тысяч лайкнутых треков больше не скачивается до первого открытия коллекции.
- Строки списков теперь разделяют один snapshot очереди через `Arc` вместо клонирования всего `Vec<Track>` для каждой строки; это убирает квадратичное копирование на больших списках.
- Скачанные аудиобайты разделяются плеером и анализатором спектра через `Arc<[u8]>` без второго большого буфера; в `Эконом` анализ спектра не запускается, а длинные главы книг не prefetch-ятся заранее.
- Prefetch обложек для списков загружает только реально используемый размер `100x100`; большой `400x400` по-прежнему подхватывается точечно текущим треком и detail-hero.
- Полноэкранная Волна теперь скрывает нижний плеер только когда реально играет её очередь: до запуска и после переключения на обычный трек элементы управления не теряются.
- Крупный заголовок артистов в Волне ограничен реальной шириной центральной сцены и корректно переносится вместо ухода за край окна.

### Исправлено
- Фильтр detail-страницы очищается при открытии нового альбома/артиста/плейлиста, поэтому старый запрос больше не скрывает треки следующей коллекции.
- Переходы в основные разделы единообразно отменяют устаревшие detail-запросы через `open_main_page`.
- При пустом плеере центральная кнопка показывает Play, а не Pause.

## [0.4.2] - 2026-12-16

### Добавлено
- У глав аудиокниг и выпусков подкастов в списках появился компактный индикатор прогресса: жёлтая полоса использует серверную `streamProgress` или локальную позицию, а завершённые элементы получают отметку выполнения.
- Счётчики внутри коллекций учитывают тип контента: для книг показываются `главы`, для подкастов — `выпуски`, для музыки — по-прежнему `треки`.

### Изменено
- Detail-страницы альбомов, книг и подкастов больше не повторяют название своего же альбома в каждой строке, поэтому длинным названиям глав остаётся больше места.
- На узких окнах колонка альбома в обычных списках скрывается адаптивно, сохраняя доступными лайк, переход к артисту и длительность.
- Отложенные retry обложек теперь дополнительно инициируют перерисовку: восстановленные изображения появляются без случайного клика или смены трека.

### Исправлено
- Медленный ответ страницы альбома/артиста/плейлиста больше не может перезаписать более новую detail-страницу, если пользователь быстро перешёл дальше или вернулся назад.
- После отмены устаревшего detail-запроса skeleton-загрузка не остаётся включённой на восстановленной странице.
- Внутренний string fallback в API-парсере переименован из `or_else` в `or_if_empty`, чтобы его нельзя было перепутать с `Option::or_else`.

## [0.4.1] - 2026-12-16

### Добавлено
- В поиске появились аудиокниги и подкасты: отдельные карточки коллекций в «Книги и подкасты», главы/выпуски в «Главы и выпуски» и понятные метки `Книга` / `Подкаст` в списках и нижнем плеере.
- Страницы коллекций подкастов и аудиокниг открываются через тот же album-detail pipeline; их главы можно ставить в очередь и слушать стримингом без сохранения файлов.
- Для глав и выпусков, которые Яндекс помечает `rememberPosition`, приложение продолжает воспроизведение с серверной `streamProgress` позиции, периодически синхронизирует прогресс через `streams/progress/sync` и держит локальный offline-fallback в `positions.json`; пауза является точкой синхронизации; при прямом запуске главы из поиска недостающий `streamProgress` догружается через `/tracks/{id}`.
- README получил быстрый старт, таблицу поддерживаемых типов контента и раздел про локальные данные/кэш/приватность.

### Изменено
- Контентная область на очень широких окнах использует больше доступного пространства вместо узкой колонки с большим пустым полем справа.
- Русские счётчики треков используют правильные формы: `1 трек`, `2–4 трека`, `5+ треков`.
- Ошибки GitHub rate limit/network в настройках обновлений показываются понятным русским текстом вместо сырого debug/output самой библиотеки.
- В неочевидные места кода добавлены короткие комментарии: почему аудио не пишется на диск, зачем ограничены пакеты обложек, как Яндекс кодирует книги/подкасты, как работает локальное сохранение позиции и почему updater выбирает ZIP/TAR вместо DMG.

### Исправлено
- Обложки новых podcast/audiobook-секций поиска теперь реально входят в prefetch вместо серых placeholder-карточек.
- Длительности длинных глав больше не обрезаются в узкой колонке времени.
- Позиция прокрутки одного раздела больше не переносится на другой: Home, Settings, поиск и detail-страницы открываются с верхней части своего контента.
- Предзагрузка следующего трека теперь реально переиспользует уже полученные байты из памяти вместо повторного скачивания потока при переходе; на диск аудио по-прежнему не пишется.

## [0.4.0] - 2026-12-16

### Добавлено
- «Моя Волна» получила nebula-фон из четырёх ordered Gaussian-слоёв: жёлто-оранжевое ядро, magenta/purple внешние области, медленное 25–34-секундное дрейфование цветовых областей и мягкая пульсация в ритме трека.
- Фоновый анализ уже загруженного аудиобуфера строит low/mid/high envelopes и приблизительный beat period; спектр Волны реагирует на текущую позицию трека, при этом аудио по-прежнему не сохраняется в файлы.
- Добавлены станции Волны по настроению и жанру (`Энергия`, `Спокойствие`, `Счастье`, `Электроника`) с боковой mood lane на широком окне и компактными chips на узком.
- В компактной Волне добавлен нижний аудио-спектр, поэтому визуальная обратная связь не исчезает вместе с боковой панелью.
- Центральная pill-полоса трека в Волне теперь поддерживает click/drag перемотку без возврата нижнего плеера.

### Изменено
- Общая visual system приближена к гайдлайнам оригинала: чёрная сцена, округлые контентные панели, floating player, нейтральные активные табы и жёлтый цвет только для ключевых музыкальных действий.
- Обложки загружаются устойчивее: priority порядок для видимых sidebar-плейлистов, дуальные размеры `100x100`/`400x400`, fallback на другой cached size, проверка image magic bytes, atomic write, dedupe, failure cooldown и отложенные retry через 18/60 секунд без задержки остальных изображений.
- Компактный нижний плеер стал плотнее и не перекрывает controls в узком окне; длинные имена артистов в Волне ограничены двумя строками.
- Настроение Волны доступно и до первого запуска радио на широком окне; длинные имена артистов переносятся на две строки вместо обрезания за край сцены.
- Скриншоты README обновлены до актуального интерфейса и очищены от имени тестового аккаунта.

### Исправлено
- Убрана жёсткая вертикальная граница nebula-градиента у краёв окна за счёт безопасных margins внутри blob sprites.
- Картинки, которые раньше оставались серыми из-за отсутствия точного размера в кэше или неприоритетной позиции в очереди prefetch, теперь появляются после первой пакетной загрузки без ожидания delayed retry.
- В `Авто` на software rendering полноэкранная Волна остаётся экономной; `Полные` до 60 FPS предназначены для GPU-систем.

## [0.3.0] - 2026-12-15

### Добавлено
- Автоматическое обновление из GitHub Releases: при запуске приложение проверяет новую версию, скачивает сборку для текущей платформы, проверяет архив по `SHA256SUMS.txt` и устанавливает обновление в фоне.
- Раздел «Обновления» в настройках со статусом проверки/установки, ручной повторной проверкой и кнопкой перезапуска после установки.
- На macOS обновляется целый `YandexFast.app`-бандл, а не только исполняемый файл, чтобы ресурсы и ad-hoc подпись оставались согласованными.
- При входе через `ya.ru/device` код теперь показывает срок действия, а после истечения или ошибки интерфейс явно просит запросить новый код вместо молчащего бесконечного ожидания.
- Сердечки в списках треков теперь являются кнопками лайка/анлайка, а состав «Мне нравится» обновляется сразу без перезапуска; при ошибке API оптимистичное состояние откатывается.
- На страницах альбомов, артистов и плейлистов добавлен локальный поиск по видимому списку треков.
- В фоне «Моей Волны» добавлены цветное атмосферное свечение, лёгкие анимированные particles во время воспроизведения и строка текущего синхронизированного текста песни.
- В настройках появился режим анимаций `Авто/Полные/Баланс/Эконом`; `Авто` снижает нагрузку на Linux без GPU.
- Добавлены горячие клавиши mute, shuffle/repeat, быстрой навигации по разделам `Ctrl+1…5`, лайка `Ctrl+L`, радио по текущему треку `Ctrl+T`, поиска и очереди.
- Release для macOS теперь включает установочный `yandexfast-macos-universal.dmg` вместе с ZIP-архивом; автообновление продолжает использовать ZIP-пакет с `YandexFast.app`.
- README и документация расширены актуальными скриншотами, методикой бенчмарков и статическим сравнением стека с официальным клиентом.

### Изменено
- Версия в `Info.plist` macOS теперь берётся из `Cargo.toml`, а не дублируется вручную в скрипте упаковки.
- Музыкальный интерфейс приближен к оригинальной Яндекс Музыке: чёрный сайдбар с плейлистами и аккаунтом, крупные рекомендации, иммерсивная красно-розовая «Моя Волна», увеличенные обложки/заголовки и полноширинный нижний плеер вне Волны.
- Потоковое аудио больше не сохраняется в файловый кэш: воспроизведение использует только память, локальные файлы треков не создаются.
- Загрузка большой библиотеки ускорена параллельным получением метаданных треков, а предзагрузка обложек ограничена маленькими пакетами без тысяч одновременных потоков.
- Нижний плеер и «Моя Волна» адаптируются к узким и низким окнам: secondary controls скрываются, а боковой список следующих треков убирается при нехватке ширины.
- Обновление позиции воспроизведения и caret в полях ввода больше не вызывают лишнюю полноэкранную перерисовку при software rendering; release binary дополнительно уменьшен strip symbols.

### Исправлено
- Лайки плейлистов используют подтверждённый API `add-multiple/remove` и сохраняются после перезапуска даже до полной загрузки библиотеки.
- Вкладка любимых артистов корректно разбирает актуальный формат ответа API.
- Очередь «Моей Волны» сохраняет радио-режим при выборе трека и продолжает догружать рекомендации; ручной переход в конце очереди больше не возвращает к первому треку без repeat. Обычная Волна снова всегда стартует из `user:onyourwave`, а seed текущего трека используется только для явного действия «Радио по текущему треку».
- Тексты песен привязаны к текущему треку и не сохраняют устаревшее состояние после переключения.
- `Ctrl+F` открывает видимую страницу поиска, кнопка «Слушать» пропускает недоступные треки, «Добавить играющий» доступна только для собственных плейлистов, а режим repeat-one отмечен значком `1`.

## [0.2.0] - 2026-12-13

### Удалено
- Полностью убрана возможность скачивания треков в локальные файлы: удалена кнопка скачивания в плеере, пункт меню, сочетание `Ctrl+D`, вкладка «Загрузки», оффлайн-воспроизведение скачанных файлов, функция `downloads_dir()` и зависимость `lofty`. Клиент предназначен исключительно для потокового прослушивания.

### Изменено
- Вся документация (`README.md`, `docs/*`, `CONTRIBUTING.md`, `SECURITY.md`, `CHANGELOG.md`, `CODE_OF_CONDUCT.md`), шаблоны GitHub, скрипты сборки и модульные комментарии в коде Rust переведены на русский язык.
- Явно обозначено, что проект является неофициальным клиентом Яндекс Музыки и экспериментом по тестированию возможностей Rust + GPUI.

## [0.1.0] - 2026-12-13

### Добавлено
- Первая публичная версия неофициального нативного десктоп-клиента YandexFast на Rust + `gpui-kit`.
- Потоковое воспроизведение HQ / Lossless, предзагрузка следующего трека и ленивая инициализация аудиоустройства (`rodio`).
- «Моя волна» (Rotor), анимированный GPU-визуализатор спектра, Главная, Чарт, Моя музыка и авто-поиск с debounce.
- Синхронизированные (LRC) и обычные тексты песен.
- Вход через OAuth Device Flow (`ya.ru/device`) и ручной ввод OAuth-токена.
- Нативное системное меню macOS (`YandexFast`, `File`, `Edit`, `Playback`, `Window`) и стандартные действия окна (включая `Cmd+W` с повторным открытием из Dock).
- Кроссплатформенные CI и Release workflow в GitHub Actions (macOS Universal, Linux `x86_64`, Windows `x86_64`, `SHA256SUMS.txt`).
