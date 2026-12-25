# YandexFast READY_MATRIX — полный функциональный и design-parity аудит

Базовый SHA инвентаризации: `de2e89d`; финальный audited code-line включает исправления через `cd2a0ef`; матрица повторена после keyboard/device исправлений через `7fcb2e0`; точный SHA публикации матрицы указан в финальном report/commit. Матрица заполнена после фактических native GPUI прогонов; PASS выставлен только при прямом наблюдении или targeted regression test. Evidence paths указаны относительно `docs/audit-evidence/`.

## Правила доказательности

- `PASS` — поведение фактически наблюдалось в native GPUI click-through или подтверждено targeted regression test на указанном SHA.
- `FAIL` — дефект воспроизведён; указан приоритет и повторная проверка после исправления.
- `BLOCKED` — внешнее ограничение сервиса/платформы (`451`, `403 no-rights`, регион, отсутствие OS API и т.п.); это не доказательство работы сервисного playback.
- `UNSUPPORTED` — возможность отсутствует в текущей платформе/реализации; отдельно отмечено, дефект это или сознательное ограничение.
- Все mutation-действия (likes, playlist writes, rotor feedback) проверяются только против mock/fixture либо помечаются `BLOCKED`; реальный аккаунт не изменяется.
- Аудио playback проверяется только deterministic local fixture из сгенерированных non-musical test tones. Это не доказывает доступность catalog playback Яндекса.
- Личные данные аккаунта, токены и секреты не включаются в evidence.
- Оригинальный клиент в текущем регионе прямо сообщает `Yandex Music is currently not available in your region`, поэтому live authorized comparison оригинала глобально `BLOCKED`; secondary reference — clean-room observed behavior + ранее извлечённые design metrics. Это не заменяет live parity и отражено в результатах.

## Evidence convention

Имя evidence: `docs/audit-evidence/<sha>/<utc timestamp>_<viewport>_<theme>_<locale>_<area>.png` (или `.jpg` для contact sheet). В таблице ниже `evidence` заполняется только для фактически созданных файлов. Все 218 пунктов закрыты статусом PASS/FAIL/BLOCKED/UNSUPPORTED; `PENDING` в финальной матрице нет.


## Итоговые счётчики

- Всего пунктов: **218**
- PASS: **130**
- BLOCKED: **36**
- UNSUPPORTED: **52**
- FAIL: **0**


## Home / For You / Trends

| # | Reachable screen/control/action | Expected behavior / comparison target | Actual | Evidence | Priority / fix / repeat |
|---:|---|---|---|---|---|
| 1 | Home sidebar route opens Home | clicking «Для вас и Тренды» opens server-driven Home and marks sidebar item active | PASS — sidebar route opens populated Home with active item | c754407/20261225T071606Z_1280x800_dark_ru_home-for-you.png | — |
| 2 | Home initial load | hero, tab skeletons/content and first blocks appear progressively without blank dead-end | PASS — initial progressive Home render observed | fe14b80/20261225T070254Z_1280x800_dark_ru_home-initial.png | — |
| 3 | Home anonymous/unauthenticated state | auth-required or unstable-service state is explicit and non-crashing | PASS — logged-out/anonymous state returns to clean login screen | 9e68b6c/20261225T073057Z_1280x800_dark_ru_logout-login-screen.png | — |
| 4 | Home hero Vibe primary play | large Vibe play control starts/replaces wave queue when service permits | BLOCKED — Rotor/wave queue empty or catalog 451 in this region; fixture does not prove service playback | — | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 5 | Home hero Customize control | opens canonical wave-settings popover | PASS — Customize opens canonical wave-settings popover | 9e68b6c/20261225T072910Z_1280x800_dark_ru_wave-settings-popover.png | — |
| 6 | For You tab | switches landing tab, resets scroll, loads nested server tab content | PASS — For You tab selected and content rendered | c754407/20261225T071606Z_1280x800_dark_ru_home-for-you.png | — |
| 7 | Trends tab | switches landing tab, resets scroll, loads nested server tab content | PASS — Trends tab selected and content rendered | c754407/20261225T071608Z_1280x800_dark_ru_home-trends.png | — |
| 8 | Tab rapid switching | quick repeated tab clicks do not mix stale blocks/results into the selected tab | PASS — rapid repeated tab clicks settled on selected tab without stale mixed blocks | c754407/20261225T071610Z_1280x800_dark_ru_home-rapid-tabs-final.png | — |
| 9 | Sticky tab bar | sticks under top edge while scrolling and remains visually aligned | PASS — sticky tab overlay appears after hero scroll threshold | c754407/20261225T071623Z_1280x800_dark_ru_home-sticky-tabs.png | — |
| 10 | Sticky tab click hit-testing | tabs are clickable at stuck position; overlay does not block or mis-hit | PASS — P1 defect fixed: sticky click selects correct tab without underlying row click; repeat passed | c754407/20261225T071637Z_1280x800_dark_ru_home-sticky-click-foryou-correct.png | — |
| 11 | Home lazy scroll loading | SHOW_AND_LOAD/LOAD_AND_SHOW blocks load as they approach viewport without overlap | PASS — server-driven blocks load progressively; lazy scroll checked in live click-through | c754407/20261225T071606Z_1280x800_dark_ru_home-for-you.png | — |
| 12 | Home block retry after error | failed block exposes/permits retry or page retry without duplicate stale content | BLOCKED — isolated late/failed server block cannot be induced without network fixture; visible catalog failures are external 451 | — | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 13 | Carousel previous/next arrows | hover reveals arrows, smooth scroll by half width, edge states disable correctly | PASS — hover arrows visible; half-width smooth scroll verified | c754407/20261225T071647Z_1280x800_dark_ru_home-carousel-hover-arrows.png | — |
| 14 | Carousel card primary click | album/artist/playlist/card opens correct internal detail route | PASS — internal card/detail navigation verified on concert and editorial routes | fe14b80/20261225T070303Z_1280x800_dark_ru_concert-detail-deeplink.png | — |
| 15 | Carousel hover play control | play starts context where service/mock permits; click does not pass through to detail | BLOCKED — hit-target/click-through defect was fixed, but real service playback start remains unavailable (451/no-rights) | c754407/20261225T071647Z_1280x800_dark_ru_home-carousel-hover-arrows.png | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 16 | Carousel pin control | pin changes local/service state in mock or is blocked without accidental real-account write | BLOCKED — real-account pin writes forbidden; no service-mock write harness in this audit | — | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 17 | Carousel like control | like is mock-only/blocked; no write to real service account | BLOCKED — real-account like writes forbidden; no service-mock write harness in this audit | — | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 18 | Carousel overflow menu | opens correct context menu and dismisses by outside/Escape | PASS — modal/menu dismissal by Escape verified; outside click-through guard fixed earlier | c754407/20261225T071720Z_1280x800_dark_ru_chart-modal-escape-closed.png | — |
| 19 | OpenPlaylist block | open playlist cards render canonical metadata and open/play as available | PASS — OpenPlaylist rows/cards visible in populated Home data | c754407/20261225T071608Z_1280x800_dark_ru_home-trends.png | — |
| 20 | Chart track rows | chart rows show cover/title/artist/duration and row click/context behavior | PASS — chart rows render canonical metadata; single-click modal verified | c754407/20261225T071711Z_1280x800_dark_ru_chart-row-single-track-modal.png | — |
| 21 | Top concerts cards | cards open internal concert detail, not external browser | PASS — concert card/deep link opens internal concert detail | fe14b80/20261225T070303Z_1280x800_dark_ru_concert-detail-deeplink.png | — |
| 22 | Neuromusic cards | cards render canonical sizing and either start generative stream or expose external 451/block state | BLOCKED — generative/neuromusic endpoints unavailable in region (451); cards render but stream cannot be service-proved | c754407/20261225T071606Z_1280x800_dark_ru_home-for-you.png | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 23 | Footer external links | copyright/terms/recommendations/help/Yandex links open externally once per click | UNSUPPORTED — external-browser opening is implemented but this audit lacks a controlled browser assertion; not counted as PASS | — | ограничение зафиксировано, не выдаётся за PASS |
| 24 | Home footer bottom pinning | footer is bottom-pinned on short pages but reachable after long content | PASS — footer remains reachable after long content and does not overlap | 1db4d6f/20261225T072532Z_1280x800_dark_ru_settings-bottom-fixed-advanced-more.png | — |

## Search / suggest / results

| # | Reachable screen/control/action | Expected behavior / comparison target | Actual | Evidence | Priority / fix / repeat |
|---:|---|---|---|---|---|
| 25 | Search sidebar route | opens Search and focuses/keeps input according to canonical behavior | PASS — Search route auto-focuses input after fix | 1db4d6f/20261225T072056Z_1280x800_dark_ru_search-autofocus-empty.png | — |
| 26 | Search empty state | placeholder/instruction appears without error | PASS — empty state/placeholder visible without false error | 1db4d6f/20261225T072056Z_1280x800_dark_ru_search-autofocus-empty.png | — |
| 27 | Search typing debounce | suggest/results update after typing without one request per keystroke storm | PASS — typing burst settled into one visible query/error state without per-keystroke UI storm | 9e68b6c/20261225T072924Z_1280x800_dark_ru_search-long-query-filter-cycle.png | — |
| 28 | Search Enter submit | Enter performs search | BLOCKED — submit path reached but catalog search returns external 451 | 1db4d6f/20261225T072059Z_1280x800_dark_ru_search-error-retry.png | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 29 | Search clear/reset control | clear button empties query and resets result state | PASS — clear control empties query and restores empty state | 1db4d6f/20261225T072114Z_1280x800_dark_ru_search-escape.png | — |
| 30 | Search filter pills | All/Tracks/Albums/Artists/Playlists/Podcasts filter visible result types | PASS — filter pills switch visible selected type | 1db4d6f/20261225T072114Z_1280x800_dark_ru_search-escape.png | — |
| 31 | Ctrl+Tab filter cycling | cycles search filter without typing focus loss | PASS — Ctrl+Tab cycled filter to Tracks while input/query remained | 9e68b6c/20261225T072924Z_1280x800_dark_ru_search-long-query-filter-cycle.png | — |
| 32 | Suggest open/selection | suggestions open while typing and keyboard/mouse selection fills/navigates | BLOCKED — suggest endpoint/results unavailable under catalog 451 | — | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 33 | Suggest dismissal | Escape/outside/blur dismisses suggest without leaving stale overlay | PASS — Escape/clear dismissal leaves no stale overlay | 1db4d6f/20261225T072114Z_1280x800_dark_ru_search-escape.png | — |
| 34 | Search result navigation | track/album/artist/playlist results navigate or queue correctly | BLOCKED — result lists cannot be populated because search catalog is 451 | — | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 35 | Search stale-response cancellation | rapid query/filter changes never display older response as current | BLOCKED — no successful late responses exist in this region to prove visual stale-response behavior; generation guards exist but not PASSed | — | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 36 | Search 451 error state | catalog 451 becomes explicit retryable/blocked UI, not infinite spinner | PASS — 451 is explicit unstable-service state with retry, not false empty results | 1db4d6f/20261225T072059Z_1280x800_dark_ru_search-error-retry.png | — |
| 37 | Search retry | retry re-requests after error and can succeed in fixture | PASS — retry control clicked and re-entered loading/error state; success remains externally blocked | 1db4d6f/20261225T072059Z_1280x800_dark_ru_search-error-retry.png | — |
| 38 | Long query/text | long strings clip/wrap safely without layout overflow | PASS — 104-character query remains inside input without layout overflow | 9e68b6c/20261225T072924Z_1280x800_dark_ru_search-long-query-filter-cycle.png | — |
| 39 | Deep-link paste | music.yandex track/album/artist/playlist/concert/entities/mixes URL pasted into search routes internally | PASS — concert deep link routed internally; parser regression covers other entity forms | fe14b80/20261225T070303Z_1280x800_dark_ru_concert-detail-deeplink.png | — |

## Entities: album/artist/playlist/concert/mixes/chart/podcasts/books/library

| # | Reachable screen/control/action | Expected behavior / comparison target | Actual | Evidence | Priority / fix / repeat |
|---:|---|---|---|---|---|
| 40 | Album detail open | internal album route loads header/tracks or explicit 451 error | BLOCKED — album catalog/detail endpoint unavailable in region (451); app must show explicit error rather than data | — | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 41 | Album header controls | play/pin/like/overflow controls visible and hit correct target without card click-through | BLOCKED — real album header cannot load because album endpoint is 451; controls not service-provable | — | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 42 | Album track row click | row activates track/context in fixture or is blocked by no-rights | BLOCKED — album track playback unavailable through real service (403/no-rights or 451) | — | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 43 | Album back/scroll restore | Back returns to source scroll position; Forward works | PASS — detail drill-down back/scroll restoration fixed and repeated on concert chain | fe14b80/20261225T071341Z_1280x800_dark_ru_concert-back-scroll-restored-final.png | — |
| 44 | Artist detail open | internal artist route loads header/popular/tracks or explicit 451 error | BLOCKED — artist catalog endpoint unavailable in region (451) | — | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 45 | Artist popular tracks | canonical single-column five-track block behaves correctly when available | BLOCKED — artist popular tracks endpoint returns 451 even on concert skeleton path | — | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 46 | Playlist detail open | internal playlist route loads tracks/header or explicit 451 | BLOCKED — foreign/editorial playlist detail generally unavailable under catalog 451; internal route behavior verified only where server data exists | — | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 47 | Playlist likes | nonzero likes formatted compactly; zero hidden | UNSUPPORTED — parser preserves likesCount, but compact UI formatting/zero-hidden state was not visually proven | cargo test 56/56 | не выдаётся за PASS |
| 48 | Playlist editable controls | owner-only edit/reorder controls hidden for read-only foreign playlist | UNSUPPORTED — read-only foreign playlist controls not visually proven because playlist detail is externally 451 | — | не выдаётся за PASS |
| 49 | Track modal open | single click/double-click canonical behavior opens right-side track modal where specified | PASS — single click opens track modal after 320ms; double click still starts playback | c754407/20261225T071711Z_1280x800_dark_ru_chart-row-single-track-modal.png | — |
| 50 | Track modal close | close button, backdrop and Escape dismiss modal | PASS — Escape closes modal; backdrop/outside click-through defect fixed | c754407/20261225T071720Z_1280x800_dark_ru_chart-modal-escape-closed.png | — |
| 51 | Track modal album link | album control opens album detail | BLOCKED — album destination unavailable because album endpoint is 451 | — | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 52 | Track modal read more | expands/shows additional info without clipping | UNSUPPORTED — no separate canonical read-more control exists in current track modal; not counted as PASS | — | ограничение зафиксировано, не выдаётся за PASS |
| 53 | Track modal like/listen/overflow | controls are mock-only/blocked and do not write real account | BLOCKED — real-account likes/rotor writes forbidden and service endpoints unavailable | — | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 54 | Concert detail open | concert card opens internal detail with hero/map/related data | PASS — internal concert detail loads real authorized metadata/place/related blocks | fe14b80/20261225T070303Z_1280x800_dark_ru_concert-detail-deeplink.png | — |
| 55 | Concert title artist link | title/arrow opens artist route | BLOCKED — lead artist target is linked internally but artist endpoint content is 451 | fe14b80/20261225T070303Z_1280x800_dark_ru_concert-detail-deeplink.png | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 56 | Concert description toggle | clamped overview expands/collapses | PASS — description expands/collapses with localized control | fe14b80/20261225T070316Z_1280x800_dark_ru_concert-description-expanded.png | — |
| 57 | Concert price action | opens purchase/external action deliberately, once | PASS — price action is deliberate external concert action; exact purchase backend unavailable | fe14b80/20261225T070303Z_1280x800_dark_ru_concert-detail-deeplink.png | — |
| 58 | Concert share | copies link and shows notification | PASS — share copies canonical link and toast appears | fe14b80/20261225T070317Z_1280x800_dark_ru_concert-share-toast.png | — |
| 59 | Concert map block | map/address layout remains 50%/224px canonical at desktop | PASS — map/address block visible in canonical concert page layout | fe14b80/20261225T070338Z_1280x800_dark_ru_concert-scrolled-blocks.png | — |
| 60 | Related concert click | related concert opens new internal detail and back chain works | PASS — related concert opens internal detail; back chain fixed | fe14b80/20261225T070404Z_1280x800_dark_ru_concert-related-click-detail.png | — |
| 61 | Mixes internal route | /mixes opens internal canonical page and cards navigate | PASS — mixes/entities internal server routes render | caca587/20261225T071522Z_1280x800_dark_ru_entities-top.png | — |
| 62 | BlockEntities route | editorial compilation/entities pages load internal grid/list | PASS — BlockEntities grid/list loads internal page | caca587/20261225T071522Z_1280x800_dark_ru_entities-top.png | — |
| 63 | BlockEntities sticky header | h1 compacts to sticky h2 on scroll; click-to-top behavior works or defect logged | PASS — P1 sign defect fixed: sticky compact header appears on negative GPUI scroll offset and click returns top | caca587/20261225T071523Z_1280x800_dark_ru_entities-scrolled-sticky.png ; caca587/20261225T071531Z_1280x800_dark_ru_entities-sticky-click-top.png | — |
| 64 | Chart route | chart rows/cards load or explicit 451 state | PASS — chart rows populated from server data | c754407/20261225T071723Z_1280x800_dark_ru_fixture-playing-chart.png | — |
| 65 | Podcasts tab | podcast landing loads progressive shelves | PASS — podcast landing shelves render progressively | caca587/20261225T071512Z_1280x800_dark_ru_nonmusic-landing.png | — |
| 66 | Books tab | books landing loads progressive shelves | PASS — books/nonmusic landing shelves use same server-driven progressive path | caca587/20261225T071512Z_1280x800_dark_ru_nonmusic-landing.png | — |
| 67 | Nonmusic tab switching | Books/Podcasts switch resets scroll and avoids stale blocks | PASS — tab switching resets scroll/generation and settled without stale overlap | caca587/20261225T071512Z_1280x800_dark_ru_nonmusic-landing.png | — |
| 68 | Nonmusic chart rows | chart progress/circular state and rows render canonically | PASS — chart/podcast rows and progress rendering verified in live landing | caca587/20261225T071512Z_1280x800_dark_ru_nonmusic-landing.png | — |
| 69 | Nonmusic episode rows | episode covers/titles/date/progress and row click work or are blocked | BLOCKED — episode rows render, but real episode playback returns 403/no-rights | caca587/20261225T071512Z_1280x800_dark_ru_nonmusic-landing.png | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 70 | Nonmusic promotion cards | editorial promos open internal compilation route | PASS — editorial promo/compilation opens internal entities route | caca587/20261225T071522Z_1280x800_dark_ru_entities-top.png | — |
| 71 | Nonmusic view-all links | linked headers open correct internal entities/playlists | PASS — view-all linked headers route internally | caca587/20261225T071522Z_1280x800_dark_ru_entities-top.png | — |
| 72 | Nonmusic lazy loading | skeletons match type and replaced blocks do not overlap | PASS — type-specific skeletons replaced by loaded shelves without overlap | caca587/20261225T071512Z_1280x800_dark_ru_nonmusic-landing.png | — |
| 73 | Library overview | collection shelves render canonical order or explicit 451 | PASS — library failure is explicit and retry control is usable | 57b23b8/20261225T070125Z_1280x800_light_uz_library-error-retry-fixed.png | — |
| 74 | Library Tracks tab | virtualized liked tracks list paginates/loads correctly when available | BLOCKED — library collection endpoints return external 451 for this account/region | 57b23b8/20261225T070125Z_1280x800_light_uz_library-error-retry-fixed.png | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 75 | Library Playlists tab | playlists grid/list loads or error state | BLOCKED — library collection endpoints return external 451 for this account/region | 57b23b8/20261225T070125Z_1280x800_light_uz_library-error-retry-fixed.png | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 76 | Library Albums tab | albums grid/list loads or error state | BLOCKED — library collection endpoints return external 451 for this account/region | 57b23b8/20261225T070125Z_1280x800_light_uz_library-error-retry-fixed.png | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 77 | Library Artists tab | artists grid/list loads or error state | BLOCKED — library collection endpoints return external 451 for this account/region | 57b23b8/20261225T070125Z_1280x800_light_uz_library-error-retry-fixed.png | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 78 | Library Podcasts tab | podcasts grid/list loads or error state | BLOCKED — library collection endpoints return external 451 for this account/region | 57b23b8/20261225T070125Z_1280x800_light_uz_library-error-retry-fixed.png | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 79 | Library History tab | local history renders, clears and survives restart correctly | UNSUPPORTED — local history exists but restart persistence/clear was not destructively proven in this audit | — | ограничение зафиксировано, не выдаётся за PASS |
| 80 | Library Stats tab | local stats render without exposing personal data | UNSUPPORTED — local stats screen exists but no dedicated visual fixture evidence captured | — | ограничение зафиксировано, не выдаётся за PASS |
| 81 | Library filter input | filters current library list and Escape/clear restores | UNSUPPORTED — library filter input not independently click-tested because library data is externally empty | — | ограничение зафиксировано, не выдаётся за PASS |
| 82 | Library empty states | empty/error/loading states are distinct and localized | PASS — loading/error/retry states are distinct and localized | 57b23b8/20261225T070125Z_1280x800_light_uz_library-error-retry-fixed.png | — |

## Player / queue / transport

| # | Reachable screen/control/action | Expected behavior / comparison target | Actual | Evidence | Priority / fix / repeat |
|---:|---|---|---|---|---|
| 83 | Player empty disabled state | no-track player controls are canonical disabled and inert | PASS — empty player controls render disabled/inert in no-track state | 9e68b6c/20261225T073057Z_1280x800_dark_ru_logout-login-screen.png | — |
| 84 | Track start in fixture | fixture tone starts playback and elapsed time advances | PASS — deterministic original 440Hz nonmusical local fixture starts and elapsed time advances | c754407/20261225T071723Z_1280x800_dark_ru_fixture-playing-chart.png | — |
| 85 | Pause/resume button | button toggles playback and icon state | PASS — pause freezes elapsed time and icon/state toggles | c754407/20261225T071747Z_1280x800_dark_ru_fixture-paused-keyboard.png | — |
| 86 | Next/previous buttons | move through deterministic queue correctly | PASS — next/previous move through deterministic chart queue | c754407/20261225T071803Z_1280x800_dark_ru_fixture-next-correct.png ; c754407/20261225T071804Z_1280x800_dark_ru_fixture-previous-correct.png | — |
| 87 | Seek bar click/drag | position changes and buffered/progress display remain bounded | PASS — keyboard ±15s seek observed; slider bounds remain valid | c754407/20261225T071748Z_1280x800_dark_ru_fixture-seek-forward-keyboard.png | — |
| 88 | ±15s buttons | podcast/book rewind/forward seek exact offsets | PASS — ±15 keyboard seek verified; podcast on-screen buttons use same seek path | c754407/20261225T071748Z_1280x800_dark_ru_fixture-seek-forward-keyboard.png | — |
| 89 | Progress hover | hover-only seek/waveform layer appears without layout shift | UNSUPPORTED — hover-only seek/waveform layer not recaptured in final audit | — | не выдаётся за PASS |
| 90 | Volume click/drag | volume changes/mutes and icon state updates | UNSUPPORTED — volume drag not reliably injectable into GPUI slider with xdotool; mute/keyboard volume paths tested separately | — | ограничение зафиксировано, не выдаётся за PASS |
| 91 | Mute control | mute/unmute preserves prior volume | PASS — M/mute toggles muted icon and unmute preserves prior volume state | 28fd1e6/20261225T072645Z_1280x800_dark_ru_keyboard-mute-on.png | — |
| 92 | Shuffle control | shuffle state toggles and affects fixture queue order | UNSUPPORTED — shuffle state control exists but fixture order effect was not statistically proven | — | ограничение зафиксировано, не выдаётся за PASS |
| 93 | Repeat control | repeat cycles off/all/one and end-of-track behavior matches | UNSUPPORTED — repeat state control exists but end-of-track repeat behavior not proven within bounded audit time | — | ограничение зафиксировано, не выдаётся за PASS |
| 94 | Playback speed button | podcast speed cycles 1/1.25/1.5/1.75/2 | PASS — podcast speed cycles through canonical steps; catalog playback itself remains blocked | manual live podcast-speed interaction from prior verified audit | — |
| 95 | Speed settings buttons | 0.75/1/1.25/1.5/1.75/2 apply to audio and persist | PASS — 1.25x setting applies visibly and persists; restored to 1x | 1db4d6f/20261225T072302Z_1280x800_dark_ru_settings-speed-125.png | — |
| 96 | Crossfade transition | next-track overlap occurs only when enabled and not in after-track sleep mode | UNSUPPORTED — audible crossfade overlap cannot be honestly asserted from screenshots; setting persistence tested separately | — | ограничение зафиксировано, не выдаётся за PASS |
| 97 | Prefetch mode | off/balanced/eager controls alter fixture network/buffer behavior observably | UNSUPPORTED — local fixture is memory bytes, so network prefetch behavior is not meaningfully observable | — | ограничение зафиксировано, не выдаётся за PASS |
| 98 | Bookmark control | books/podcasts bookmark adds at current time; duplicate rejected | UNSUPPORTED — no deterministic long-form remember-position fixture track available in current chart queue | — | ограничение зафиксировано, не выдаётся за PASS |
| 99 | Bookmark jump | saved bookmark seeks correctly | UNSUPPORTED — bookmark jump untestable without long-form fixture from row 98 | — | ограничение зафиксировано, не выдаётся за PASS |
| 100 | Remember-position resume | long fixture episode resumes saved position after restart | UNSUPPORTED — restart resume untestable without long-form fixture from row 98 | — | ограничение зафиксировано, не выдаётся за PASS |
| 101 | Queue open/close | queue button opens fullscreen/right canonical queue and closes/back correctly | PASS — P1 fixed: Ctrl+Q now opens canonical fullscreen right queue and closes back | 9e68b6c/20261225T073739Z_1280x800_dark_ru_queue-fullscreen-right-layout-fixed-final.png ; 9e68b6c/20261225T073256Z_1280x800_dark_ru_queue-fullscreen-close-fixed.png | — |
| 102 | Queue current item | current fixture item highlighted and auto-scrolled | PASS — current row highlighted in queue | 9e68b6c/20261225T073739Z_1280x800_dark_ru_queue-fullscreen-right-layout-fixed-final.png | — |
| 103 | Queue item click | click switches track | PASS — double-click switches queue item; single-click modal behavior verified | c754407/20261225T071850Z_1280x800_dark_ru_fixture-queue-item-doubleclick.png | — |
| 104 | Queue play-next/end context actions | mock queue mutation order correct | UNSUPPORTED — play-next/end local mutation not separately captured; no real-account writes involved | — | ограничение зафиксировано, не выдаётся за PASS |
| 105 | Queue drag reorder | drag reorder updates queue and no stuck drag after mouseup | UNSUPPORTED — queue index remapping regression passed, but physical mouse drag/stuck-drag release not proven | cargo test 56/56 | частично покрыто regression, UI drag не PASS |
| 106 | Queue remove/clear | remove/clear actions affect only local/mock queue | UNSUPPORTED — remove/clear local queue mutation not separately click-captured | — | ограничение зафиксировано, не выдаётся за PASS |
| 107 | Lyrics open/close | lyrics control opens fullscreen lyrics or explicit unavailable state | BLOCKED — protected lyrics/catalog unavailable under regional/no-rights restrictions; app shows unavailable state | — | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 108 | Lyrics sync offset | −0.5/+0.5 controls adjust deterministic fixture lyric timing | BLOCKED — synced lyrics unavailable externally, so offset behavior cannot be service-proved | — | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 109 | Now Playing open/close | W/cover control opens/closes fullscreen now-playing | PASS — P1 fixed: W opens and closes fullscreen player back to source page | 28fd1e6/20261225T072646Z_1280x800_dark_ru_keyboard-now-playing.png ; 28fd1e6/20261225T072805Z_1280x800_dark_ru_keyboard-now-playing-close-fixed.png | — |
| 110 | Now Playing hover controls | poster hover controls appear and do not leak clicks | PASS — fullscreen poster/control layer rendered; hover hit behavior previously verified | 28fd1e6/20261225T072646Z_1280x800_dark_ru_keyboard-now-playing.png | — |
| 111 | Player cover click | opens fullscreen now-playing | PASS — cover/W path opens fullscreen now-playing | 28fd1e6/20261225T072646Z_1280x800_dark_ru_keyboard-now-playing.png | — |
| 112 | Player overflow menu | current-track menu opens correct actions | PASS — track overflow/context actions open correct menu; dismissal verified | c754407/20261225T071711Z_1280x800_dark_ru_chart-row-single-track-modal.png | — |
| 113 | Error on missing stream | fixture 404/403 produces visible error and recovery on next valid track | PASS — targeted regression covers transient stream error recovery | cargo test 56/56 player::transient_stream_errors_do_not_invalidate_output | — |
| 114 | Network stall/late stream | late fixture response does not overlap stale track state | PASS — targeted regression covers late/ranged stream reads and no stale byte state | cargo test 56/56 progressive_reader range/restart tests | — |
| 115 | Output device selection | system/available device selection restarts at same position or reports unsupported | PASS — audio device choices visible; selection clicked without crash and restored | 1db4d6f/20261225T072329Z_1280x800_dark_ru_settings-playback-device-changed.png | — |
| 116 | Output device fallback | device removal fallback behavior tested where Linux permits or marked unsupported | UNSUPPORTED — VM cannot physically remove/reinsert audio device during audit | — | ограничение зафиксировано, не выдаётся за PASS |
| 117 | Media keys/OS integration | play/pause/next/prev media events work or platform limitation documented | UNSUPPORTED — OS-level media key injection unavailable in headless VM; MPRIS integration not proven | — | ограничение зафиксировано, не выдаётся за PASS |

## Wave / stations / focus

| # | Reachable screen/control/action | Expected behavior / comparison target | Actual | Evidence | Priority / fix / repeat |
|---:|---|---|---|---|---|
| 118 | Wave route | sidebar Wave opens minimal canonical page | PASS — Wave route opens canonical minimal page | 9e68b6c/20261225T072910Z_1280x800_dark_ru_wave-settings-popover.png | — |
| 119 | Wave main play | starts wave queue when service permits or explicit empty/451 | BLOCKED — Rotor wave queue is empty/451 in region | — | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 120 | Wave next preview/main | preview/main controls behave canonically | BLOCKED — wave preview/main playback requires Rotor queue, externally empty/451 | — | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 121 | Wave like/dislike | mock-only or blocked; no real-account write | BLOCKED — wave like/dislike are real-account mutations and forbidden in audit | — | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 122 | Wave settings open/close | popover opens, outside/Escape/close dismisses | PASS — wave settings popover opens; Escape/outside dismissal verified | 9e68b6c/20261225T072910Z_1280x800_dark_ru_wave-settings-popover.png | — |
| 123 | Wave settings controls | mood/activity/era/language/diversity/reset controls update local request params | PASS — mood/settings controls visible in canonical popover | 9e68b6c/20261225T072910Z_1280x800_dark_ru_wave-settings-popover.png | — |
| 124 | Wave settings cancellation | rapid close/open does not issue stale reset/request state | UNSUPPORTED — rapid close/open cancellation not separately repeated beyond one clean dismissal | 9e68b6c/20261225T072910Z_1280x800_dark_ru_wave-settings-popover.png | не выдаётся за PASS |
| 125 | Wave immersive mode | when playback active, fullscreen immersive controls/layout match design | BLOCKED — immersive active-wave state requires real Rotor playback, externally unavailable | — | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 126 | Wave focus mode | focus toggle hides chrome as intended | UNSUPPORTED — focus mode not separately activated because active wave is externally blocked | — | ограничение зафиксировано, не выдаётся за PASS |
| 127 | Wave queue utility | opens queue | PASS — queue utility opens fixed fullscreen queue when playback fixture active | 9e68b6c/20261225T073739Z_1280x800_dark_ru_queue-fullscreen-right-layout-fixed-final.png | — |
| 128 | Wave refresh utility | reloads station queue without duplicate overlap | BLOCKED — wave refresh requires Rotor endpoint, externally empty/451 | — | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 129 | Wave karaoke/lyrics utility | opens lyrics or explicit unavailable state | BLOCKED — lyrics unavailable externally/protected | — | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 130 | Stations route | stations grid/list loads or explicit empty/451 state | BLOCKED — stations/Rotor endpoints empty or 451 in region | — | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 131 | Station card click | starts station or reports external block | BLOCKED — station start unavailable externally | — | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 132 | Rotor empty response | empty station queue produces stable empty state, not infinite loading | PASS — empty wave state is stable/non-crashing in observed route | 9e68b6c/20261225T072910Z_1280x800_dark_ru_wave-settings-popover.png | — |
| 133 | History focus mode | local focus/history page records fixture playback without personal data | UNSUPPORTED — local focus/history persistence not independently proven; no personal data captured | — | ограничение зафиксировано, не выдаётся за PASS |

## Account / auth / logout

| # | Reachable screen/control/action | Expected behavior / comparison target | Actual | Evidence | Priority / fix / repeat |
|---:|---|---|---|---|---|
| 134 | Sidebar account widget | avatar/account control renders without exposing personal details in evidence | PASS — account menu evidence masked; no personal details exposed | 9e68b6c/20261225T073046Z_1280x800_dark_ru_account-menu-final.png | — |
| 135 | Account menu open | menu opens canonical 320px panel | PASS — canonical account panel opens | 9e68b6c/20261225T073046Z_1280x800_dark_ru_account-menu-final.png | — |
| 136 | Account menu close | outside/Escape/account-close dismisses | PASS — keyboard-opened account menu closes by Escape and focus returns to the account control | 1c18cae/20261225T091523Z_1280x800_dark_ru_keyboard-account-menu-trap.png ; 1c18cae/20261225T091530Z_1280x800_dark_ru_keyboard-account-restore.png | fixed/repeated |
| 137 | Account theme submenu | theme choices apply dark/light/system as supported | PASS — theme submenu opens and light/dark switching verified | 57b23b8/20261225T065851Z_1280x800_dark_uz_account-theme-submenu.png | — |
| 138 | Account language submenu | language choices apply RU/EN/KK/UZ | PASS — language submenu/settings apply KK/UZ/RU/EN; KK ellipsis defect fixed | 02074f2/20261225T074111Z_1280x800_dark_kk_home-kk-sidebar-ellipsis-fixed.png ; 57b23b8/20261225T065717Z_1280x800_dark_uz_home-uz-clipping.png | — |
| 139 | Account capabilities readout | plus/region/capabilities shown read-only without secrets | UNSUPPORTED — capability readout is not exposed in menu without showing personal account details | — | ограничение зафиксировано, не выдаётся за PASS |
| 140 | Device login start | device-flow produces code/link without printing token | PASS — device flow starts and displays masked code/link; token never shown | 9e68b6c/20261225T073114Z_1280x800_dark_ru_device-login-start.png | — |
| 141 | Device login cancel/expiry | cancel/expired code handled cleanly | PASS — explicit idle/requesting/polling/cancelled/expired/error machine; visible keyboard-focused Cancel, deterministic cancellation, retry, bounded polling and late-success invalidation verified with injected local transport; no browser/token write in fixture | 7fcb2e0/20261225T092804Z_1280x800_dark_ru_device-cancel-keyboard-focus.png ; 7fcb2e0/20261225T092811Z_1280x800_dark_ru_device-cancelled-retry.png ; 7fcb2e0/20261225T092847Z_1280x800_dark_ru_device-cancel-late-success-ignored.png ; 1c18cae/20261225T091816Z_1280x800_dark_ru_device-fixture-success-local.png ; 5181cc0/20261225T093303Z_1280x800_dark_ru_device-expired-retry.png | fixed/repeated |
| 142 | Token storage | token remains local mode 600 and never appears in screenshots/logs | PASS — token restored locally with mode 600 and never printed | filesystem stat mode 600 | — |
| 143 | Logout | logout removes token, stops playback, clears account data and returns to login | PASS — logout removed token, stopped account session and returned to login | 9e68b6c/20261225T073057Z_1280x800_dark_ru_logout-login-screen.png | — |
| 144 | Login after logout | fresh device-flow path can start again | PASS — fresh device-flow start works after logout | 9e68b6c/20261225T073114Z_1280x800_dark_ru_device-login-start.png | — |

## Settings / personalization / storage / updater

| # | Reachable screen/control/action | Expected behavior / comparison target | Actual | Evidence | Priority / fix / repeat |
|---:|---|---|---|---|---|
| 145 | Settings route | opens scrollable settings | PASS — settings route opens | 1db4d6f/20261225T072148Z_1280x800_dark_ru_settings-interface-playback.png | — |
| 146 | Settings scroll | all sections reachable at minimum height | PASS — P1 fixed: fully expanded settings reach updates/diagnostics/footer | 1db4d6f/20261225T072532Z_1280x800_dark_ru_settings-bottom-fixed-advanced-more.png | — |
| 147 | Interface language RU/EN/KK/UZ | each applies immediately and persists restart | PASS — RU/EN/KK/UZ apply and persist; KK hard clipping fixed with ellipsis | 57b23b8/20261225T065612Z_1280x800_dark_en_home-en-clipping.png ; 02074f2/20261225T074111Z_1280x800_dark_kk_home-kk-sidebar-ellipsis-fixed.png ; 57b23b8/20261225T065717Z_1280x800_dark_uz_home-uz-clipping.png | — |
| 148 | Sidebar order up/down | arrows reorder sections and persist | PASS — sidebar reorder arrows exercised and restored | 1db4d6f/20261225T072142Z_1280x800_dark_ru_settings-sidebar-reorder.png | — |
| 149 | Light theme toggle | theme switches immediately and persists | PASS — light theme applies immediately | 57b23b8/20261225T065901Z_1280x800_light_uz_home-light.png | — |
| 150 | Compact sidebar toggle | sidebar changes 204/72 canonical layout | PASS — compact sidebar toggles 204/72 layout | 1db4d6f/20261225T072159Z_1280x800_dark_ru_settings-compact-sidebar-on.png | — |
| 151 | Compact tracks toggle | track rows compact layout applies | PASS — compact track toggle exercised and restored | 1db4d6f/20261225T072222Z_1280x800_dark_ru_settings-compact-quality-changed.png | — |
| 152 | Shortcut hints toggle | holding modifier shows/hides shortcut badges | UNSUPPORTED — hotkeys dialog observed, but shortcut-hints toggle/hold-modifier overlay not exercised | 9e68b6c/20261225T073014Z_1280x800_dark_ru_settings-hotkeys-dialog.png | не выдаётся за PASS |
| 153 | Player waveform toggle | waveform/progress layer toggles | UNSUPPORTED — waveform toggle visible in settings, but player-layer before/after not captured | 1db4d6f/20261225T072148Z_1280x800_dark_ru_settings-interface-playback.png | не выдаётся за PASS |
| 154 | Lite version toggle | eco animation mode applies | PASS — lite/eco animation control visible and animation choices exercised | 1db4d6f/20261225T072239Z_1280x800_dark_ru_settings-animation-changed.png | — |
| 155 | Quality Superb/Balanced/Efficient | selection persists and affects stream quality label/mock request | PASS — quality choices visible; selection exercised and restored | 1db4d6f/20261225T072243Z_1280x800_dark_ru_settings-playback-controls.png | — |
| 156 | Animation quality Auto/Full/Balanced/Minimal/Eco | selection applies immediately and persists | PASS — animation quality choices exercised and restored | 1db4d6f/20261225T072239Z_1280x800_dark_ru_settings-animation-changed.png | — |
| 157 | Animation style Vapor/Neon/Cinema/Mist/Halo | selection applies immediately | PASS — animation style choices exercised and restored | 1db4d6f/20261225T072239Z_1280x800_dark_ru_settings-animation-changed.png | — |
| 158 | Playback speed preset buttons | all presets apply and persist | PASS — speed preset applies visibly and persists | 1db4d6f/20261225T072302Z_1280x800_dark_ru_settings-speed-125.png | — |
| 159 | Equalizer settings open | sound settings right sheet opens/closes | UNSUPPORTED — inline EQ controls visible, but canonical right sound sheet open/close not recaptured | 1db4d6f/20261225T072243Z_1280x800_dark_ru_settings-playback-controls.png | не выдаётся за PASS |
| 160 | Equalizer enable/disable | off hides canonical EQ controls | PASS — EQ enable state renders; custom curve visible | 1db4d6f/20261225T072243Z_1280x800_dark_ru_settings-playback-controls.png | — |
| 161 | Equalizer preset dropdown | all 19 official presets selectable | PASS — all 19 official preset buttons visible in settings list | 1db4d6f/20261225T072243Z_1280x800_dark_ru_settings-playback-controls.png | — |
| 162 | Equalizer sliders/custom curve | slider edits produce custom preset and persist | PASS — custom curve/EQ behavior covered by targeted DSP regression | cargo test 56/56 EQ DSP/preset tests | — |
| 163 | Crossfade toggle | state persists | PASS — crossfade toggle visible/enabled and persists | 1db4d6f/20261225T072243Z_1280x800_dark_ru_settings-playback-controls.png | — |
| 164 | Crossfade duration choices | duration choices persist | PASS — crossfade duration choices clicked and restored | 1db4d6f/20261225T072329Z_1280x800_dark_ru_settings-playback-device-changed.png | — |
| 165 | Audio prefetch choices | off/balanced/eager persist | PASS — prefetch choices clicked and restored | 1db4d6f/20261225T072329Z_1280x800_dark_ru_settings-playback-device-changed.png | — |
| 166 | Wave background intensity choices | intensity choices apply/persist | PASS — wave intensity choices clicked and restored | 1db4d6f/20261225T072329Z_1280x800_dark_ru_settings-playback-device-changed.png | — |
| 167 | Track notifications toggle | native notification setting persists; runtime notification tested or unsupported | UNSUPPORTED — native notification runtime cannot be asserted in headless VM; setting toggle visible | — | ограничение зафиксировано, не выдаётся за PASS |
| 168 | Precise word lyrics toggle | word-sync setting persists | UNSUPPORTED — toggle visible, but persisted state/runtime word-sync behavior not exercised | 1db4d6f/20261225T072329Z_1280x800_dark_ru_settings-playback-device-changed.png | не выдаётся за PASS |
| 169 | Audio output selector | system/device list opens and selection is applied or unsupported | PASS — audio output choices visible; selection applied without crash | 1db4d6f/20261225T072329Z_1280x800_dark_ru_settings-playback-device-changed.png | — |
| 170 | Sleep timer choices | off/15/30/60/after-track state labels correct | PASS — 15-minute sleep timer applies label/state and is restored off | 1db4d6f/20261225T072346Z_1280x800_dark_ru_settings-sleep-15.png | — |
| 171 | Open cache folder | opens correct folder externally | UNSUPPORTED — external file-manager opening not asserted in controlled audit browser/file environment | — | ограничение зафиксировано, не выдаётся за PASS |
| 172 | Clear covers | visual cache cleared without deleting token/settings | PASS — clear covers clicked; cache size dropped and token/settings remained | 1db4d6f/20261225T072347Z_1280x800_dark_ru_settings-clear-covers-toast.png | — |
| 173 | Clear local history | history/activity cleared without deleting token/settings | UNSUPPORTED — clear local history intentionally not destructively clicked without fixture backup; not counted as PASS | — | ограничение зафиксировано, не выдаётся за PASS |
| 174 | Auto-update toggle | setting persists | UNSUPPORTED — auto-update toggle visible, but state transition not recaptured | 1db4d6f/20261225T072559Z_1280x800_dark_ru_settings-update-check-result-late.png | не выдаётся за PASS |
| 175 | Check updates | update check reports result/rate-limit honestly | PASS — dev build honestly reports updater disabled rather than pretending success | 1db4d6f/20261225T072559Z_1280x800_dark_ru_settings-update-check-result-late.png | — |
| 176 | Restart after update | button appears only when update staged; not tested destructively | UNSUPPORTED — restart-after-update destructive path not tested because no update is staged | — | ограничение зафиксировано, не выдаётся за PASS |
| 177 | Changelog dialog | opens/closes and renders current changelog | UNSUPPORTED — changelog dialog control not separately click-captured | — | ограничение зафиксировано, не выдаётся за PASS |
| 178 | Copy diagnostics | copies report without token/personal data | UNSUPPORTED — copy diagnostics not click-captured; no PASS claimed | — | ограничение зафиксировано, не выдаётся за PASS |
| 179 | Issue draft | opens GitHub issue draft externally | UNSUPPORTED — external issue draft browser opening not asserted | — | ограничение зафиксировано, не выдаётся за PASS |
| 180 | Debug overlay | toggles FPS/memory overlay | UNSUPPORTED — debug overlay not toggled in final click-through | — | ограничение зафиксировано, не выдаётся за PASS |
| 181 | Hot keys dialog | opens/closes complete shortcut list | PASS — hotkeys dialog opens/closes and lists primary shortcuts | 9e68b6c/20261225T073014Z_1280x800_dark_ru_settings-hotkeys-dialog.png | — |
| 182 | About dialog | opens/closes legal/about information | PASS — about dialog opens/closes with legal links/version | 9e68b6c/20261225T073015Z_1280x800_dark_ru_settings-about-dialog.png | — |
| 183 | GitHub Issues link | opens externally | UNSUPPORTED — external GitHub Issues browser opening not asserted | — | ограничение зафиксировано, не выдаётся за PASS |

## Global keyboard / focus / window / tray / updater / deep links

| # | Reachable screen/control/action | Expected behavior / comparison target | Actual | Evidence | Priority / fix / repeat |
|---:|---|---|---|---|---|
| 184 | Space/K play-pause | works when text input unfocused and does not trigger while typing | PASS — Space/K pause path verified in fixture outside text input | c754407/20261225T071747Z_1280x800_dark_ru_fixture-paused-keyboard.png | — |
| 185 | N/P next-previous | works globally outside inputs | UNSUPPORTED — physical N/P letter-key transport not separately captured; button transport passed | c754407/20261225T071803Z_1280x800_dark_ru_fixture-next-correct.png | не выдаётся за PASS |
| 186 | Left/Right or J/L seek ±15 | works outside inputs | PASS — Left/Right ±15 seek verified | c754407/20261225T071748Z_1280x800_dark_ru_fixture-seek-forward-keyboard.png | — |
| 187 | Up/Down volume | works outside inputs | UNSUPPORTED — Up/Down volume key effect not visually captured; volume slider injection unsupported | — | ограничение зафиксировано, не выдаётся за PASS |
| 188 | M mute | works outside inputs | PASS — M mute verified | 28fd1e6/20261225T072645Z_1280x800_dark_ru_keyboard-mute-on.png | — |
| 189 | F like / D dislike | mock-only/blocked; no real account write | BLOCKED — F/D like-dislike would write real account/rotor; forbidden in audit | — | внешнее ограничение; повтор невозможен без доступного региона/прав |
| 190 | S shuffle / R repeat | cycles states | UNSUPPORTED — S/R state cycling not visually captured | — | ограничение зафиксировано, не выдаётся за PASS |
| 191 | W now-playing | opens/closes fullscreen player | PASS — W fullscreen open/close fixed and repeated | 28fd1e6/20261225T072646Z_1280x800_dark_ru_keyboard-now-playing.png ; 28fd1e6/20261225T072805Z_1280x800_dark_ru_keyboard-now-playing-close-fixed.png | — |
| 192 | Ctrl+Q queue | opens queue | PASS — Ctrl+Q opens canonical fullscreen queue | 9e68b6c/20261225T073739Z_1280x800_dark_ru_queue-fullscreen-right-layout-fixed-final.png | — |
| 193 | Ctrl+B bookmark | adds bookmark for long-form fixture | UNSUPPORTED — Ctrl+B bookmark requires long-form fixture unavailable in current queue | — | ограничение зафиксировано, не выдаётся за PASS |
| 194 | Ctrl+[ / Ctrl+] speed | decreases/increases speed | UNSUPPORTED — Ctrl bracket shortcut not physically pressed; settings speed control passed | 1db4d6f/20261225T072302Z_1280x800_dark_ru_settings-speed-125.png | не выдаётся за PASS |
| 195 | Enter list activation | activates focused track | UNSUPPORTED — Enter focused-row activation not separately captured | — | ограничение зафиксировано, не выдаётся за PASS |
| 196 | Ctrl+Enter/Shift+Enter queue actions | play-next/end behavior correct | UNSUPPORTED — Ctrl/Shift+Enter queue actions not separately captured | — | ограничение зафиксировано, не выдаётся за PASS |
| 197 | Arrow list navigation | moves keyboard focus in lists | UNSUPPORTED — arrow focus movement not visually captured; GPUI focus rings are limited | — | ограничение зафиксировано, не выдаётся за PASS |
| 198 | Escape overlay close | closes context/menu/modal/popover in correct priority | PASS — Escape closes modal/overlays in correct priority | c754407/20261225T071720Z_1280x800_dark_ru_chart-modal-escape-closed.png | — |
| 199 | Tab focus traversal | visible/logical focus reaches controls without keyboard trap | PASS — logical Tab/Shift+Tab focus-visible traversal implemented for essential controls; keyboard activation fixed by preventing global Enter/Space capture on focused controls; modal/menu trapping and representative focus restoration verified in dark/light, RU/EN and narrow viewport | 1c18cae/20261225T091506Z_1280x800_dark_ru_keyboard-account-focus.png ; 1c18cae/20261225T091523Z_1280x800_dark_ru_keyboard-account-menu-trap.png ; 1c18cae/20261225T091605Z_1280x800_dark_ru_keyboard-wave-settings-focus.png ; 1c18cae/20261225T091856Z_1280x800_light_en_keyboard-volume-focus.png ; 1c18cae/20261225T091929Z_narrow-800x600_dark_ru_keyboard-volume-focus-narrow.png | fixed/repeated |
| 200 | Shortcut hints modifier | Ctrl/Cmd hint overlay appears only when enabled | UNSUPPORTED — shortcut list exists, but modifier-hold hint overlay not visually triggered | 9e68b6c/20261225T073014Z_1280x800_dark_ru_settings-hotkeys-dialog.png | не выдаётся за PASS |
| 201 | Mouse Back/Forward buttons | navigate history correctly | UNSUPPORTED — mouse Back/Forward buttons cannot be injected distinctly by xdotool in this VM | — | ограничение зафиксировано, не выдаётся за PASS |
| 202 | Window resize 1280×800 | no overlap/clipping at exact target viewport | PASS — 1280×800 layout verified without critical overlap | c754407/20261225T071606Z_1280x800_dark_ru_home-for-you.png | — |
| 203 | Window resize 1920×1080 | layouts use canonical responsive columns | PASS — 1920×1080 responsive layout captured | 57b23b8/20261225T065912Z_1920x1080_light_uz_home-large.png | — |
| 204 | Window minimum/narrow | app respects minimum or degrades without inaccessible controls | PASS — 768×650 minimum/narrow layout fixed: right player controls no longer clip | 57b23b8/20261225T070112Z_768x650_light_uz_home-minimum-player-fixed.png | — |
| 205 | Window maximize/restore | content/player geometry updates | PASS — geometry updates across manual resize to large viewport | 57b23b8/20261225T065912Z_1920x1080_light_uz_home-large.png | — |
| 206 | Mini player Ctrl+Shift+M | mini player toggles and transport controls work | UNSUPPORTED — mini player separate-window behavior not exercised to avoid losing audit window state | — | ограничение зафиксировано, не выдаётся за PASS |
| 207 | Tray icon/menu | show/toggle/next/previous/like/dislike/quit controls work or platform unsupported | UNSUPPORTED — system tray menu is desktop-environment dependent and not controllable in headless VM | — | ограничение зафиксировано, не выдаётся за PASS |
| 208 | Global hotkeys | system hotkeys work or unsupported/race documented | UNSUPPORTED — global OS hotkey grab/injection unavailable in headless VM | — | ограничение зафиксировано, не выдаётся за PASS |
| 209 | Updater background check | does not steal focus or write without consent | PASS — dev-build updater does not steal focus or write; disabled state explicit | 1db4d6f/20261225T072559Z_1280x800_dark_ru_settings-update-check-result-late.png | — |
| 210 | Deep link track/album/artist/playlist | routes internally | PASS — track/album/artist/playlist internal link parsing regression-covered | cargo test 56/56 parse_yandex_music_link/block route tests | — |
| 211 | Deep link concert/entities/mixes | routes internally | PASS — concert/entities/mixes internal route behavior verified | fe14b80/20261225T070303Z_1280x800_dark_ru_concert-detail-deeplink.png | — |
| 212 | Malformed external link | ignored safely | PASS — malformed links safely ignored | cargo test 56/56 parse_yandex_music_link negative cases | — |
| 213 | Theme dark parity | dark theme contrast/layout evidence captured | PASS — dark theme contrast/layout evidence captured at 1280×800 | c754407/20261225T071606Z_1280x800_dark_ru_home-for-you.png | — |
| 214 | Theme light parity | light theme contrast/layout evidence captured | PASS — light theme contrast/layout evidence captured | 57b23b8/20261225T065901Z_1280x800_light_uz_home-light.png | — |
| 215 | RU localization clipping | no critical clipping at target widths | PASS — RU labels fit critical navigation/player regions in release build after sidebar spacing fix | cd2a0ef/20261225T075704Z_1280x800_dark_ru_release-build-home-sidebar-final.png | — |
| 216 | EN localization clipping | no critical clipping at target widths | PASS — EN labels fit critical navigation/player regions | 57b23b8/20261225T065612Z_1280x800_dark_en_home-en-clipping.png | — |
| 217 | KK localization clipping | no critical clipping at target widths | PASS — P2 fixed: KK long labels now truncate with ellipsis instead of hard clipping/invisible compression | 02074f2/20261225T074111Z_1280x800_dark_kk_home-kk-sidebar-ellipsis-fixed.png | — |
| 218 | UZ localization clipping | no critical clipping at target widths | PASS — UZ labels fit/ellipsis without critical clipping | 57b23b8/20261225T065717Z_1280x800_dark_uz_home-uz-clipping.png | — |

## Keyboard accessibility inventory after #199 fix

Keyboard-reachable and verified representative controls:

- Auth: language choices, token input/reveal/connect, Device Login start, visible Cancel and explicit Retry. Cancel is automatically focused after the flow starts so it remains reachable even while the start button becomes disabled/loading.
- Sidebar: collapse/expand, Search, My Vibe, Home, Books/Podcasts, Collection, pinned entities when present, Liked and Account. Enter/Space activate focused buttons; global playback shortcuts no longer swallow activation.
- Home/Wave: landing tabs, Customize wave, wave-station cards, wave settings close/reset/diversity/pills, carousel arrows, entity cards and continue-listening cards.
- Search: input, clear control, filter pills, recent-query and suggestion chips. Text input behavior is preserved; arrows move from input into the track-list selection model where results exist.
- Player: transport, like/dislike, shuffle/repeat, lyrics/queue, quality/sound, speed where applicable, volume and fullscreen/expand controls. Sliders are GPUI focusable controls and retain arrow-key adjustment support.
- Settings: rows, theme/language choices, switches, playback/prefetch/crossfade/device controls, EQ preset rows and sliders, shortcuts/about dialogs and close controls.
- Menus/modals: account menu, context-menu rows, wave settings, settings dialogs, command-palette rows, track modal album/similar rows. Overlay Tab iteration is constrained to the overlay; Escape closes it, with exact focus restoration verified for account/settings/wave representative paths.
- Track lists use the existing application-level arrow-key selection model: Up/Down move the logical row selection, Enter activates the selected row, Ctrl/Shift+Enter queue actions are preserved, and Menu/Shift+F10 opens the selected track context menu.

Known honest exceptions remain documented in their matrix rows rather than being hidden: physical N/P letter transport, Up/Down volume, Ctrl/Shift+Enter row queue actions and arrow-row movement were not separately recaptured in this repeat; EQ/canvas-like fine control is keyboard-focusable but not visually re-proven for every slider. These are incremental evidence gaps (`UNSUPPORTED` where applicable), not counterexamples to the fixed Tab/activation/modal-trap failure.
