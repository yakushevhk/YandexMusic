# Route/action matrix — Blood Yandex Music (app 54433f1+, verified 2026-12-30)

Evidence: `docs/evidence/ux-complete-20261230/` (36 native captures, both themes, 320–1440),
220-check interaction audit (218 PASS / 0 FAIL / 1 BLOCKED / 1 PARTIAL) on exact-hash binary.

## Routes

| route | how reached | status | evidence |
|---|---|---|---|
| Home (Для вас и Тренды) | nav, hotkey 3 | ✅ flat compact hero, tabs | d1280-home |
| Wave (Моя волна) | nav, hotkey 2 | ✅ flame scene + customize dialog | d1280-wave |
| Search empty | nav, hotkey 1 | ✅ placeholder + hints | d1280-search-empty |
| Search results | type ≥2 chars | ✅ virtualized, filter chips | d1280-search-results |
| Search no-results | query w/o match | ✅ honest empty state | d1280-search-noresults |
| Search error | query `error`/`401`/`offline`… | ✅ deterministic error + retry | audit rows |
| Library overview | nav, hotkey 4 | ✅ | d1280-library |
| Library tracks (10k+) | tracks tab | ✅ true virtual scrolling | d1280-tracks |
| Playlist detail | sidebar pin click | ✅ | audit |
| Album detail | pin/search | ✅ | d1280-album-detail |
| Artist detail | pin/search | ✅ | audit |
| Liked (Мне нравится) | sidebar pin | ✅ | d1280-liked |
| Queue | player queue btn | ✅ jump/remove/clear | d1280-queue |
| NowPlaying/mini-player | track info click | ✅ | audit |
| Settings | hotkey 5 / player sliders btn | ✅ honest labels (DSP/DSP-free) | d1280-settings |
| Auth dialog | sidebar account row | ✅ live-first, mock labeled | d1280-account |
| Non-music (Книги) | nav | ✅ | audit |
| Chart/Stations | hotkey | ✅ fixture pages | audit |

## Keyboard

hotkeys 1-5 pages, Ctrl+K palette, Esc closes overlays, Tab focus visible (d1280-focus),
arrows in virtual lists move selected index, Enter plays. Back navigation: page stack
(`push_page`/back) verified in audit rows.

## Gap map — honest

| gap | status | why |
|---|---|---|
| Lyrics | BLOCKED | fixture `lyricsAvailable=false` by design; protected lyrics not fetched |
| Link import (music.yandex.ru URLs) | PARTIAL | suggestions exercised; full resolution beyond fixture scope |
| DSP/equalizer | NOT IMPLEMENTED | labeled honestly in settings («DSP не реализован») |
| Gapless crossfade | NOT IMPLEMENTED | labeled («однопоточный аудиомост»); sequential gapless strict PASS |
| Screen reader (AT-SPI) | BLOCKED toolkit | `UI_LINUX_A11Y_ENABLED=0` in Linux host; enabling is toolkit work |
| Live music catalog/streaming | BY DESIGN ABSENT | no official public API; unofficial endpoints forbidden |

## Known cosmetic issues (open)

- legal footer dense at 320px (readable, not clipped since compact hero)
- cover art is generative placeholder (synthetic by design, not pretend-real)
