# 04 · Official Yandex Music Desktop 5.133.2 — UI/UX and feature inventory, with Blood parity matrix

Scope: screens/routes, navigation, player chrome, overlays, settings, context menus, shortcuts, pointer/scroll/drag behaviours, modals/toasts, and route-by-route feature checklist for the official desktop client, compared against the native Blood client in `blood/`.

Official tree inspected (read-only): `/private/var/folders/6q/sq7s6vv508v1cf1wrg2n7bpr0000gn/T/opencode/ym-official/extracted-5.133.2`.
Blood tree inspected: `/Users/yakushev/Documents/GitHub/YandexMusic/blood/` (`app/app.blood`, `app/screens.blood`, `app/draw.blood`, `app/model.blood`, `app/net.blood`, `app/canvas.blood`, `app/audio.blood`, `app/theme.blood`).
No Blood source was modified. Temp analysis artifacts live under `.../ym-official/rea-work/ui/`:
`all_strings.txt` (1,103 localized keys), `locale_ru.json` (decoded Russian message catalog from chunk `6400`), `route_keys.txt`, `chunk_keys.txt`, `rea-ui-evidence.json` (242 MB selected-source analysis), `rea-ui-small.json` (123 MB focused analysis).

Sibling reports in this directory: [`01-shell-os-auth.md`](01-shell-os-auth.md) (Electron main/preload, OS lifecycle/auth/IPC) and [`05-design-assets-vibe.md`](05-design-assets-vibe.md) (design tokens/assets/Vibe visuals). This report covers the renderer UI and product feature surface; where the renderer overlaps the shell, the shell report remains authoritative for native process details.

## 0. Evidence ledger (REA)

| Evidence | Meaning |
|---|---|
| `ev_721e1e6f734fcac2a7c1e58b9131273d2a92aeceb5b2f95edb5cda3a2f9d6de0` | REA `analyze-javascript-application` of extracted directory with `package.json`, `index.js`, `preload.js` selected (`rea-main.json`). |
| `ev_2ab9dd1a8421a38aa13c68299966ff3f547da83eae804e16c3f4925d771aace2` | REA summary view of the above (`rea-work/ui/main-summary.json`). |
| `ev_035f67b859d3fb745680846d075532fa21e63a33c4c5598920f67e0f25a72ace` | REA `analyze-javascript-application` selected 10 UI sources: `index.js`, `preload.js`, `settings/page`, `467` (track context menu), `7006` (quality/equalizer/Vibe settings), `430` (navbar/player bar), `app/(product)/layout` (shortcuts/runtime), `3315` (playlist page), `6076` (queue/fullscreen/paywall/track modal), `4292` (MainPage/Vibe) — bundle `rea-work/ui/rea-ui-evidence.json`. |
| `ev_5538b32a061316333b3f193fd957aeff609338c034736fd6a6eb4056320a5adc` | REA summary view projection for the above (`rea-work/ui/rea-ui-summary.json`). |
| `ev_337cf2302b2fc9e5d9bef1ffcbaec3103da0173058ab87806ccad4d56a66e91c` | Focused REA analysis of `index.js`, `preload.js`, `settings/page`, `467`, `7006` (`rea-work/ui/rea-ui-small.json`). |
| `ev_a7e0b16d1bf5527698fa1fde7981383b547fb938a0c438d487c239fce8367c7a`, `ev_dd58edb9a6bde02f8624ef25d55c6d9a2f8a603dfa3705feaa6f7e8b36d29012` | Main/preload analysis + summary referenced by `01-shell-os-auth.md`. |

REA's semantic coverage is explicitly **partial** (webpack bootstrap is not executed and dynamic expressions remain unknown); all behavioural statements below were verified by reading the extracted JS/CSS and the locale catalog. REA projections of the large UI bundle could not be re-opened in a fresh process (`Insufficient heap headroom to authenticate the Evidence bundle`, even with `NODE_OPTIONS=--max-old-space-size=8192`); the embedded analyze summary in `rea-ui-summary.json` and direct source reads were used instead.

Key source shorthand used below:

- **R** = Russian locale bundle `app/_next/static/chunks/6400.3e749bcff4bb8687.js` (all `prefix.key = "…"` strings below come from decoded `locale_ru.json`). Other locale chunks: `8606` = en, `9002` = uz, `9687` = kk.
- **L** = shared app/runtime chunk `app/_next/static/chunks/app/(product)/layout-96e01d0e5659cf99.js` (stores the route table module `50348`, shortcuts, storage keys, player core, mediaSession).
- **430** = `app/_next/static/chunks/430-14f71b7548cd441b.js` (DefaultLayout, NavbarDesktop, pins, player bar, bar-below, auth/unauthorised bar, videos).
- **467** = `app/_next/static/chunks/467-df561d50723f9569.js` (track context menu, add-to-playlist submenu, queue menu, share/lyrics wiring).
- **6076** = `app/_next/static/chunks/6076.8384fd16d6a819e2.js` (queue overlay, fullscreen player, sync Lyrics, track/artist/album modals, paywall, family/multivibe modals, video/clip player, share iframe modal, wizard).
- **7006** = `app/_next/static/chunks/7006-f53916ac6dfeec09.js` (audio quality menu, equalizer, volume, repeat/shuffle toasts, Vibe settings restriction controls).
- **4292** = `app/_next/static/chunks/4292-fc3cf8ef6fab98b6.js` (MainPage, VibePage/VibeBlock, words cards, artist cards, wizard modal, Vibe context/menu).
- **3315** = `app/_next/static/chunks/3315-dd83b553e1266686.js` (playlist page, playlist context menu, add tracks submenu, drag/drop, UGC upload).
- **7010** = `app/_next/static/chunks/7010-b7a3532d927e16a4.js` (album/non-music page, album track list, related blocks).
- **5772** = `app/_next/static/chunks/5772-9043f08b8a171013.js` (artist page blocks, collection pages, concerts/cards, mixes grid).
- **SettingsPage** = `app/_next/static/chunks/app/(product)/(app)/settings/page-d15ba15449cd4ca1.js`.
- Minified chunk files have no newlines; references are by chunk name and byte offset/module id/data-test-id/class name.

---

## 1. High-level UI architecture

### 1.1 Renderer = static Next.js SPA inside Electron

- The extracted `app/` is a static Next.js export (HTML files + RSC `.txt` payloads + `_next/static` chunks). Every route HTML file has the same shell title `Яндекс Музыка — собираем музыку для вас`; `oauth.html`/`unavailable.html` title `Яндекс Музыка` (verified across all 31 top-level HTML files). Route HTML is only a loading shell; UI is client-rendered from JS chunks.
- Renderer is served on `music-application://desktop`; navigation is client-side; `DefaultLayout` (`430`) wraps the product routes with `NavbarDesktop` + content pane + `playerBar` + optional `barBelow` + `DefaultLayout` footers and modals.
- `body`/theme classes are `ym-dark-theme` / `ym-light-theme` (`7161` module `6900`).
- Layout mode is decided client-side: `desktop` class on `<html>` plus `setLayout(window.innerWidth < 768 ? Mobile : Desktop)` (`L`, module `69477`/layout effect; breakpoint enum `Mobile=768`, `Desktop=1440` in SettingsPage chunk module `32353`). Desktop app sets `minWidth: 768`, `minHeight: 650` in native window (`index.js:1406+`) so the desktop layout is always active in a normal window, but individual components still consult `isMobile`/`isLandscape` from the shared settings store.

### 1.2 Localization and theme

- Renderer locale catalog contains **1,103 message ids** for Russian (`6400`), English (`8606`), Uzbek (`9002`), Kazakh (`9687`). The app is exported with `lang="ru"` but the renderer loads/uses the saved account/ui language (`SavedUserLanguage`, profile menu language switcher).
- Native Electron menus/tray translations are separately embedded in `index.js` for `ru`, `en`, `kk`, `uz` with `systemDefaultLanguage: "en"` and supported languages `["ru","en","kk","uz"]` picked from OS preferred languages (`index.js:30`, `786–810`, `TRNA...` block). Language is **not** in the Settings page; it is exposed via the profile widget (`User` component's `availableLanguages`/`onLocaleChange`) and sent to main via `desktop:application:ready` to localize release notes/native chrome.
- Theme is **not** a Settings-page row either. It is read from storage key `theme` (with expiry 180 via storage wrapper; `7006` module `61435`), defaults to OS `prefers-color-scheme` (`ThemeProvider` in `7161` module `22110`; `preload.js` `getSystemTheme()`), and is changeable from the profile/account widget (`theme` / `onThemeChange` props passed to `s.User`) and system preference when no explicit value is stored. Changing theme calls `musicDesktop.app.setTheme("dark"|"light")` (preload) so main sets window background `#000000`/`#FFFFFF` (`index.js:2434-2441`).

### 1.3 Route catalog (authoritative list from code)

`L`/module `50348` (also present in route chunks such as `3317`, `430`, `myvibe/page`) defines the exact path map and regex patterns. The app directory mirrors these as HTML/file routes:

```
/                                      /404
/album/[albumId]                       /album/[albumId]/track/[trackId]
/track/[trackId]                       /seo/track/[trackId]
/seo/album/[albumId]/track/[trackId]
/artist/[artistId]                     /artist/[artistId]/albums
/artist/[artistId]/compilations        /artist/[artistId]/concerts
/artist/[artistId]/discography         /artist/[artistId]/familiar
/artist/[artistId]/similar             /artist/[artistId]/tracks
/artist/[artistId]/videos
/playlist/[playlistId]                 /playlists/[playlistUuid]
/chart                                 /chart/podcasts
/chart/podcasts/category/[categoryId]
/collection
/collection/albums                     /collection/artists
/collection/clips                      /collection/dislikes
/collection/kids                       /collection/kids/albums
/collection/kids/playlists             /collection/kids/tracks
/collection/multivibes                 /collection/non-music
/collection/non-music/liked            /collection/playlists
/collection/playlists/created          /collection/playlists/liked
/collection/shelf                      /collection/shelf/liked
/collection/shelf/new-episodes         /collection/shelf/recently-played
/collection/vibes
/concert/[concertId]                   /concerts
/concerts/details/[type]/[id]
/entities/[blockType]/[blockId]
/genre/[metatagId]                     /genre/[metatagId]/albums
/genre/[metatagId]/artists             /genre/[metatagId]/playlists
/tag/[tagId]
/label/[labelId]                       /label/[labelId]/albums
/label/[labelId]/artists
/kids                                  /kids/category/[categoryId]
/kids/editorial/album/[id]             /kids/editorial/playlist/[id]
/non-music                             /non-music/category/[id]
/non-music/category/[id]/albums        /non-music/editorial/album/[id]
/non-music/editorial/playlist/[categoryId]
/landing/[skeleton]                    /landing-promo-preview
/promolanding/album/[albumId]
/mixes                                 /mixes/[navigationId]
/music-history                         /muzmarket
/multivibe                             /multivibe/[roomId]
/myvibe/[shareId]
/mymusic/favorite_tracks               /mymusic/downloads/tracks  (also present in app/ and route-map constant)
/pay                                   /plus
/post/[promoId]
/search                                /search/history
/settings                              /login-status
/slides/artist/[artistId]              /slides/kids
/slides/podcast/[podcastId]            /slides/special/[campaignId]
/slides/user
/users                                 /users/[userId]/playlists/[kind]
/video                                 /webview
/oauth                                 /unavailable (error layout)
```

Route files under `app/` also include `/landing`, `/playlist`, `/playlists`, `/concert`, `/concerts/details`, `/label`, `/artist/*`, `/collection/*`, `/non-music/*`, `/kids/*`, `/chart/podcasts`, `/search/history`, `/myvibe`, `/music-history`, `/mixes`, `/users/playlists`, `/mymusic/downloads/tracks`, `/slides/*`, `/webview`, `/oauth`, `/unavailable`, `/not-found`, per-route `not-found` boundaries and error layouts.

Several parameterized page modules read ids from **search params** rather than the path segment and call `notFound()`/`redirect()` if missing or invalid: `/album` reads `albumId`; `/album/track` reads `albumId` + `trackId`; `/playlists` validates `playlistUuid` (UUID or `xx.<uuid>`); `/users/playlists` reads `userId` + `kind`; `/myvibe` reads `shareId`; `/label` reads label id from param/query; `/slides/*` read `artistId`/`podcastId`/`campaignId` from query; route modules enforce UUID/regex validation (`playlists/page` chunk).

### 1.4 Feature-flag-driven UI

Almost every route/entry has experiment gates (`WebNextDisableKids`, `WebNextDisableNonMusic`, `WebNextDisableCollection`, `WebNextDisableSearch`, `WebNextNewWaveTab`, `WebNextConcertsTab`, `WebNextDisableConcertsTab`, `WebNextCrossMediaPlayer`, `WebNextAIContentReductionSetting`, `WebNextChildContentRestrictions`, `WebNextPaywallCrackdown*`, `WebNextWizard3`, `WebNextWaveForTwo`, `WebNextUnstableMusicScreen`, etc., full enum in `540`/`403` etc.). The shipped binary contains all code paths; the server experiment values decide visibility. In parity work, implement the canonical screen with the default-on desktop experience and keep optional experimental surfaces (concerts, Plus marketplace, muzmarket, Q2V/Lumen, multivibe, hidden kids) as data-gated features rather than hard-coded removal.

---

## 2. Navigation, sidebar, history and account chrome

### 2.1 Sidebar (`430`, NavbarDesktop)

Structure top→bottom:

1. **Logo** — Yandex Music burst/wordmark, links to `/` (`NavbarDesktop_logoLink`). On collapsed rail only the mark remains.
2. **Collapse/expand control** — button with `aria-label` `sidebar.collapse` = `"Свернуть сайдбар"` / `sidebar.uncollapse` = `"Развернуть сайдбар"`, persisted key `navbarCollapsed`; auto-collapse heuristic applies at narrower widths unless explicitly pinned (`NavbarDesktop_useCollapsed` effect checks `NavbarCollapsed` stored value).
3. **Main navigation** (conditional, in this order; `430` module `ia`/`l` icon map):
   - `Search` → `/search`, label `navigation.search` = `"Поиск"`, icon `search`/`search_selected`; hidden only if `WebNextDisableSearch`.
   - `Home` → `/`, title is `navigation.page-my-vibe` = `"Моя волна"` when `WebNextNewWaveTab` experiment is `on`/`on1`, else `navigation.page-main` = `"Главная"`; icon `home` or new `navigationMyVibe`/`navigationMyVibeNDA`; analytics target `WaveLandingScreen` vs `MainScreen`.
   - `For you and trends` → `/landing/:skeleton` (skeleton `MAIN`/`MAIN_NOLOGIN`), label `navigation.page-for-you-and-trends` = `"Для вас и Тренды"`; only when new wave tab is enabled.
   - `Concerts` → `/concerts`, label `entity-names.concerts` = `"Концерты"`, icon ticket (or experimental ticket art), requires `WebNextConcertsTab=on` and not `WebNextDisableConcertsTab` and `hasPlus`/authorized as coded (`i.hasPlus` passed as `hasPlus`; in code `i && c.push` where `i=hasPlus` - actually condition line checks `&& i` for hasPlus).
   - `Non-music` → `/non-music`, label `entity-names.podcasts-and-books` = `"Подкасты и книги"`, icon `non_music`; hidden by `WebNextDisableNonMusic`.
   - `Kids` → `/kids`, label `kids.for-kids` = `"Детям"`, icon `kids`; shown only when experiment enabled AND `settings.isChildModeEnabled` (the "Показывать раздел «Детям»" toggle in Settings).
   - `Collection` → `/collection` (available paths also include `/mymusic`), label `navigation.page-collection` = `"Коллекция"`; requires authorized; hidden if `WebNextDisableCollection` or if freemium collection-lock experiment; if locked, clicking opens collection freemium paywall (`V`/`X` logic in `430`).
   - `Plus` → `/plus`, label `navigation.page-plus` = `"Ваш Плюс"`, icon plus; requires authorized + hasPlus + `WebNextPlusOptionsMarketplace=on` + web app/non-mobile + not disabled.
   - `Muzmarket` → `/muzmarket`, label `navigation.page-muzmarket` = `"Музмаркет"`; only when `WebNextMarketLanding=on`, `tld === "ru"`, authorized, non-mobile, not offline.
   - Navigation item geometry/classes: `NavbarDesktop_navigationItem`, `NavbarDesktop_navigationGroup`, `data-test-id` enum `navbar`; tooltip + animated label when collapsed (`NavbarDesktop_title_animate`, `navbar.collapse` etc.).
   - Offline mode disables navigation except Collection (and Settings/back); `isEnabled = !isOfflineMode`.
4. **Pinned list** (`PinsList`, `data-test-id` `navbar.PIN_LIST`, `aria-label navigation.pins-list` = `"Закрепленное"`): vertical list of user pins of type `ALBUM_ITEM`, `ARTIST_ITEM`, `PLAYLIST_ITEM`, `WAVE_ITEM` (my wave/multivibe), with cover, title, subtitle, animated entry/exit, right-click/`⋯` context menu, tooltips, goes scrollable when `>=3` pins (`PinsList_root_withScroll`). Pins come from server `pinsCollection` and pin/unpin context items.
5. **Bottom profile widget** (`NavbarDesktopUserWidget`, outside scroll region):
   - authorized: avatar + name/login + Plus badge/link (`sidebar.plus-badge` = `"Плюс"`), clicking avatar opens Yandex account `User` dialog with menu items: Settings (`settings`), Report bug (when `WebNextShowReportBug` and `window.Ya.Bug`), Logout / Logout from all (`LOGOUT_MASTER`), account/user item, plus language list (`availableLanguages`, `language`, `setLanguage`) and theme selector (`theme`, `onThemeChange`). `onMenuItemClick` clears local `ymUid`/`isServiceWorkerCacheEnabled` on logout and navigates to `/settings` for settings. A `plusLink` opens `https://plus.yandex.<tld>/` in a new tab.
   - unauthorized: default avatar + `"Войти"` tooltip (`authorization.enter-tooltip`); clicking shows `NavbarDesktopUnauthorizedBar` with title `authorization.enter-title` = `"Войдите в аккаунт"`, subtitle `authorization.enter-subtitle` = `"Чтобы слушать музыку и подкасты без ограничений"`, and a primary login button (`authorization.enter-button` `"Войти"` / `start-button` `"Начать"`; login opens Passport flow or `/oauth`).
6. **Supplemental bars in sidebar/content** (`430`):
   - `NavbarDesktopAnimatedPlusBar` / `NavbarDesktopPlusBar`: Plus promo `plusbar.title` `"Музыка начинается с мультиподписки Яндекс Плюс"`, `plusbar.text`, button `plusbar.subscription-activation` `"Активация мультиподписки"`; minimized variant uses `plusbar.subscription-activation` aria; opens paywall modal/buy subscription purchase flow.
   - `NavbarDesktopAnimatedDownloadBar(Enlarged/Minimized)` and `sidebar.download-app*` = `"Скачать приложение"` / `"Музыка на {span}"`, `sidebar.download-macos` = `"Скачать приложение для MacOS"`, `sidebar.download-windows` = `"Скачать приложение для Windows"`; can be hidden (`navbarDownloadBarIsHidden`).
   - `NavbarDesktopAnimatedBar` / `BarBelow`: dismissible info bars (`bar-below.recommendations-unavailable` `"Рекомендации пока на паузе — включайте {collection} или подборки от редакции"`), ad disclosure (`ads.about-advertiser`, `ads.ad`, `ads.learn-more`, `ads.close-ad`), `bar-below.section-name` etc.
   - `NavbarDesktopUnauthorizedBar` markup and `snegir.*` fallback text for internal test environments (`snegir.main-text`, `snegir.auth-button-text`, `snegir.redirect-button-text`).
7. **Global top/bottom chrome**:
   - `DefaultLayout` includes `Content` + optional `adBanner`/`sideBanner`, `CompositePlayerBar`, footer (`Footer` links `footer.links-*`, `footer.disclaimer-content`, `footer.explicit-content`, `footer.yandex-music`, `footer.yandex-project`).
   - Content scrolling uses `VirtualScroll`/sticky headers; page headers show back/forward controls when `canBack`/`canForward`.

### 2.2 Navigation history and breadcrumbs

- Custom router context in `L` (module `~40186` area; `NavigationHistoryProvider`): pushes/replaces history state, tracks `canBack`, `canForward`, `moveBack`, `moveForward`; persists route/session history under key `sessionHistoryState`; `NavigationControls` component (`430` module `16689`, `3317` `CommonHeader`) renders round arrow-left/right buttons with `aria-label`s `navigation.go-back` = `"Вернуться назад"`, `navigation.go-forward` = `"Вернуться вперед"`, disabled when not possible, `data-test-id` `NAVIGATION_BACKWARD_BUTTON`/`NAVIGATION_FORWARD_BUTTON`/`NAVIGATION_CONTROLS`. Detail/landing/subpages render them in headers (`withBackwardControl`, `withForwardControl` props); on scroll they can collapse into sticky headers.
- Back/forward uses debounced (200 ms) history moves and supports `withBackwardFallback` (e.g. errors fall back to `/`). Escape does not globally navigate back (unless a modal/shortcut group handles `CLOSE`).
- Landing page header shows back only when `!E(skeleton)` and `canBack`; sticky header threshold 134 px (`landing/page`).
- Collection overview/headers use sticky header with `NavigationControls`; Collection subpages have `CollectionPageHeader` with back arrow and title.
- Deep links: native `yandexmusic://<path>` normalized to internal `/<path>` and sent to renderer via `desktop:navigation:open-deeplink`; single-instance startup restores/focuses window; renderer listens and navigates. (Detailed policy in `01-shell-os-auth.md`.) Renderer `u` route helper turns route patterns/query params into hrefs and handles external links (opens system browser via `window.open` for external URLs; internal uses router push).

### 2.3 Sidebar footer / player separation

- `CommonLayout.root` contains `desktopNavbarContainer` and content; `playerBar` sits in `CommonLayout_playerBar` below content, spanning from sidebar right edge to window edge (see `05-design-assets-vibe.md` for exact geometry/tokens). `compositePlayerBar` attaches above player bar (queue/lyrics? mini-player), `CommonLayout_root_withAxeBanner` and `withSideBanner` handle branded/ad slots.

---

## 3. Player bar, fullscreen player and overlays

### 3.1 Bottom player bar (`430`, `PlayerBarDesktopWithBackgroundProgressBar`, `7006`)

`data-test-id` `player.PLAYERBAR_DESKTOP` (`aria-labelledby` hidden h3 `a11y-regions.player` = `"Плеер"`).

Controls, left→right:

- **Cover** (`PLAYERBAR_DESKTOP_COVER_CONTAINER`, 100 px source `coverUri` 100): hover/focus shows fullscreen button with tooltip `player-actions.fullscreen` = `"На весь экран"` and accessible label `player-actions.fullscreen-button` = `"Плеер на весь экран"`; clicking opens fullscreen player overlay. Clicking metadata/cover area also can trigger fullscreen when available (track not generative/not ad).
- **Info / description**: title + artist links (artist link opens artist; title / track link opens track modal or track page depending context; podcast/audiobook variants show `PodcastMeta`/`AudiobookMeta` with date/name/explicit). Context menu `⋯` (`PLAYERBAR_DESKTOP_CONTEXT_MENU_BUTTON`, double-click area) opens track context menu. Explicit mark (`data-test-id` `EXPLICIT_MARK_ICON`, `aria-label` `extra-explicit.explicit-mark` `"Контент не подходит для детей"`).
- **Sonata controls**: shuffle button (`SHUFFLE_BUTTON`, order can reverse for left-handed? class `sonata_withReversedControls`), optional rewind-back-15s (`player-actions.rewind-backwards` `"Назад на 15 секунд"`), previous (`player-actions.previous-track` `"Предыдущая песня"`), large yellow play/pause circle (`isPlaying` state, loading spinner), next (`player-actions.next-track` `"Следующая песня"`), optional rewind-forward-30s (`player-actions.rewind-forward` `"Вперед на 30 секунд"`), repeat button (cycle none/context/one with tooltip `player-actions.repeat` `"Повтор"`, `repeat-context` `"Повтор списка воспроизведения"`, `repeat-one` `"Повтор трека"`; icons `repeat`/`repeat_one`/`repeat_infinity` for soundscape). Rewind buttons appear for podcasts/audiobooks/videos (`canRewind` in sonata props).
- **Like / dislike**: like heart (`interface-actions.like` `"Нравится"`), dislike thumb (`interface-actions.do-not-like` `"Не нравится"`), disabled when no track/ad/UGC/anonymous; state synced from `entityMeta.isLiked`/`isDisliked`; toggling issues API and updates toasts/state.
- **Right-side meta** (when track & not generative/ad): optional **lyrics** button `PLAYERBAR_DESKTOP_SYNC_LYRICS_BUTTON` — `aria-label` built from `interface-actions.open-sync-lyrics` `"Включить текстомузыку"` + `warning-messages.can-break-accessibility` `"Может нарушить доступность"`; hidden for non-music (`isNonMusic`); requires `isSyncLyricsAvailableWithOfflineFeature`; opens/closes sync-lyrics mode (plus, non-authorized gated popover). **Queue** button `PLAYERBAR_DESKTOP_PLAY_QUEUE_BUTTON` `aria-label play-queue.title` `"Очередь воспроизведения"` toggles queue overlay. **Sound settings** gear button opens quality settings popover (`7006` module `58292` / `24437`): title `player-actions.audio-quality` `"Настройки звука"`, three quality options with title + description and checkmark for selected:
  - `player-actions.audio-quality-maximum` `"Превосходное"` / `...-maximum-description` `"Музыка в lossless и других высококачественных форматах для быстрого интернета и хорошей акустики"`; type `high_quality`;
  - `player-actions.audio-quality-optimal` `"Оптимальное"` / description `"Сбалансированный звук для большинства устройств"`; type `balanced`;
  - `player-actions.audio-quality-economical` `"Экономичное"` / description `"Стабильное звучание при медленном интернете"`; type `efficient`.
  Non-Plus users see lock/paywall popover on options (except current? code wraps non-Plus options with paywall popover) and unauthorized mobile gating; selection updates `sonataState.quality`, storage `ymPlayerQuality` (expires 365), emits analytics `AppSettingsProperty.SoundQuality`, shows toast `notifications-info.quality-changed` `"Включено {quality} качество звука"` with "Изменить" action button that reopens quality menu (`interface-actions.change` `"Изменить"`). Header close button `interface-actions.close-quality-settings` `"Закрыть меню настройки звука"`. The popover footer may show inline Equalizer toggle (`equalizer.title`).
  - Quality setting lives **in player bar**, not in Settings page. The player bar can also show notification/quality-change toast with `settings` icon.
- **Volume** (`7006` module `86200`): vertical slider (desktop) + button; icon `volume` or `volumeOff`; button `aria-label` `player-actions.volume-on` `"Включить звук"` when 0 else `player-actions.volume-off` `"Выключить звук"`; slider `aria-label player-actions.volume-control` `"Управление громкостью"`, `data-test-id` `CHANGE_VOLUME_SLIDER`, `CHANGE_VOLUME_BUTTON`; `step .01`, `max 1`; mouse wheel ±0.01 per notch; clicking mute toggles between stored `ymPlayerVolume`/`ymPlayerPrevVolume`; value is exponent volume via `setExponentVolume`; hides on window blur/document hidden. No dedicated volume popover; it is an inline vertical popover attached to the speaker button on hover/focus.
- **Cast/device selector** translations exist (`player-actions.cast` `"Выбор устройства"`, `ynison.desktop-device-title` `"Приложение {platformName} ({hostname})"`) for Ynison; device selection surfaces connect to the active-playback/device system (not a regular settings row).
- **Progress**: full-height background progress wash (`PLAYERBAR_DESKTOP` background progress) + thin interactive timecode slider at bottom (`ChangeTimecode`). Hover/focus shows elapsed/duration labels in a floating popover (`ChangeTimecode_timecode`), `aria-valuetext` from `player-actions.timecode-control` `"Управление таймкодом"`; slider supports click/drag and deferred preview; `TimecodeGroup` renders start/end labels; fullscreen variant has larger layout; hidden completely for generative contexts.
- **Ad state**: if an audio ad/advert banner is active, info/cover and many actions are hidden; `Ads` controls/close ad and paywall upgrade notice appear.
- **Context menu track** on player bar: right `⋯` opens full track context menu (`467`), anchored to bottom.

### 3.2 Fullscreen player (`6076`, FullscreenPlayerDesktop / nX / nH / nJ)

- Fullscreen modal (`data-test-id` `FULLSCREEN_PLAYER_MODAL`) opened from player fullscreen button or by clicking cover/metadata when enabled (`player-actions.fullscreen-button`), closable by close arrow-down button (`FULLSCREEN_PLAYER_CLOSE_BUTTON`, arrowDown icon, `aria-label interface-actions.close` `"Закрыть"`), Escape (shortcut group `CLOSE`; `onOpenChange` disabled when another modal open), or when advert is shown (`useEffect` closes fullscreen player). If `video`/track modal/UGC edit modal open, overlay can't dismiss.
- Layout: large poster (`FULLSCREEN_PLAYER_POSTER_CONTENT`, 400px cover) with hover controls container (`FULLSCREEN_PLAYER_CONTROLS` hidden until mouse movement, auto-hide debounce 1500/300ms in desktop): queue button (`FULLSCREEN_PLAYER_QUEUE_BUTTON`), sonata controls, context menu `⋯` (`FULLSCREEN_PLAYER_CONTEXT_MENU_BUTTON`), sync-lyrics button if available, speed button for podcasts/audiobooks/videos (`player-actions.video-speed` `"Скорость"`, `interface-actions.speed` `"Скорость воспроизведения {speed}"` with values 1, 1.25, 1.5, 1.75, 2), like button.
- Info panel: title/artist metadata with `VibePlayerbarMeta`-like transitions, explicit mark, main timecode slider (`ChangeTimecode` fullscreen with timecode tooltips), footer controls in split mode (fullscreen player / sync lyrics / queue split layouts); `FullscreenPlayerDesktop` uses split modes for queue and sync lyrics via animated additional content.
- Background uses track average color (`--player-average-color-background`); theme-aware.
- Fullscreen modes: `PLAY_QUEUE` overlay and `SYNC_LYRICS` overlay (see below); both can be toggled with buttons in the fullscreen player; `FULLSCREEN_PLAYER_MODAL` renders notification containers `FULLSCREEN_INFO` / `FULLSCREEN_ERROR`.
- Fullscreen video/clip player (`FullscreenVideoPlayerDesktop`, `fullscreenVideoPlayer` state) exists for clips/videos with own controls, clip card overlay, like, speed, volume, fullscreen; keyboard `CLOSE` etc. (`6076` around line/offset 196k–200k).
- Native media session: `L` sets `navigator.mediaSession` metadata (title, artist, album, artwork 40/50/80/100/200/300/400px) and position state; action handlers for `play`, `pause`, `stop`, `seekto`, `previoustrack`, `nexttrack` (only supported ones, try/catch guarded) and updates playbackState on playback status changes. OS media keys are thus handled via Media Session; no Electron `globalShortcut` registrations exist.

### 3.3 Queue overlay (`6076`, PlayQueue)

- Opened via player/fullscreen queue button (`showPlayQueue`), `data-test-id` `PLAY_QUEUE`. Fullscreen-mode queue (not a small dialog): full-height overlay/list with sticky "Сейчас играет" block and "Далее в очереди" block, `data-test-id`s `PLAY_QUEUE_NOW_PLAYING_BLOCK`, `PLAY_QUEUE_NOW_PLAYING_BLOCK_TITLE/SUBTITLE/MODE_TITLE`, `PLAY_QUEUE_BEFORE_PLAYING_BLOCK`, `PLAY_QUEUE_AFTER_PLAYING_BLOCK`, `PLAY_QUEUE_AFTER_PLAYING_BLOCK_TITLE`, `PLAY_QUEUE_VIBE_BLOCK`.
- Now-playing block: shows current track (`PLAY_QUEUE_NOW_PLAYING_BLOCK_TITLE` with link to current source context, subtitle from context `play-queue.now-playing-*` strings, mode title `play-queue.repeat-context` `"Включен повтор очереди"`, `play-queue.repeat-one` `"Включен трек"`, `play-queue.shuffle` `"В случайном порядке"`, or null); current track row. Context subtitle map includes source contexts: search `"Сейчас играет из поиска"`, downloads `"Сейчас играет из скаченных треков"`, history `"Сейчас играет из истории"`, history search `"Сейчас играет из история поиска"`, artist collection `"Сейчас играет из знакомое вам"`, artist popular `"Сейчас играет из популярных треков исполнителя"`, playlist `"Сейчас играет из плейлиста"`, album `"Сейчас играет из альбома"`, podcast `"Сейчас играет из подкаста"`, My Wave variants `"Сейчас играет Моя волна по артисту/альбому/плейлисту/подкасту/треку"`, Various `"Сейчас играет"`; links for artist/playlist/album/track source contexts.
- Next-in-queue: `play-queue.next-in` `"Далее в очереди"` sections; rows are virtualized (56px base, CSS variables `--track-height-px:56px`, now-playing title height 90px, next-in title 52px, transition 0.6s); drag-and-drop reorder via dnd-kit sortable when `isDragAndDropEnabled` (`WebNextPlayQueueDnD`), with drag handle/dots and live move animations; each row is a `CommonTrack` with `hideControls` as configured, `handleRemove` enabled, and isRemoveAvailable; an optional "vibe block" at end has cover/title/subtitle (`PLAY_QUEUE_VIBE_BLOCK`, `PLAY_QUEUE_VIBE_BLOCK_IMAGE/TITLE/VIBE_TITLE`) for "My Wave by artist/album/playlist" and clicking calls `moveForward` / continues wave (`play-queue.my-wave-by-*` labels). Queue overlay has no header title; current track row can be clicked to seek/switch context? Uses `CommonTrack`.
- Queue item row visual has `DragAndDropIcon` when reorder enabled; order/queue state live from sonata store; scroll auto-centers on now-playing on resize/open.
- Track context menu has `play-queue.delete-from-queue` `"Удалить из очереди"` in queue mode and `play-queue.play-next` `"Играть следующим"` / `play-queue.play-last` `"Добавить в конец очереди"` in other contexts.

### 3.4 Sync lyrics and track lyrics

- Sync lyrics (`SYNC_LYRICS_CONTENT`, `SYNC_LYRICS_LINE`) rendered in fullscreen player split/overlay mode (`FullscreenPlayerDesktop.syncLyrics`): vertical Swiper-style scrolling lyric lines, active line highlighted, background lines faded; intro/prepare/playing/outro states; shows 4 animated dots during intro, countdown "timecode counter line" during prepare; footer shows `entity-names.authors` `"Авторы: {authors}"` and `entity-names.source` `"Источник: {source}"`; click a line seeks to `fromSec`; keyboard `L`/`J`/left/right scrolls/hides controls; mouse wheel scrolls; auto-hide after 3s; scroll state hides synced highlight after user scroll; lyrics view events sent after 2s view threshold; if invalid/error hides sync Lyrics. Lyrics mode button disabled for non-music or landscape/mobile; warning aria includes `"Может нарушить доступность"`.
- Track modal lyrics (`TrackModalLyrics` / `TRACK_PAGE_LYRICS` in `6076`): title `entity-names.text` `"Текст"`, body text clamped to 4 lines with fade and button `track-modal.read-more` `"Читать полностью"` (`TRACK_LYRICS_TITLE_READ_MORE_BUTTON`), data-test-ids `TRACK_LYRICS_TEXT`, `TRACK_PAGE_LYRICS`; loading skeleton of 4 lines; tracks lyrics views; error notification `error-messages.error-during-action` if failed.
- In player bar, lyric button only toggles sync lyrics; there is no separate 3-line lyric preview in bar.

### 3.5 Toast / notification system

- Base notification component (`6076` / module `59304` in chunks): rounded card with optional cover/icon, message body, optional close button (`data-test-id` `NOTIFICATION`, `NOTIFICATION_TEXT`, `NOTIFICATION_COVER`, `NOTIFICATION_CLOSE_BUTTON`), optional custom action button. Containers by `containerId` enum (`29595`): `INFO`, `WEB_VIEW_INFO`, `ERROR`, `IMPORTANT`, `PRODUCT_WITHOUT_RECOMMENDATION`, `FULLSCREEN_INFO`, `FULLSCREEN_ERROR`, `AD_INFO`; rendered by `react-notifications-component` style positioning bottom-center (and fullscreen variants inside fullscreen player). `notify` helper accepts JSX message, containerId, autoClose; default close button shown unless disabled.
- Examples of notification text (all in R):
  - like/dislike/collection/pin/playlist/queue/file copy notifications (`notifications-info.*`, `shared-vibe.link-successfully-copied`, `multivibe.link-successfully-copied`, `notifications-info.html-code-copied` `"HTML-код скопирован"`, `notifications-info.file-copied` `"Файл скопирован"`), quality changes, shuffle/repeat changes, download status (`offline.track-downloaded` `"Трек скачан"`, `offline.track-download-error`, `offline.memory-cleared`), lite version notice, error notices (`error-messages.error-during-action` `"При выполнении действия произошла ошибка"`, `error-during-initial-loading` etc.).
- Toast actions exist (e.g., quality change "Изменить", playlist/linked entity link inside message, retry/close), dismissing via close button or timeout.

---

## 4. Search and discovery

### 4.1 Search page (`/search`, route chunk `search/page-42366...`)

- **Input**: `SearchPage_SEARCH_INPUT` with placeholder depending on Q2V experiment: `search.input-placeholder` = `"Трек, альбом, исполнитель"`, or `search.input-placeholder-q2v` = `"Что вы чувствуете или ищете?"`; reset button with `aria-label interface-actions.reset-search-input` `"Очистить поиск"`. When Q2V input animation is enabled: mirror/viewport gradient text with rotating placeholder phrases (`search.q2v-input-placeholder-cheerful-not-too-much` `"Хочу что-нибудь бодрое, но не слишком"`, `...-favorite-artist` `"Ваш любимый артист"`, `...-collection-track` `"Тот самый трек в Коллекции"`, `...-melodic-and-danceable` `"Что-нибудь мелодичное и танцевальное"`), animated gradient ring/haze (`AnimatedSearchInput`/`AnimatedSearchInputText` classes), search icon, corrected-text button.
- **Corrected text**: `search.corrected-text` `"Возможно, вы искали {text}"` with clickable corrected query button `SEARCH_CORRECTED_TEXT_BUTTON` / `_TEXT` (`SearchCorrectedText`).
- **Empty query / not searched**: server landing skeleton for `SEARCH` (`landing` skeleton blocks with preload blocks + wizard refresh): search landing content, `MixesCarousel`, `SearchHistoryBlockDesktop` showing recursion of recent search entities (`search.history` `"История"`, section title and `viewAllAction` link to `/search/history`, button `search.clear-history` `"Очистить историю"`), `search.recent-requests-fallback` `"Здесь будут ваши недавние запросы"`, footer, wizard modal. Search history landing block uses mixed entities (tracks, artists, albums, playlists, podcasts, books, clips) with context menus, pin, like, play, etc.
- **Query with results**:
  - Filter tabs (carousel `SearchPage_tabs`, `data-test-id` search filters): first `search-filters.top` `"Топ"`; then server `search.filters` toggled by flags: tracks (`search-filters.track` `"Треки"`), artists, albums, playlists, podcasts (`search-results.podcasts-and-books` `"Подкасты и книги"`), clips `"Клипы"` only if clip feature enabled, concerts only if `WebNextSearchConcerts`, waves only if not `WebNextProductWithoutRecommendation`. Tab change updates filter param/result without full navigation and scrolls to top.
  - **Top tab** (`SEARCH_ENTITIES`): best-results row/block (`search-results.best` `"Лучшие результаты"`, `SEARCH_BEST_RESULTS`) shows mixed best results cards: album, artist, playlist, track, podcast episode, book chapter, clip, concert, non-music, recent release, upcoming/presaved album, vibe block, overview ("Подробнее" / "Смотреть все" perhaps), each with own card/shimmer and feedback tracking; other results block (`search-results.other-results` `"Другие результаты"`, `SEARCH_OPEN_BEST_RESULTS`) in 2-column × 3-item mixed grid with carousel controls; separate category blocks below with headers `search-results.track`?/`search-results.artist` `"Исполнители"`, `search-results.album` `"Альбомы"`, `search-results.playlist` `"Плейлисты"`, `search-results.podcast`/`"Подкасты и книги"`, `search-results.clip` `"Клипы"`, concert block; each block has "Показать все"/view-all when applicable, carousels of cards/tracks, explicit marks, like buttons, context menus, artist links, playing animations.
  - Query-to-vibe results block (`t_`/`SearchBestResultsVibeBlock`, `queryToVibe`): shows animated Lumen/My Wave loading states `search.q2v-suggestions-loading` `"Думаю, что предложить"` / `...without-lumen` `"Новые подсказки уже в пути"`, `entity-names.query-to-vibe-loading-title` `"Я так чувствую..."`, `...-description` `"Люмен ловит ваш настрой"` / without Lumen `"Моя волна ловит ваш настрой"`; awake Lumen modal when Lumen not awakened (`AwakeLumenModal`, `interface-actions.awake-lumen` `"Пробудить Люмена"`); clicking opens result wave.
  - **Empty result**: `SearchEmpty` block (`SEARCH_EMPTY_CONTAINER/ICON/HEADER/DESCRIPTION`) with icon search, title `search-results.not-found-title` `"Ничего не нашли"`, description `search-results.not-found-description` `"Попробуйте написать по-другому"`, optional corrected text, footer.
  - Error loading part: toast `error-load-wizard`/`error-during-action` and error surface `SomethingWentWrong`/`UnstableMusicScreen`.
  - Search page supports deep link params (`text`, `bestPlay`, `seeds` etc.), auto-play search for Q2V query params, infinite/paged results and feedback tracking on interactions (`sendSearchFeedback`), search history reset on unmount.

### 4.2 Search history page (`/search/history`, route chunk `search/history/page`)

- Requires authorization (`notFound` if not authorized). Header: back button (if router canBack, focus on mount), title `search.history` `"История"`, right outline button with `aria-label` and text `search.clear-history` `"Очистить историю"` disabled when empty.
- Body: list/grid of historical search result items rendered with shared item renderer (tracks, artists, albums, playlists, podcasts, episodes, books, clips, vibes), each with context menu, play, like, pin, podcast subscribe, progress, explicit mark, etc.; empty state `search.history-empty` `"История поиска пуста"`. Loading shimmer; clearing history shows notification `search.cleared-history` `"История удалена"` (R key) and resets history state; on leaving page, checks if history changed to reset or refresh.
- Search history is also embedded in the search landing page via `SearchHistoryBlockDesktop`/`SearchHistoryBlockMobile` above.

---

## 5. Collection (library) routes

### 5.1 `/collection` — collection overview landing

- Route guard (`collection/layout`): if `WebNextDisableCollection=on` redirects to `/`; if freemium collection-locked and route not in [collectionNonMusic, collectionNonMusicLiked, collectionVibeRooms, collectionVibes, collectionShelf, collectionShelfLiked, collectionShelfRecentlyPlayed], opens freemium collection paywall on mount and clears barrier on exit.
- `CollectionPage` (`collection/page`):
  - `CollectionPageHeader`: "Коллекция" heading, optional collection color description `collection.collection-color` `"У вашей музыки есть {color}"`; tooltip title `collection.collection-color-title` `"Меняется вместе с вами"` and description `collection.collection-color-description` `"Добавили в Мою волну и Коллекцию цвет музыки, которая вас вдохновляет"`; optional Lumen chat entry icon-button (`data-test-id` `COLLECTION_LUMEN_BUTTON`, `aria-label collection.lumen-chat` `"Поговорить с Люменом"`, opens Lumen chat link and paywall if no Plus; hidden when Lumen experiment off).
  - Sticky scroll header collapses to sticky title + Lumen when scrolled.
  - Main content: server landing skeleton `WEB_COLLECTION` with `getSkeleton(..., withWizardRefresh: true)`; overview blocks generated by server (tabs `Вся музыка`? overview shelves, liked hero, playlists, albums, artists, mixes, etc.), `WizardModal` for preferences refresh, loading skeleton and error/SomethingWentWrong, footer.
  - Header supports back arrow via shared `PageHeader` and scrolling.

### 5.2 `/collection/albums`

- Liked albums list (`collection.liked-albums-list` `"Список любимых альбомов"`) with header `entity-names.favourite-albums` etc.; upcoming/presaved albums section (`entity-names.upcoming-albums`, `...-count`, `entity-names.upcoming-album-date` `"Выйдет {releaseDate}"`, `upcoming-album-name`, `upcoming-album-play-disabled` `"Для воспроизведения нужно дождаться предстоящего релиза"`) with countdown/date and lock/play-disabled state.
- Empty states: `error-messages.empty-collection-albums-title` `"У вас нет альбомов в Коллекции"`, `empty-collection-albums` `"Ставьте лайки альбомам, и они появятся тут"`, description `"Ставьте лайки синглам и альбомам, чтобы увидеть их здесь"`; upcoming empty `empty-collection-upcoming-albums-title`.
- Card interactions: open album, context menu (like/unlike, pin, play, share, download, trailer, etc.), counts, footer, login screen if unauthorized (`authorization.enter-*` card with "Войти"). On like/unlike shows collection notifications (`album-added-to-collection`, etc.).

### 5.3 `/collection/artists`

- Liked artists (`collection.liked-artists-list`) and a "top artists" / `entity-names.top-artists` carousel; artist cards with round covers, names, like/heart badges, pin button/context menu, follow/unfollow recommendations notifications (`artist-available-in-recommendations` `"Теперь исполнитель будет появляться в ваших рекомендациях"` / `artist-unavailable-in-recommendations` `"Исполнитель больше не появится в ваших рекомендациях"`), artist trailer action, chart position badges (up/down/same/new), play/pause/artist page navigation, empty state `empty-collection-artists-title`, error block `error-load-part-page` with `Перезагрузить часть страницы`, loading shimmer, footer.

### 5.4 `/collection/clips`

- Liked clips grid/list (`entity-names.clips`, clip names, artist names, explicit, duration, play/pause controls, context menu with artists, add to collection/share?). Empty `error-messages.empty-collection-clips-title` `"Ставьте лайки клипам, и они появятся тут"`. Unauthorized login card; error states (`something-went-wrong`, UnstableMusicScreen, reload/restart app buttons). Clip cards can open clips player/modal.

### 5.5 `/collection/dislikes`

- Header `collection.my-dislikes` `"Мои дизлайки"` with back button; tab carousel for disliked **tracks** and **artists** (counts `entity-names.tracks-count`, `artists-count`; empty `entity-names.list-is-empty`), liked/unliked actions and context menus; track rows with explicit mark, duration, artist context menu, dislike/like buttons; artist cards with pin and follow/unfollow toggles, trailer, stat/listener badges; data-test-id `COLLECTION_DISLIKES_PAGE_*`; allows removing dislikes / toggling like, error and loading states.

### 5.6 `/collection/playlists`, `/created`, `/liked`

- `/collection/playlists` (`CollectionPlaylistsPage`): tab carousel with `Вы собрали` (`collection.your-created-playlists`) / `Вам понравилось` (`collection.your-liked-playlists`) and counts `created-playlists-count`/`liked-playlists-count`; created list supports drag-and-drop reorder via handle (dnd-kit, `CollectionPlaylistsDnD`, accessible keyboard instructions `drag-and-drop.collection-playlist-move-*` with Enter/Space/arrow/Escape semantics) and create-playlist card (`CREATE_PLAYLIST_CARD`, plus icon, title `collection.new-playlist` `"Новый плейлист"`, button `playlist-actions.create-playlist` aria `"Создать плейлист"`; creates PUBLIC playlist named `entity-names.new-playlist` and navigates to `/playlists/:uuid`; error toast `playlist-errors.failed-to-create-playlist` `"Не удалось создать плейлист"`).
- `/collection/playlists/created`: `collection.created-playlists-list` `"Список моих плейлистов"`, same create card/drag reorder, edit/editorial tools menu (`interface-actions.edit`, `editorial-tools`, `navigate-to-admin`, `show-duplicates`, `show-genres`, `show-majors`), Excel download statuses (`notifications-info.xlsx-loading` `"Формирование Excel-файла"`, `xlsx-success` `"Excel-файл успешно скачан"`, errors `failed-download-xlsx`, `failed-part-tracks-download-xlsx`), error/retry part page.
- `/collection/playlists/liked`: `collection.liked-playlists-list` `"Список любимых плейлистов"`, `entity-names.favourite-playlists`; empty `empty-collection-liked-playlists` `"Ставьте лайки плейлистам, и они появятся тут"`, part-page error/reload.
- Playlist items use cover, title, owner/subtitle, track count, pin/like/context menu/play; unfollowed/favourite playlist special cases.

### 5.7 `/collection/non-music`, `/collection/non-music/liked`

- `/collection/non-music`: header `page.podcasts-and-books` `"Подкасты и книги"`, landing skeleton `OWN_PODCASTS` / collection non-music content blocks (created/liked podcasts/books, categories, `page.delayed-non-music` `"Добавленные подкасты и книги"`), empty state `empty-collection-podcasts-and-books` `"У вас нет подкастов и книг в Коллекции"`, `collection.non-music` page id; `CollectionNonMusicEmpty` if no items; carousel "Продолжить слушать" (`non-music.continue-listen-landing-block-title` `"Продолжить слушать"`).
- `/collection/non-music/liked`: `collection.liked-non-music-list` `"Список любимых подкастов и книг"`; list of liked podcasts/books/audiobooks/fairy tales with `page.delayed-non-music` heading; empty `empty-collection-podcasts` `"Ставьте лайки подкастам, и они появятся тут"`.
- Header/back controls; footer; unauthorized login card; loading/error/SomethingWentWrong/UnstableMusicScreen states.

### 5.8 `/collection/kids`, `/collection/kids/tracks`, `/albums`, `/playlists`

- `/collection/kids`: collection for child mode; sections:
  - `kids.favourite-tracks-and-episodes` `"Любимые песенки и выпуски"` carousel of liked kids tracks/episodes (track rows with progress/children meta, context menus).
  - `kids.albums-and-podcasts` `"Альбомы, подкасты и сказки"` carousel of liked kids albums/podcasts/fairy tales (view all link `/collection/kids/albums`).
  - Kids liked playlists section/carousel with view-all `/collection/kids/playlists` (editorial tooling if user editor).
  - `kids.for-kids` header; empty text `kids.empty-collection-text` `"Ставьте лайки детским песенкам и сказкам, и они появятся тут"`; tabs? collection kids page shows all three blocks in one page with "view all" subpages; login/loading/error states.
- `/collection/kids/tracks`: `kids.favourite-tracks-and-episodes` list page with track rows, context menu, like/dislike, subscribe/unsubscribe podcast shelf controls, empty text, error retry, loading.
- `/collection/kids/albums`: `entity-names.albums`, `kids.albums-and-podcasts` list; empty link `error-messages.empty-collection-kids-sub-page-link` `"Перейти в детское"`; same empty text; loading/error.
- `/collection/kids/playlists`: playlist list with context menus, editorial tools, Excel download notifications/errors, view all; empty state.

### 5.9 `/collection/shelf`, `/shelf/liked`, `/shelf/new-episodes`, `/shelf/recently-played`

- Shelf ("Моя полка" for podcasts/books) page header `page.shelf`; back control; sections:
  - `CollectionShelfRecentlyPlayed` — `podcast.shelf-recently-played-title` `"Вы недавно слушали"`, recent episodes/podcasts with progress/listening state, context menus, shelf subscribe/unsubscribe actions (`non-music.shelf-subscribe` `"Добавить на полку"` / `shelf-unsubscribe` `"Убрать с полки"`), duration/time-left progress.
  - liked shelf section — `podcast.shelf-liked-title` `"Вы добавили ранее"`; cards; empty `empty-shelf-liked-page-title` `"Начните слушать и лайкать подкасты, и они появятся тут"` with link `empty-shelf-liked-page-link` `"Перейти к подкастам"`.
  - new episodes (`/shelf/new-episodes`): header `collection.shelf-new-episodes`? route title `/collection/shelf/new-episodes` with subscription controls and `empty-shelf-new-episodes-title`/`text`/`title-no-tracks`; podcast episode list with context menus and like/subscribe; error `something-went-wrong`, UnstableMusicScreen, reload.
  - `/shelf/recently-played`: recent played list with `podcast.shelf-recently-played-title` and empty `empty-shelf-page-title` `"Начните слушать подкасты, и они появятся тут"`.
  - `/collection/shelf`: header `page.shelf`, both recent and liked blocks conditionally if present, footer, `SomethingWentWrong`.

### 5.10 `/collection/vibes` and `/collection/multivibes`

- `/collection/vibes` (`CollectionVibesPage`): tabs (`COLLECTION_VIBES_PAGE_ALL_TAB` `collection.vibes-all` `"Все"`, `LIKED_TAB` `"Вам понравилось"`, `ROOMS_TAB` `collection.vibes-rooms` `"На двоих"`), default filter `LIKED` when no room tab flag, tab stored in query `tab`; virtualized responsive grid of vibe cards (1 col mobile, 2–7 cols desktop, row estimate 315px, min col width 170 max 270), each with cover/title/context/agent/play button/context menu/pin; empty states: `empty-collection-vibes-title` `"Ставьте лайки, и здесь появятся волны"` / `empty-collection-vibe-rooms-title`; `vibe-errors.start-vibe`/`apply-vibe-setting` toasts; loading/shimmer, part-page error + reload, footer; shared vibe rooms promo modal (`multivibe.promo-modal-*`, `co-brand` Beeline a11y, `go-to-collection-button-text` etc.), create/copy link (`interface-actions.copy-link`), link copied toast (`multivibe.link-successfully-copied`), room limit modal (`room-limit-exceeded-title` `"Много-много половин!"`, description 50 room limit), unauthorized login card, paywall gating for plus.
- `/collection/multivibes`: header `page.vibe-rooms` `"Моя волна на двоих"` with onboarding enabled (`WebNextWaveForTwoOnboarding`, link to `/slides/special/wave_for_two`; add/create card at index 0; room cards with Multivibe avatars/cover, name, status/aria (`entity-names.vibe-room-name` `"Моя волна {name}. Статус {status}"`, statuses `room-status-enabled` `"активна"` / `disabled` `"неактивна"` / `room-unavailable` `"Больше недоступно"`), context menu on each room: rename (`interface-actions.rename`, prompts `vibe-actions.enter-title` `"Введите название"` with pending spinner), pin (`CONTEXT_MENU_PIN`), exit/delete (`interface-actions.delete-multivibe` `"Покинуть Мою волну для двоих"`); empty page `COLLECTION_VIBE_ROOMS_PAGE_EMPTY` with promo illustration and create/accept flow; copy link/pin etc.; error/loading/footer.

### 5.11 `/mymusic/favorite_tracks` and `/mymusic/downloads/tracks`

- `/mymusic/favorite_tracks`: legacy route guard; route chunk contains authorization/login prompts, `navigation.go-back/forward`, `navigation.page-main`, not-found page error (`page-does-not-exist`) with `Not-found` UI; appears to be an obsolete/redirect surface (no collection content in chunk). It is not in the main route catalog `exactPaths` (only `/mymusic/favorite_tracks` appears in app tree and constant map `4370`), so treat as legacy.
- `/mymusic/downloads/tracks`: downloaded/offline tracks page; chunks load track list / playback controls with `track-title.*`, `entity-names.*`, `offline.track-downloaded`, `extra-explicit.play-unavailable`, context menu, like/dislike, subscribe, artist links, trailer; uses `JOB`/offline track repo with player queue; error/SomethingWentWrong/UnstableMusicScreen, `page-error.listen-downloaded-content` etc.; unauthorized state? login not shown in keys; relies on offline/download model. `mymusic/downloads/tracks` also appears in app tree though omitted from `exactPaths` route map.

---

## 6. Detail routes

### 6.1 Album / track pages (`/album/[albumId]`, `/album/[albumId]/track/[trackId]`, `/track/[trackId]`, `7010`, `6076`)

- `CommonAlbumPage` / `AlbumContent`:
  - **Header** (`PageHeaderAlbum`, `PageHeaderCover`, `PageHeaderAlbumMeta`, `PageHeaderAlbumControls`): 204/224-ish cover with rounded corners + click-to-view cover (`slider.view-cover` `"Просмотр обложки"`); eyebrow type (`entity-names.album` `"Альбом"`, `entity-names.single` `"Сингл"`, `entity-names.podcast` `"Подкаст"`, `entity-names.audiobook` `"Аудиокнига"`, `entity-names.fairy-tale` `"Аудиосказка"` etc. depending `type`), large title link (`ALBUM_TITLE`), version badge (`ALBUM_VERSION`), artist links (separated artists, context menu on artists), year/type/label/publisher lines with `page.album-label-title` `"{"count}:"` / `page.album-publisher-title`, label links to `/label/:id`, explicit mark, content restriction/explicit disclaimer handling.
  - **Actions**: big yellow Play/Pause button (`player-actions.listen` `"Слушать"` / `pause`), version switcher button if `hasOtherAlbumVersions` (scrolls to other versions block or opens version selection list `entity-names.other-album-versions`), like button (heart; collection toggle with notifications `album-added-to-collection` etc.), pin button (pin/unpin, notifications), more/context menu button (`ALBUM_CONTEXT_MENU_BUTTON`, album menu with play next/last if not current context, share, download offline (Plus), go to artist, etc.), trailer button (`entity-names.trailer`), donate/support button (`donation.button-text` `"Поддержать донатом"` / `donation.support-button` `"Поддержать"`) when donations available and experiment on; donations menu/list (`AlbumDonationMenu`, `AlbumDonationMenuItem`, `DonationCarousel`, `DonationCard`); paywall/plus button for CPA/plus offers (`payment.*-offer-button-title`).
  - **Tracklist**: `VirtualScroll` list with 56px rows, grouped by discs (`entity-names.disk-number` `"Диск {number}"`), explicit marks, duration, play button/flash overlay, like/dislike, artist links, track context menu, drag/preview? (album no DnD), track modal click, current playing highlight; non-music albums use `NonMusicContent` with episode/audiobook chapter rows, progress, `LastEpisodes` block (`podcast.last-episodes-list`), `about` tab (`podcast.tab-about` `"О подкасте"`, `non-music.audiobook-tab-about` `"О книге"`, `fairytale-tab-about` `"О сказке"`, `podcast.tab-tracks` / `audiobook-tab-tracks`), season (`entity-names.season-number`), age limit (`podcast.age-limit`), publisher (`publisher-title`), read by/author (`non-music.audiobook-artist(s)`), book available with Plus notices (`*.available-with-plus`), continue/listening progress.
  - **Below content**: `RelatedContent` / carousels: "Слушайте похожее" (`page.similar-entities-block-title`), `entity-names.other-albums-of-artist` `"Другие альбомы исполнителя"`, `entity-names.new-albums-in-genre` `"Новые альбомы в этом жанре"`, `entity-names.new-albums` `"Новые альбомы"`, `page.artist-recommendations-promo-more-music-title` `"Что еще послушать"`, donations, `entity-names.other-album-versions` `"Другие версии альбома"`, footer; partial-load error toast `album-errors.error-during-loading-similar-albums` `"При загрузке похожих альбомов произошла ошибка"`; whole-page error `album-errors.error-during-loading-album` `"При загрузке альбома произошла ошибка"`.
  - **Track page** (`/album/.../track/...` or `/track/...`): same album page content in track mode (`isTrackPage`), header rendered as div not h2, opens/selects track modal or scrolls to track; `pageId` album/track; title includes track; deep link to track opens album with track; track page has track info modal/lyrics/similar tracks.
  - **Content restriction / explicit**: `extra-explicit.child-restriction-title` `"Контент не подходит для детей"`, description `"Чтобы открыть контент с пометкой {mark}, снимите ограничения в настройках"`, button `"Перейти в настройки"` (`child-restriction-open-settings`), confirm unsafe entity (`confirm-unsafe-album` `"К альбому"` etc.), reject `reject-unsafe-entity` `"Не буду слушать"`, `play-unavailable` `"Воспроизведение недоступно"`.

### 6.2 Artist routes (`/artist/[artistId]` + subpages; `5772`, `6076`, route chunks)

- **Main artist page**:
  - `ArtistTopCard` / `PageHeader`: circular/rounded artist image (may be animation/cover slider), name/title, monthly listeners stats (`artist.stats-listeners-per-month` `"Слушателей за месяц"`, change vs 30 days `stats-more/less/same-listeners-per-month`), action buttons: play popular tracks (`player-actions.listen` `"Слушать"` / `pause`), like artist, pin/unpin, share/copy link, pin context menu, subscribe? (`interface-actions.subscribe`), trailer button, donation button (`onboarding.artist-donation-button-1`), more/context menu (artist card menu), `ArtistActionItems`.
  - Sections/blocks: `ArtistPopularTracks` (list of top tracks with play, number, explicit, like/dislike, trailer, context menu, artist links, "all tracks" link to `/artist/:id/tracks`), `ArtistPick` (`page.artist-pick-subtitle` `"Новая сцена"`, aria label `"Новая сцена {artistName}"`, editorial pick card), `ArtistWithItems` discography / albums (`page.artist-albums-header` `"Альбомы {artistName}"`, `discography-header` `"Студийные альбомы {artistName}"`, `compilations-header` `"Сборники {artistName}"`) with view-all links, clips carousel (`page.artist-clips-header` `"Клипы {artistName}"`, route `/videos`), concerts block (`page.artist-concerts-header` `"Концерты {artistName}"`, view-all `/concerts`), `ArtistAbout` bio/description + image slider (`artist.about-artist` `"Об исполнителе"` / `about-composer` `"О композиторе"`, `ArtistStats`, official/social links `artist.official-pages` `"Официальные страницы"`, `artist.artist-links-label`, brandlink scanner, slider modal `slider.view-artist-covers`), similar artists carousel (`page.artist-similar-header` `"Похожие исполнители на {artistName}"`), familiar blocks (`page.familiar-you` `"Знакомое вам"`, `page.familiar-collection` `"У вас в Коллекции"`, `page.familiar-vibe` `"Слушали в Моей волне"`, empty messages), artist recommendations promo (`page.artist-recommendations-promo-title` `"Артист рекомендует"`, `...-more-music-title` `"Что еще послушать"`), donations, footer.
  - **Artist subpages** (shared `artist` cache subpages; route modules):
    - `/artist/:id/tracks`: all popular tracks list (`page.artist-tracks-header` `"Популярные треки {artistName}"`), pagination/virtualized list, track context menu, likes/dislikes, subscribe controls for non-music, trailer, error/retry/UnstableMusicScreen.
    - `/artist/:id/albums`: all albums (`page.artist-albums-header`), `ArtistCard`/albums carousel, context menu/pin; `/compilations`: `entity-names.artist-compilations-list`, header `page.artist-compilations-header`; `/discography`: `entity-names.artist-studio-albums-list`, `page.artist-discography-header`; all have loading/error/Unauthorized-like? keys in route chunks include loading, entity names; sort/filter? album grid/carousel.
    - `/artist/:id/similar`: similar artists list/grid with artist cards, context menu, pin, follow/unfollow artist recommendations notifications, `artist.about-*`, explicit/child restriction, trailer button, footer, error/SomethingWentWrong; route chunk includes `page.artist-similar-header`.
    - `/artist/:id/familiar`: familiar blocks: "У вас в Коллекции" (`page.familiar-collection`), "Слушали в Моей волне" (`page.familiar-vibe`), "Знакомое вам" (`page.familiar-you`), empty titles (`error-messages.empty-artist-familiar-*`), track rows/albums, context menu, likes/dislike, explicit/child restriction, play, trailer, error/UnstableMusicScreen.
    - `/artist/:id/videos`: clips list/grid (`page.artist-clips-header` `"Клипы {artistName}"`), clip cards with duration, explicit, artist context menu, play/pause state, player modal/video modal integration; error/loading.
    - `/artist/:id/concerts`: concerts list/feed for artist, calendar month filters (`calendar.*-short`), date/price/buy (`payment.buy`, `payment.min-price`), concert cards, share, footer, child restriction and explicit handling, error/UnstableMusicScreen.
  - **Artist context menu** (cards/rows/lists): pin/unpin, like/unlike artist, share/copy link (`interface-actions.share`/`copy-link`), trailer, follow/unfollow recommendations, play, go to artist, artist-artists submenu (`interface-actions.context-menu-artists`), etc.; notifications `artist-pinned-in-menu`, `artist-available-in-recommendations` etc.

### 6.3 Playlist routes (`/playlist/[playlistId]`, `/playlists/[playlistUuid]`; `3315`)

- `PlaylistPage` / `PlaylistPageHeader` / `PageHeaderPlaylist`:
  - Cover with playlist cover art and back cover color, click view cover (`slider.view-cover`); editable playlist cover upload button (`playlist-actions.add-poster` / `change-poster` `"Добавить обложку"`/`"Изменить обложку"`, file input JPEG/PNG/JPG, branded overlay, drag/click); title editable inline with title field (`playlist-actions.change-title` `"Изменить название"`, placeholder `playlist-actions.enter-title` `"Введите название"`, edit icon button); description editable inline (`playlist-actions.add-description` `"Добавить описание"` / `change-description` `"Изменить описание"`, save `interface-actions.save`, cancel `interface-actions.cancel`, rich markdown link rendering, error toast `playlist-errors.failed-to-change-description`/`failed-to-change-title`); made-for/modified metadata via `interface-actions.playlist-made-date/-today/-yesterday/-with-year/-for-date`, `updated-playlist-*`, `updated-anonymously-*` (`{ownerName}` etc.).
  - Actions row: primary play/pause `player-actions.listen` `"Слушать"` / pause; brand link button if branded; trailer button `entity-names.trailer`; pin button; like heart with count/`entity-names.likes-counter`, `likes-counter-empty` and `likes-count-description` (`"Нравится, количество отметок - {count}"`); more context menu; UGC upload button (`ugc.upload-track` `"Загрузить трек"`, hidden file input accept `audio/*` multiple, `PLAYLIST_HEADER_UPLOAD_UGC_BUTTON`); edit button when owner; for favourite playlist special like/pin controls and own favourite visibility toggle.
  - Filters: playlist server filters (genre/mood chips) carousel in static header + sticky filter bar on scroll (`PlaylistPageFilters`, `PlaylistFilters`, `PlaylistFilter_root_selected`); selecting filter updates played context/filter; filters may be shimmer.
  - Track list: virtualized list (`VirtualScroll`), tracks 56px with track number/position, play button with cover/play overlay, explicit mark, artist links, duration, like/dislike, separator dots/context menu, trailer icon, remove button for editable playlists, drag handle (`PlaylistPageDnDList`, `PlaylistPageDnDItemWrapper`), drag-and-drop reorder within playlist using dnd-kit, with accessible keyboard move flow (`drag-and-drop.playlist-on-move-start` `"Для перемещения выбран трек {trackName} на позиции {index}."`, `playlist-on-move` instructions, `on-move-end`, `on-move-cancel`, `failed-to-move` error toast); remove track optimistic update and error toast `playlist-errors.failed-to-remove-track`; empty playlist block (`error-messages.empty-collection-playlist-title` `"Добавьте треки в плейлист"`, description `"Треки можно найти через поиск"`, `EmptyPlaylistBlock`); UGC upload rows (`TrackUgcUpload`: cover, title, status `ugc.track-uploading-pending-status` `"Загружаем трек"`, `processing-status` `"Обрабатываем трек"`, `error-status` `"Ошибка загрузки"`, cancel `ugc.cancel-upload`, retry `ugc.repeat-upload`; upload notification errors/success in `ugc.*`).
  - "Add track to playlist" search/dropdown (`SearchPlaylistInput`, `search.playlist-placeholder` `"Найти плейлист"`, `search.search-catalog` `"Поиск по каталогу"`, `track-placeholder` `"Поиск трека"`) accessible from add-to-playlist UI / context menu; `playlist-errors.failed-add-track-to-playlist`, `failed-add-tracks-to-playlist`, `notifications-info.added-tracks-to-playlist`/`already-added-tracks`.
  - Footer: similar playlists (`entity-names.similar-playlists`?), `PlaylistPageFooter`, footer component; loading skeleton (`PlaylistShimmersPage`), error/`SomethingWentWrong`/`UnstableMusicScreen` with restart/reload actions; offline notice (`page-error.listen-downloaded-content`).
- **Playlist context menu** (`3315` module `ak`): ordered items (conditions in code):
  1. editorial tools submenu (if editors features experiment) (`CONTEXT_MENU_EDITOR_FEATURES_BUTTON`, `interface-actions.editorial-tools`): `navigate-to-admin`, `show-majors`, `show-genres`, `show-duplicates`, etc.;
  2. add tracks to playlist submenu (`CONTEXT_MENU_ADD_TO_PLAYLIST`, label `interface-actions.add-tracks-to-playlist` `"Добавить в другой плейлист"`, search input, create playlist button, list of playlists with virtual scrolling, toast `added-tracks-to-playlist` / `already-added-tracks` / errors);
  3. pin/unpin (`CONTEXT_MENU_PIN_BUTTON` / `CONTEXT_MENU_UNPIN_BUTTON`);
  4. like/unlike (not favourite playlist);
  5. trailer if available;
  6. `My wave by playlist` / shuffle action (`CONTEXT_MENU_VIBE_BUTTON`, `vibe-actions.vibe-by-playlist` / `play-queue.my-wave-by-playlist`? `ab` component uses `aT.C` with variant `PLAYLIST`, label `player-actions.listen`/mix);
  7. play next (`play-queue.play-next`, `PLAYLIST_CONTEXT_MENU_PLAY_NEXT_BUTTON`);
  8. play last (`play-queue.play-last`, `PLAYLIST_CONTEXT_MENU_PLAY_LAST_BUTTON`);
  9. share submenu (`interface-actions.share`, copy link / HTML code iframe);
  10. delete playlist (`playlist-actions.remove-playlist`);
  11. privacy toggle (`playlist-actions.privacy` `"Приватный плейлист"`, `privacy-label`, checkbox role, error toast `failed-to-change-privacy-settings`).
- **Add-to-playlist submenu for tracks** (`467`): `playlist-actions.add-track-to-playlist` `"Добавить трек в плейлист"`, search field, create new playlist item (`entity-names.new-playlist`), playlist list, select adds at position 0 and shows collection notification; context menu accessibility `role=menuitemcheckbox`.

### 6.4 Chart routes

- `/chart` (`chart/layout`, `chart/page`, `79` card/chart components):
  - Header/title (likely "Чарт" from entity-names? `entity-names.chart-tracks-list` `"Список треков чарта"` aria); track chart list with numbered positions (`Chart_root`, `CHART_PROGRESS_POSITION`), position delta icon/label: `entity-names.chart-up` `"Позиция в чарте поднялась"`, `chart-down` `"Позиция в чарте опустилась"`, `chart-same` `"Позиция в чарте не изменилась"`, `chart-new` `"Новый в чарте"`; special crown for #1/editorial; track rows with explicit, artist links/context menu, like/dislike, trailer, UGC description, play/queue controls, duration, download control; context menu items incl. `mark-all-listened`? (keys `interface-actions.mark-all-listened` in `79`, used for podcast/chart lists maybe mark all listened/unlistened buttons); playing animation; credits; album/podcast cards.
  - `/chart/podcasts` and `/chart/podcasts/category/:categoryId`: `ChartPodcastsPage` with podcast chart list/cards (`entity-names.chart-podcasts-list` aria `"Список подкастов чарта"`), loading shimmer, categories navigation.
  - `chart/layout` contains no visible text; route layout probably wraps page and experiment flags.
- **Chart card/context actions** (`79`): album/podcast card hover controls (play, like, pin, trailer, more); chart track row actions include mark listened (podcast episodes), subscribe/unsubscribe shelf, like/dislike, context menus with artists, explicit/child restrictions.

### 6.5 Genre/tag/label/mixes/entities

- `/genre/[metatagId]` (`genre/layout`, `genre/page`): genre page with hero/title (genre name from server); carousels:
  - `entity-names.popular-playlists` `"Популярные плейлисты"` (view-all `/genre/:id/playlists`) with playlist cards, editorial tools/context menu;
  - `entity-names.new-albums` `"Новые альбомы"` (view-all `/genre/:id/albums`);
  - `entity-names.popular-artists` `"Популярные артисты"` (view-all `/genre/:id/artists`) with round artist cards, like, context menu, trailer, pin;
  - loading shimmer, error/part-page retry, `UnstableMusicScreen`, footer, `NotificationDislike`/`Someth.
- `/genre/:id/albums`: `mixes.albums-list` `"Список альбомов подборки «{genreName}»"` aria, album cards/grid with context menu, loading, error `error-load-part-page` + reload, footer.
- `/genre/:id/artists`: `mixes.artists...`/artist cards with pin/unpin, context menu (artists), follow notifications, trailer, part-page reload, footer.
- `/genre/:id/playlists`: `mixes.playlists-list` `"Список плейлистов подборки «{genreName}»"`, playlist cards with context menus/editorial tools, Excel download notifications/errors, part-page reload, footer.
- `/tag/[tagId]` (`tag/page`): editorial tag page similar to genre/mixes: title/carousel of `PlaylistCard`s, `TagPage`, editable playlists with editor tools / Excel export, `ContextMenuWithCheckItem`, `EditorsFeaturesNotification`/`FailedNotification`, footer, part-page reload, error/SomethingWentWrong/UnstableMusicScreen.
- `/label/[labelId]` (`label/layout`, `label/page`, `label/albums`, `label/artists`): label/publisher page header (eyebrow `entity-names.publisher` `"Издатель"` or `entity-names.label` `"Лейбл"`, large title, share/copy link button with `interface-actions.share`, notification `copied`), sections: releases (`entity-names.releases` `"Релизы"` or non-music `"Не-музыкальные релизы"`), artists (`label-artists-list`), albums (`label-albums-list`); subpages:
  - `/label/:id/albums`: label albums list with header `page.label-albums-header` `"Релизы {labelName}"` or podcast header `page.label-podcast-header`, sort filter (`sort.select-filter` `"Выберите фильтр"`, `sort.sort-by-rating` `"По популярности"`, `sort.sort-by-year` `"По дате выхода"`), album cards/context menu/pin, loading/part-page reload, footer.
  - `/label/:id/artists`: `page.label-artists-header` `"Исполнители {labelId}"`, artist cards with context menu, pin/unpin, follow notifications, trailer, part-page reload, footer.
- `/mixes`, `/mixes/:navigationId` (`mixes/page`): header `entity-names.mixes` `"Миксы"` / `MixesPage`; `GenresPage`/`Genre` blocks with `MixCard` cards (stacked/radial cover collages, title, link), infinite/scroll list with shimmer 10 items, `SomethingWentWrong`, UnstableMusicScreen, footer; route query `navigationId` deep-links/scroll to tab/mix (route param handled in page query). Cards link to mixes/playlists and open web/playlist.
- `/entities/[blockType]/[blockId]` (`entities/page`): generic entity collection page for landing blocks; `BlockEntities`, `MixesGridMixCard`, `PlaylistCard`, `ArtistCard`, cards with play buttons, like/dislike, context menus, artist links, follow notifications, trailer; title is server block title? loading `content-is-loading`; footer; errors. Used for "show all" views of home/landing/artist blocks.

### 6.6 Podcasts/non-music routes (`/non-music`, category, editorial, collection, shelf)

- `/non-music` (`non-music/layout`, `non-music/page`): landing page `NonMusicPage` for Podcasts & Books; server skeleton blocks for audio/podcasts/books (categories, "Продолжить слушать", selected/editorial, new releases), tabs/filters, `WizardModal` for podcast/book preferences refresh (`wizard.*`), loading/error; shows `entity-names.podcasts-and-books` `"Подкасты и книги"`.
- `/non-music/category/:id`: category page `NonMusicCategoryPage` with category landing blocks / content lists; loading, errors.
- `/non-music/category/:id/albums`: `mixes.albums-list` list of albums/podcasts in category; loading, footer, errors.
- `/non-music/editorial/playlist/:categoryId`: editorial playlist page (same shared editorial playlist component as tag/kids/genre) with playlist header/cards, editor tools, Excel download notifications/errors, part-page reload, footer.
- `/non-music/editorial/album/:id`: editorial album page (album content/header, `entity-names.album`, loading, error, footer).
- Non-music album/detail semantics: podcast/audiobook/fairy tale variants of `CommonAlbumPage`: tabs `podcast.tab-about`/`podcast.tab-tracks`, `non-music.audiobook-tab-about`/`audiobook-tab-tracks`, season numbers, age limit, publishers, narrators/authors, `non-music.audiobook-list` aria, `podcast.episodes-list`/`last-episodes-list` aria, progress, `podcast.episode-added/removed...` notifications, shelf subscribe/unsubscribe, `podcast-errors.error-during-loading-podcast`, `non-music.continue-listen-landing-block-title`, `*.available-with-plus` floor/Plus gating, `page.podcasts-and-books`.

### 6.7 Kids routes

- `/kids` (`kids/layout`, `kids/page`): Kids landing `KidsPage` with `kids.for-kids` header; server landing skeleton `WEB_KIDS` blocks for kids playlists, albums, podcasts/fairy tales, editorial sections; `VirtualScroll`; wizard modal; loading `entity-is-loading`, error `error-load-wizard`; card/track items for kids with context menus.
- `/kids/category/:id`: kids category page with playlist/album blocks, tab `entity-names.artist`/`playlist` content per server; loading/error.
- `/kids/editorial/album/:id`: editorial kids album page (album cards/content, loading, part-page reload, errors, footer).
- `/kids/editorial/playlist/:id`: editorial kids playlist page (same editorial playlist tools/Excel errors/part-page reload/footer).
- Kids mode is gated by profile setting "Показывать раздел «Детям»" (`isChildModeEnabled`) and child content restrictions settings (see section 8); `collection/kids/*` are collection views for kids.

### 6.8 Concerts routes

- `/concerts` (`concerts/layout`, `concerts/page`): `ConcertsPage` with top carousel (`concerts.top-for-you` `"Топ для вас"`, `CONCERTS_TOP`), all-concerts feed (`concerts.all-concerts` `"Концерты для вас"`, `CONCERTS_FEED`), virtual grid cards with concert date/image/price/cashback/event kind, "Концерты рядом" (`concerts.concerts-nearby` `"Концерты рядом"`) and location selector; location dialog (`LocationDialog`, `LocationSelector`): title `concerts.details-title` `"Концерты"`? find-city input placeholder `concerts.find-city` `"Найти город"`, search field with reset, listbox `concerts.cities-list` `"Список городов"` with "Рядом" auto-detect (`concerts.nearby`), selected city, empty state `concerts.nothing-found` `"Ничего не нашли"` + `try-different-query` `"Попробуйте написать по-другому"`; onboarding tooltip `concerts.onboarding` `"Новый раздел с концертами ваших любимых артистов — кричим «браво»!"`; wizard modal for preferences; feed error `concerts.feed-error` `"При загрузке концертов произошла ошибка"`; loading `entity-is-loading`/`concert-is-loading`; footer; requires Plus/authorized nav condition.
- `/concert/[concertId]` (`concert/page`, layout): single concert page `PageHeaderConcert` with concert cover/image, title, date/venue/metro/map (`entity-names.map-url` `"Ссылка на Яндекс Карты"`, `metro-stations`), event kind `concerts.event-kind`/`about-event-kind`, price/buy (`payment.buy`, `payment.min-price`), cashback percent (`cashback-percent`), share (`interface-actions.share`), detail/more (`more-details`), similar/other concerts, footer; content restriction/explicit; error `concert-page-does-not-exist` `"Не нашли такой концерт"` + description `"Возможно, он уже прошёл или произошла ошибка"`; `concert/not-found` route; loading.
- `/concerts/details/[type]/[id]` (`concerts/details/page`): concerts details page (city/date selection / all concerts by artist/venue), tabs/calendar month list, concert cards with image/date/place/price/buy, loading, error/SomethingWentWrong/UnstableMusicScreen, footer.
- Artist `/artist/:id/concerts`: same feed/card with calendar months and artist header.

### 6.9 Editorial/special/other routes

- `/post/[promoId]` (`post/page`): editorial promo/post page `PostPage` with header cover/title/content, `PostAlbums`/`PostArtists`/`PostPlaylists` blocks (album cards, artist cards, playlist cards with context menus), loading shimmers `PostShimmer`, `SomethingWentWrong`, `UnstableMusicScreen`, explicit/child restrictions, footer.
- `/music-history` (`music-history/page`): "История" page: header `music-history.title` `"История"` with back control, tabs carousel by dates (`MusicHistoryTab` labels date via date formatter, 5 shimmer tabs), blocks per date (`MusicHistoryBlock`) of entity types: track (`CommonTrack`), album, artist, playlist, my wave (`music-history.my-vibe`), multivibe, search (`music-history.search` `"Результаты поиска"`), shuffle (`music-history.shuffle` `"Слушали вперемешку"`), query-to-vibe (`QueryToVibe*` with `entity-names.query-to-vibe-loading-*`), clips?; virtualized/tabbed history; context menus (`ShareVibeMenuItem`, `VibeContextMenuContent`, `MultivibeContextMenu`, pin/like/rename/share), play button with position, explicit mark, listening progress, artist links, album track modal, `something-went-wrong` error, empty title `music-history.empty-title` `"Тут найдётся всё, что вы слушали в последнее время"`, footer; works for authorized user.
- `/search/history` covered in §4.2.
- `/users` (`users/page`): empty page module (renders nothing); likely legacy/placeholder. `/users/[userId]/playlists/[kind]` (route chunk `users/playlists/page`) reads `userId`+`kind` query params and renders `PublicUserPlaylistsPage` (`n.S`): public user's playlist page with playlists list/cards, context menus, pin/like, loading, errors, unauthorized/not found states. Route table includes path `/users/[userId]/playlists/[kind]`.
- `/mymusic/downloads/tracks` covered §5.11; `/mymusic/favorite_tracks` legacy.
- `/muzmarket` (`muzmarket/page`): marketplace landing with `navigation.page-muzmarket` title, server landing skeleton/blocks, footer; mostly embedded web/advertising marketplace page with experiment gating.
- `/video` (`video/page`): route module is a thin wrapper (same code as root entry with `MainSuspenseLoader`) but loads video-related chunks? Actually page reuses modules `4292`/`6939` etc.; `video` likely opens fullscreen video player/deep link to clips (`fullscreenVideoPlayer` overlay) or external `video` page. In extracted app route page imports `4292` entrypoint; no dedicated screenshot text; treat as clip/video deep-link surface backed by fullscreen clip player (`6076` `FullscreenVideoPlayer*`) and clip cards; clip about modal `track-modal.clip-title` `"О клипе"`, share iframe.
- `/slides/user`, `/slides/kids`, `/slides/artist/:id`, `/slides/podcast/:id`, `/slides/special/:campaignId`: `SlidesWebView` pages loading server Slides content (`SlidesResource`) inside a specialized WebView/slide container; used for onboarding/promo campaigns (e.g. `/slides/special/wave_for_two`), artist/podcast/user/kids slides; no music controls besides shared layout unless slide content supplies. `/webview`: generic `WebView` product page (`WebNextWebView` experiment) for in-app embedded content; same special layout.
- `/landing-promo-preview`, `/promolanding/album/:albumId`, `/pay`, `/plus`: promo landing preview / playback landing / payment web-view pages, gated by `WebNextPromoLanding*`, `WebNextPlus*`, `WebNextWebView`, and used mainly from paywall/subscription CTAs; `/pay` and `/plus` are payment/paywall flows in a webview. `muzmarket`, `pay`, plus routes absent from exported HTML pairs were still in the route catalog and bundle map.
- `/login-status`: auth-callback diagnostic/redirect page used by desktop auth flow; no normal user UI.
- `/oauth`: technical auth/OAuth page layout with `common` bridge and window close, for Yandex OAuth/passport login; not product chrome (detailed in `01-shell-os-auth.md`).

### 6.10 Error, empty, loading and unavailable pages

- Route-level `not-found` files under most routes render `NotFound` (`4740`): navigation back/forward, `page-error.page-does-not-exist` `"Ничего не нашлось"` + description `"Попробуйте поискать в этом разделе"`; concert not-found variant `concert-page-does-not-exist` etc.
- `/unavailable` (`(errors)/unavailable/page`): `UnstableMusicScreen` experiment variant with image, title `page-error.unstable-music-screen-title` `"Музыка работает нестабильно"`, description `"...скоро зазвучим в полную силу!"`, button `page-error.listen-downloaded-content` `"Слушать скачанное"` when downloaded tracks exist, restart/reload controls; default variant `SomethingWentWrong` with array icon, title `error-messages.something-went-wrong` `"Что-то пошло не так"`, text and reload button `page-error.reload` / `try-to-reload-page` / `reload-page-button` `"Обновить страницу"` / `try-to-restart-app` / `restart-app-button` `"Перезагрузить"`; back control.
- Whole-page error patterns on product routes: `SomethingWentWrong` / `UnstableMusicScreen` with `restart-app-button` / `reload` / `listen-downloaded-content`; partial-block error toasts with `error-load-part-page` `"Не удалось загрузить часть страницы"` and `interface-actions.reload-part-page` `"Перезагрузить часть страницы"`; skeleton shimmers (`ENTITY_CARD_SHIMMER`, `Shimmer`, `AlbumTrackShimmer`, `CollectionPage*Shimmer`, etc.) while loading.
- Native preload failure load: main loads `music-application://desktop/unavailable.html` on connection errors (`index.js` did-fail-load, `01-shell-os-auth.md`).

---

## 7. Settings and preferences inventory

### 7.1 Renderer Settings page (`/settings`, SettingsPage chunk)

Layout: page header back button (disabled in offline mode) + title `page.settings` `"Настройки"`, `SettingsPage` root/container, list of rows (`Settings_item`), footer component (`Footer`). Custom `data-test-id`s: `SETTINGS_PAGE`, `SETTINGS_LIST`, `SETTINGS_SHORTCUTS_BUTTON`, `SETTINGS_SHORTCUTS_MODAL`, `SETTINGS_EQUALIZER_BUTTON`, `SETTINGS_EQUALIZER_BUTTON_DESCRIPTION`, `SETTINGS_AI_CONTENT_REDUCTION_BUTTON`, `SETTINGS_CONTENT_RESTRICTION_TOGGLE`, `SETTINGS_PREFERENCES_BUTTON`, `SETTINGS_KIDS_BUTTON`, `OFFLINE_MODE_TOGGLE`, etc.

Rows in exact render order and gating:

| # | Row / control | Exact strings | Values / behaviour / storage |
|---:|---|---|---|
| 1 | Offline mode toggle (`WithOffline`/`slam.isActive` check) — only `hasPlus && !isActive` | `offline.offline-mode` = `"Офлайн-режим"`; description `offline.offline-mode-description` = `"Слушайте скачанное без интернета"` | Switch; `slam.setOfflineMode(e)`; persisted key `offlineMode`; when enabled shows toast `offline.offline-mode-enabled` `"Офлайн-режим включён"`; disables search/navigation (except library/downloads); offline playback/error `offline.no-internet-connection` `"Нет интернета"`; offline mode with Plus/available download catalog. |
| 2 | Clear memory button (with `hasPlus`, regardless offline) | `offline.clear-memory` = `"Очистить память"`; opens modal with image, `offline.clear-memory-description` = `"Удалим только скачанное и кэш. Это не повлияет на ваши рекомендации и лайки"`, button `interface-actions.clear` = `"Очистить"`, close `interface-actions.close`; on success closes modal + notification `offline.memory-cleared` `"Память устройства очищена"` | `offlineCache.clearAll()`; clears downloaded tracks + cache only; persisted downloads/cache. |
| 3 | Lite version toggle — only if `isLiteVersionModeAvailableForToggle` | `lite-version.title` = `"Включить lite-версию"`; description `lite-version.description` = `"Визуальные эффекты и анимации будут загружаться в облегчённом формате"` | Switch; `settings.setLiteVersionMode(ENABLED/DISABLED, true)`; persisted `liteVersionMode`; when auto-detected low animation FPS, shows notification `lite-version.notification-title` `"Включена lite-версия"` with link `lite-version.go-to-settings` `"К настройкам"` (`4449` module 47749). |
| 4 | Equalizer row — if `equalizer.isAvailable && !isMobile` | `equalizer.title` = `"Эквалайзер"`; description is dynamic `equalizer.enabled` `"Включен"` / `equalizer.disabled` `"Выключен"`; opens equalizer modal (`EQUALIZER_MODAL`) with title `"Эквалайзер"`, close `interface-actions.close`; inside enable toggle `equalizer.enable` `"Включить"` | See §7.2. |
| 4a | Crossfade row — only when `WebNextCrossMediaPlayer` experiment is on | `settings.crossfade` = `"Плавные переходы между треками"` | Switch; default sonata state `isCrossFadeEnabled: true`; stored boolean `crossFadeMode` (read via `localStorage.get(CrossFadeMode)` before initial override on Settings page `useLayoutEffect`); updates `sonataState.setCrossFadeMode` and audio engine `isCrossfadeEnabled.value`; persists via storage list `nh` (`[ymPlayerQuality, ymPlayerShuffle, ymPlayerPrevVolume, ymPlayerVolume, ymPlayerRepeatMode, crossFadeMode]`); no extra description. |
| 5 | AI content reduction — experiment `WebNextAIContentReductionSetting` | `settings.ai-content-reduction` = `"Меньше ИИ"`; description `settings.ai-content-reduction-description` = `"В рекомендациях будет реже встречаться музыка, созданная с помощью ИИ"` | Switch; `user.setSettings({ aiContentReductionEnabled: e })` server-backed; error toast `error-messages.error-during-action` if API fails; no local key. |
| 6 | Content restriction for children — experiment `WebNextChildContentRestrictions` | `settings.restrict-content-for-children` = `"Ограничить контент для детей"`; description `settings.restrict-content-for-children-description` = `"Музыка, подкасты и книги с пометкой {mark} не будут включаться"`; `{mark}` rendered as `ExplicitMarkIcon variant exclamation` (`extra-explicit.explicit-mark` `"Контент не подходит для детей"`) | Switch; `settings.setContentRestrictionEnabled`; local storage `contentRestrictionEnabled`; changes child restriction mode in content restriction handling; restriction dialog title `extra-explicit.child-restriction-title`, description, open settings button; explicit content `confirm-unsafe-*` for albums/artists/tracks/podcasts/audiobooks/clips/tracks, `reject-unsafe-entity` `"Не буду слушать"`. |
| 7 | Preferences wizard button (`WithOffline` fallback) | `settings.preferences` = `"Уточнить предпочтения"`; description `settings.preferences-description` = `"Если ваши музыкальные предпочтения поменялись, уточните это здесь"`; disabled when wizard not available (`x.isAvailable` false) | Opens wizard session (`wizard.openSession`, full-screen modal `WIZARD_MODAL` `wizard.modal-title` `"Выберите любимых исполнителей"`, `wizard.modal-text` `"Это поможет получить более точные и интересные рекомендации"`, progress text, genre filter tabs, artist cards grid; button text changes `wizard.button-tune` `"Настраиваем под вас"` / `wizard.button-little-more` `"Осталось чуть-чуть"` / `wizard.button-one-more` `"Еще один, и всё"` / `wizard.button-done` `"Готово"` per `remainingLikesToFinish`; ESC `CLOSE` finishes wizard instead of plain close, `escapeKey: false`; error `error-load-wizard` `"Произошла ошибка. Возвращайтесь к выбору исполнителей позже."`). |
| 8 | Show kids section — experiment `WebNextDisableKids` off | `settings.show-child-section` = `"Показывать раздел «Детям»"` | Switch; `user.setSettings({ isChildModeEnabled: e })` server-backed; error toast `settings.failed-to-change-child-mode` `"Не удалось изменить настройки приватности"`; controls Kids nav entry. |
| 9 | Shortcuts button | `settings.shortcuts` = `"Горячие клавиши"` | Opens center `fitContent` modal `SETTINGS_SHORTCUTS_MODAL` with title `"Горячие клавиши"`, close button `SETTINGS_SHORTCUTS_MODAL_CLOSE_BUTTON` (`aria-label "Закрыть"`), list built from shortcut table §7.3; `overlayColor:"full"`; no persistence. |
| 10 | Player type / custom player thumb (`Вид плеера`) — desktop only (`!isMobile`) | `branded-player.player-type` = `"Вид плеера"` | Row of option cards with thumbnails; default (`branded-player.default` `"Стандартный"`), plus `branded-player.duck` `"Уточка"`, `branded-player.car` `"Машинка"` from `CustomPlayerThumbEntity` types `DEFAULT`, `DUCK`, `CAR`, `BRANDED`; selecting non-default custom thumb for non-Plus opens paywall modal; persisted `selectedThumbId`/`CustomPlayerThumbConfig`; currently selected uses `aria-pressed` and `button_selected`. |
| 11 | About app button (always shown with version description) | `settings.about-app` = `"О приложении"`; description `desktop.app-version-short` = `"Версия {version}"` | Opens center modal `aboutAppModal`: title `"О приложении"`, list of links (open new tab): `footer.links-copyright-holders` `"Правообладателям"` → `https://yandex.<tld>/support/music/performers-and-copyright-holders.html?lang=<lang>`, `footer.links-terms` `"Пользовательское соглашение"` → `https://yandex.<tld>/legal/music_mobile_agreement?lang=<lang>`, `footer.links-recommendation-rules` `"Правила рекомендаций (РФ)"` → `https://music.yandex.<tld>/legal/recommendations/ru/#music`, `footer.links-help` `"Справка"` → `https://yandex.<tld>/support/music/index.html?lang=<lang>`; disclaimer block use `footer.disclaimer-content` (RU with footer experiment) or `footer.explicit-content`/`about-app.explicit-content`; app name `about-app.app-name` `"Яндекс Mузыка"` (note typo M in catalog), version `desktop.app-version-short`, branch `desktop.app-revision` = `"Код {revision}"` from `musicDesktop.runtime.branch`. No privacy policy link in About modal (privacy policy appears in footer links). |
| 12 | Footer | `footer.*` links: `footer.links-copyright-holders`, `footer.links-terms`, `footer.links-recommendation-rules`, `footer.links-help`, `footer.links-privacy-policy` `"Политика конфиденциальности"`, `footer.links-help` `"Справка"`, `footer.yandex-music`, `footer.yandex-project`, disclaimer/explicit text | Standard links/footer component at bottom of every scroll page. |

**Not present as settings rows in 5.133.2** (verified by catalog and settings chunk): theme/language (in profile menu), volume/quality (player bar), sleep timer, bedtime timer, notifications toggle, tray/autostart toggle, window close behavior, hardware acceleration, download quality separately, cache size/clear cache button (only "Очистить память"), equalizer presets inline (the modal), crossfade duration slider, explicit lyric toggle, accessibility font-size, network proxy/DNS, spellcheck, zoom, developer mode/debug panels, plus subscription manage list (linked from profile/paywall), kids content PIN (no PIN found; child settings are server account toggles).

### 7.2 Equalizer and quality details (`7006`, `L`)

- Equalizer state (mobx-like model in `L`):
  - `isEnabled` (default from storage; false if absent), `isAvailable` (set by audio engine — only when equalizer available; requires browser/audio support `isSafari`/iOS excluded), `currentPreset` default `{ id: DEFAULT, preamp: 1, frequencies: all 0 }`, `customPreset` separate.
  - 10 frequency bands: **60, 170, 310, 600, 1000, 3000, 6000, 12000, 14000, 16000 Hz**, each slider range **−12…+12 dB**, step **0.1 dB** (`Equalizer_frequency-label`: below 1 kHz value e.g. `60`, ≥1 kHz `3k`/`12k`/`16k`; amp labels `12dB`, `0`, `-12`).
  - Preamp slider range **0.5…1.5**, step 0.1, label `equalizer.preamp-level` `"уровень"`.
  - Presets (enum values): CUSTOM `"Своя настройка"`, DEFAULT `"По умолчанию"`, CLASSICAL `"Классическая музыка"`, CLUB `"Клубная музыка"`, DANCE `"Танцевальная музыка"`, BASS_BOOST `"Усиление НЧ"`, BASS_AND_TREBLE_BOOST `"Усиление НЧ и ВЧ"`, TREBLE_BOOST `"Усиление ВЧ"`, SPEAKERS `"Колонки ноутбука"`, LARGE_HALL `"Большой зал"`, CONCERT `"Концерт"`, PARTY `"Вечеринка"`, POP `"Поп"`, REGGAE `"Регги"`, ROCK `"Рок"`, SKA `"Ска"`, SOFT `"Мягкое звучание"`, SOFT_ROCK `"Софт-рок"`, TECHNO `"Техно"` (19 presets including CUSTOM/DEFAULT; exact per-band curves present in `L` preset table).
  - Preset dropdown (`EQUALIZER_PRESETS_DROPDOWN`) changes current preset and keeps last preset; moving a band/preamp creates/edits CUSTOM preset and stores `lastPresetId: CUSTOM`; preset with no changes leaves other preset id.
  - Persistence in `localStorage` key **`EqualizerConfig`** `{ isEnabled, customPreset, lastPresetId, version: "6" }`; if stored version ≠ `"6"`, key is removed/migrated fresh. Toggling enabled saves `isEnabled`. Loading uses `loadPresets` on mount. Audio engine applies preset/enable when state changes (`sq` effect in `L`).
  - Equalizer is shown in two places: centered modal from Settings (`EQUALIZER_MODAL`, title `"Эквалайзер"`, enable toggle `equalizer.enable` `"Включить"`), and as a collapsible inline panel in the quality settings popover/footer (`Equalizer_*`), with title `"Эквалайзер"`, `isExpanded` etc.; `enable-equalizer`/`disable-equalizer` labels are aria labels for its toggle (`"Включить эквалайзер"` / `"Выключить эквалайзер"`).
  - Preset curves and built-in values are in `L` (`s$` map); these are exact product data if needed.

- Quality settings popover (player bar gear, `7006` module `58292`/`24437`):
  - types `HIGH_QUALITY`, `BALANCED`, `EFFICIENT`; default sonata state quality `BALANCED` (Оптимальное). Labels/descriptions above; each option shows check icon when selected; role `option`, `aria-selected`.
  - Selection calls `quality.setQuality` and persists to storage `ymPlayerQuality` with `{expires:365}`; toast `notifications-info.quality-changed` with value lowercased `"Включено превосходное качество звука"` etc. plus action button "Изменить" (`58084`); for unauthorized/mobile shows login popover (`changeQuality` variant); non-Plus sees subscription popover.
  - The old settings page row is absent in desktop; quality control lives in player bar gear and in fullscreen player context? (fullscreen controls use same quality menu via player settings button? yes `tL.p$` settings button with quality menu).
  - Equalizer availability only desktop (`!isMobile && equalizer.isAvailable`).

### 7.3 Keyboard shortcuts (renderer, `L` ShortcutsProvider + Settings modal)

Official table (`settings/page` `eh`/`eN`, `L` shortcut store uses `event.code`, not `key`):

| Action | Keys (alternative) | Notes |
|---|---|---|
| Play / pause | `K` | `TOGGLE_PLAY`; prevented on keydown; not repeatable; ignored while typing |
| Mute / unmute | `M` | `TOGGLE_MUTE`; toggles between current/prev volume via `(b.d)` helper; not repeatable |
| Skip forward / rewind | `→` or `L` / `←` or `J` | `SLIDE_FORWARD` / `SLIDE_BACKWARD`; calls `slideForward(2)` / `slideBackward(2)`; repeatable true |
| Volume up / down | `↑` / `↓` | `INCREASE_VOLUME` / `DECREASE_VOLUME`; ±0.05 exponent volume; repeatable true |
| Like | `F` | `LIKE`; only if authorized and not generative/restricted; not repeatable |
| Dislike | `D` | `DISLIKE`; same gating |
| Next track | `N` | `MOVE_FORWARD`; checks `context.availableActions.moveForward`; repeatable |
| Previous track | `P` | `MOVE_BACKWARD`; restart if >3s handled by playback; repeatable |
| Repeat cycle | `R` | `TOGGLE_REPEAT` |
| Shuffle toggle | `S` | `TOGGLE_SHUFFLE` |
| Fullscreen player | `W` | `TOGGLE_FULLSCREEN_PLAYER`; not listed with Ctrl; only when player context supports |
| Close | `Escape` | `CLOSE`; used for modals/popovers/fullscreen/panels; in wizard modal custom listener calls finish wizard instead of close; in sync-lyrics/lyrics not necessarily close |

Guard logic (`L` class `p.handle`):
- Listener groups per context: `MAIN`, `TRAILER`, `VIDEO_PLAYER`, `IMAGE_SLIDER`, `PROMO_LANDING`; actions map to `{ repeatable?, handler? }`; `MAIN` has all 14 actions, other contexts have same base set. Contexts can disable/enable groups or specific actions (e.g. fullscreen player open disables some, modal open disables, callbacks registered by components). Only one handler per action per group; components add/remove listeners in effects.
- Ignored when event target is `contenteditable`, `INPUT` (except range), `TEXTAREA`, `SELECT`, `OPTION`; arrow keys on range inputs are also ignored (native range behavior). Other shortcut keys on non-range inputs are not triggered.
- Modifier keys in `Shortcut` model (`ctrlKey`,`shiftKey`,`altKey`,`metaKey`) can be configured but shipped table uses none; matching compares recorded booleans to event booleans, so Cmd/Ctrl/Shift/Alt combinations do **not** fire single-letter shortcuts; `e.preventDefault()` on handled shortcut; `repeat` ignored unless action repeatable.
- No native global shortcuts; shortcuts active while Electron window focused. Media Session handles OS media keys (see §3.2). Double-click / right-click not shortcuts.
- Settings modal merely displays keys as text in order: Play/pause, Mute, Skip forward, Rewind, Volume up, Volume down, Like, Unlike, Repeat, Shuffle, Next, Previous, Fullscreen; `shortcuts.or` `"или"` between alternatives.

### 7.4 Other persisted UI/player state (storage key enum `15253`)

Storage wrapper keys (renderer `containerStorage`/`LocalStorage`; `O.c`):
`theme` (`expires:180`), `AllowAnalyticsLogs`, `navbarCollapsed`, `sessionHistoryState`, `Session_id`, `ymPlayerRepeatMode`, `ymPlayerVolume`, `ymPlayerPrevVolume`, `ymPlayerShuffle`, `ymPlayerQuality` (`expires:365`), `ymUid`, `yandex_login`, `yandexuid`, `oauth`, `oauthState`, `forcedLoginAttempt`, `forcedLoginSuppressed`, `ArtistDonationButtonOnbordingShowed`, `TrailerButtonOnbordingShowed`, `ConcertsTabOnboardingShowed`, `SavedUserLanguage` (from i18n module `42824`), `ExEx`, `contentRestrictionEnabled`, `EqualizerConfig`, `EnableMetricsPluginDebugMode`, `PlayerMetricsExportIntervalSeconds`, `EnableYnisonMetricsDebugMode`, `overwrittenExperiments`, `isServiceWorkerCacheEnabled`, `offer`, `offlineMode`, `navbarDownloadBarIsHidden`, `offlineDegradation`, `desktopPaywall`, `liteVersionMode`, `downloadMobileApp`, `mainPageEntryPointPlayedAnimations`, `hideDeeplinkAndOnelink`, `ynisonDeviceId`, `crossFadeMode`, `CustomPlayerThumbConfig`, `buySubscriptionParams`, `EnableCrossfadeDebugMode`, `EnableBurstDebounceDebugMode`, `concertLocation`, `wizardRefresh`.

Additional in-memory/server-backed UI state: `selectedThumbId` default, `user.settings` server values (`isChildModeEnabled`, `aiContentReductionEnabled`, `contentRestrictionEnabled`), `sonataState` defaults (quality BALANCED, repeat NONE, shuffle false, `isCrossFadeEnabled: true`, `canChangeRepeatMode: true`, `canShuffle: true`), queue state, fullscreen open/sync lyrics/queue modes, Vibe meta/settings, pins collection, search history, music history, offline downloaded state.

---

## 8. Context menus

Context menus in official app are opened by the explicit `⋯` / "Контекстное меню" button (and via `onShow` popover, not browser right-click; no `contextmenu` event binding found in shared chunks). Each item has `role="menuitem"`/`menuitemcheckbox`/`option`, icons, disabled states when anonymous or unavailable, and `data-test-id`s from the `CONTEXT_MENU_*` enum. Shared submenu shell (`PopoverWithActions`/`ContextMenuWithCheckItem`) supports submenu nesting, searchable lists, virtualized lists, and checkmark submenu items.

### 8.1 Track context menu (`467`)

Conditions in parentheses; order as rendered:

1. **UGC label** (`ugc.track-description` `"Этот трек можете слушать только вы"`) for UGC tracks on mobile.
2. **Editorial tools** (`interface-actions.editorial-tools` submenu if `WebEditorsFeatures`): navigate to admin, show majors/genres/duplicates (playlist context variants).
3. **Mark listened / mark non-listened** (`interface-actions.mark-listened` `"Отметить прослушанным"` / `mark-non-listened` `"Отметить непрослушанным"`; for episode/audiobook/podcast tracks where applicable).
4. **Like / Unlike** (`interface-actions.like` `"Нравится"`, `NOT_LIKED` toggled state; disabled anonymous).
5. **Trailer** (`entity-names.trailer` if `track.trailer.isAvailable`, disabled/unavailable cases; opens trailer video modal/player, `trailer.*` labels: `trailer.button-aria-label` `"Запустить трейлер"`, `trailer.close` `"Закрыть трейлер"`, `trailer.listen-full-version` `"Слушать полностью"`, `trailer.navigate` `"Перейти"`, `trailer.not-found-*`, `something-went-wrong-description`).
6. **Play next** (`play-queue.play-next` `"Играть следующим"`, icon playNext, disabled anonymous; hidden when current context already playing? `tZ=!tN && eQ`).
7. **Play last** (`play-queue.play-last` `"Добавить в конец очереди"`).
8. **Sync lyrics toggle** (`interface-actions.open-sync-lyrics` `"Включить текстомузыку"` or `hide-sync-lyrics` `"Скрыть текстомузыку"` when already in sync mode; only if track `isSyncLyricsAvailable`, authorized gating).
9. **Delete from queue** (`play-queue.delete-from-queue` `"Удалить из очереди"`, bucket icon; only when opened from queue overlay).
10. **Dislike / Undo dislike** (`interface-actions.do-not-like` `"Не нравится"`, role menuitemcheckbox; not for non-music? `tX` applies).
11. **Add to playlist submenu** (`playlist-actions.add-track-to-playlist` `"Добавить трек в плейлист"`; enabled when `isAddToPlaylistAvailable`; opens search input + list + "Новый плейлист" create action; `TRACK_SUBMENU_SEARCH_INPUT`/`TRACK_SUBMENU_ADD_PLAYLIST_BUTTON`).
12. **Lyrics** (`interface-actions.open-lyrics` `"Показать текст песни"`, `CONTEXT_MENU_LYRICS_BUTTON`; only if `isLyricsAvailable && !isSyncLyricsMode`, disabled anonymous; opens track lyrics modal).
13. **Share submenu** (`interface-actions.share` `"Поделиться"`, submenu items `interface-actions.copy-link` `"Скопировать ссылку"` with chain icon and `interface-actions.copy-iframe` `"HTML-код"` if entity id and variant not ARTIST/CLIP; notification `track-link`/`playlist-link`/etc. + `copied`; opens `share` iframe modal if HTML code clicked: `share.iframe-modal-title` `"Настройте размер и скопируйте код на сайт"`, `share.iframe-editor-width/height/code/preview`, `share.iframe-copy` `"Скопировать"`, `share.iframe-listen` `"Слушайте {html} на Яндекс Музыке"`, toast `html-code-copied`).
14. **Listen on other platforms** (for album-backed tracks with `mainAlbum.url`: `entity-names.album` + external streaming link, `album.external-streamings-title` `"Послушать на других площадках"`).
15. **Go to artist(s)** submenu (`interface-actions.navigate-to-artist` `"Перейти к исполнителю"` / `artists`; submenu of track artists, artist context menu entries; if many artists).
16. **Go to album / liked album** (`interface-actions.navigate-to-album`? track context uses album link/`entity-names.album` action; for liked album toggles like; album item action).
17. **UGC description** (if UGC and mobile -> `ugc.track-description`, not menu item but label).
18. **Navigate to clip** (`non-music.navigate-to-clip` `"Перейти к клипу"`, `TRACK_CONTEXT_MENU_NAVIGATE_TO_CLIP_BUTTON`; if track has `clipIds` and client supports clips).
19. **Download offline** (`offline.download` `"Скачать"` / `offline.stop-downloading` `"Остановить скачивание"` / `offline.delete-from-device` `"Удалить с устройства"`; requires `hasPlus && isAvailableForDownload` and offline feature; shows progress icon `offline.downloading-progress` `"{value}%"`; toasts `offline.track-downloaded`/`track-download-error`).
20. **Remove from playlist** (`playlist-actions.remove-from-playlist` `"Удалить из плейлиста"`, bucket; only on playlist page and user can change).
21. **About track** (`track-modal.title` `"О треке"` / `track-modal.podcast-title` `"О выпуске"` / `track-modal.audiobook-title` `"О главе"`; info icon `TRACK_CONTEXT_MENU_ABOUT_TRACK_BUTTON`; opens track modal with cover/name, album, credits/about, similar tracks `track-modal.similar-tracks` `"Похожие треки"`, lyrics block, etc.; `track-modal.source`, `track-modal.genre`, `track-modal.content-rating` for other variants).
22. **Report problem** (`interface-actions.report-problem` `"Сообщить о проблеме"`, complain icon; experimental `WebNextTrackComplaintForm`).
23. Additional conditional items: **Trailer/Mark listened/etc. for podcasts/book episodes** (`mark-all-listened` in list headers; `track-modal.*` variants); **UGC edit** (`CONTEXT_MENU_UGC_EDIT_BUTTON` opens `ugcTrackEditModal`, `ugc.close-edit-popup`, `ugc.editing-failed`); **Play from queue**; **Remove/queue** as above.
- Menu header/empty states/aria: `data-test-id` `TRACK_CONTEXT_MENU`, aria-label `interface-actions.context-menu` `"Контекстное меню"`.

### 8.2 Playlist context menu (`3315`, see §6.3)

Items: editorial tools submenu, add tracks to playlist submenu (for copy, with "Новый плейлист", search, virtualized playlist list, notifications/errors), pin/unpin, like/unlike (unless favourite playlist), trailer, My Wave by playlist / play vibe, play next, play last, share submenu, delete playlist, privacy checkbox. `aria-label interface-actions.context-menu`; `wrapperClassName`; `data-test-id` `PLAYLIST_CONTEXT_MENU` etc.

### 8.3 Album context menu/cards (`79`, `7010`)

- Album cards/list contexts (`ALBUM_CONTEXT_MENU_*`): play/pause (primary), like, pin/unpin, trailer, more menu (play next/last when current context differs, share/copy link, download offline, go to artist, open album, add to playlist? album context menu implementation uses shared header controls + `t9` Play next/last and album card menu `X.x` with `Variant CARD`; album page header has full controls + context menu). Notification keys `album-added-to-collection`, `album-pinned-in-menu`, etc.; actions use same track/album toggles; content restriction handling.
- Album track list context = track context menu.
- Album card menu includes `entity-names.album`/`track-modal.album-heading` etc. accessible labels; artist cards have artist context menu.

### 8.4 Artist context menu / artist cards

- ArtistCard on hover shows like heart, play/pause, more menu (`interface-actions.context-menu`/`context-menu-artists`), pin button, explicit mark; context menu actions: like/unlike (collection), pin/unpin, share/copy link, play, go to artist, trailer; notifications `artist-added-to-collection` `"Исполнитель {entity} добавлен в {коллекцию}"`, `artist-pinned-in-menu` `"Исполнитель {entity} закреплен в боковом меню"`, `artist-available-in-recommendations`; pinned/unpinned across artists/albums/playlists/waves.
- `SeparatedArtistsWithContextMenuDesktop` splits multiple artists in a track row into individual artist menu items.

### 8.5 Vibe / My Wave context menu (`4292`, `L`)

- Track context menu in Vibe/player-like `VIBE_CONTEXT_MENU` (`VIBE_CONTEXT_MENU_BUTTON`) contains:
  - shuffle (`player-actions.shuffle` `"В случайном порядке"` / `player-actions.mix` `"Перемешать"` icon when vibe context; toggles mix/shuffle);
  - repeat action (`player-actions.repeat-action` `"Повторять"`, cycles context/one/none; `aria-label` repeat state via `player-actions.repeat`/`repeat-context`/`repeat-one`);
  - sync lyrics toggle (`interface-actions.open-lyrics` `"Показать текст песни"` label used in Vibe context menu toggle; if available);
  - track actions (`tq` component: like, dislike, add to playlist, share, go to track/album/artist?);
  - audio quality (`player-actions.audio-quality` `"Настройки звука"` item);
  - separator/end items: pin/unpin My Wave (`interface-actions.pin-my-vibe` `"Закрепить Мою волну"` / `unpin-my-vibe` `"Открепить Мою волну"`), My Wave by track/album/artist/playlist (`vibe-actions.vibe-by-*`), share vibe (`multivibe`/share `shared-vibe`, NDA label), navigate to track etc.
- On `/` Vibe page, `VibeContext` has reset context button (`vibe-actions.reset-settings` aria `"Сбросить настройки Моей волны"` / `interface-actions.reset-context` `"Сбросить {context} и включить Мою волну"`), pinned icon, settings button (`vibe-actions.aria-label-settings` `"Настроить Мою волну"`, opens settings sheet); `PlayButton` toggles wave (`vibe-actions.aria-label-play`/`pause` `"Воспроизведение Моей волны"` / `"Пауза Моей волны"`).
- Shared vibe modal (`shareId`): title, description `shared-vibe.modal-description` `"Слушайте Мою волну и сохраняйте её в Коллекцию"`, buttons `player-actions.listen` `"Слушать"` and `interface-actions.add-to-collection` `"Добавить в Коллекцию"` / `interface-actions.go-to-collection` `"Перейти в Коллекцию"`; unavailable state `shared-vibe.unavailable-title` `"Эта Моя волна более недоступна"` + `unavailable-description`; promo/NDA badge; notification link copied `shared-vibe.link-successfully-copied`.
- **Pins context menu**: Pins list items have context menu via `Pin_contextMenu` / `PinItem_contextMenu`: pin/unpin entity through context menu, open entity, remove pin; notifications `entity-pinned-in-menu`/`unpinned`, per-type pin notifications (`album-pinned-in-menu`, `artist-pinned-in-menu`, `playlist-pinned-in-menu`, `podcast-pinned-in-menu`, `my-vibe-pinned-in-menu`, `audiobook`, `fairytale`); translations exist for all.
- **Queue row context**: track context menu variant with delete from queue; queue has drag handle, remove bucket control? yes `isRemoveAvailable`/`handleRemove`.

### 8.6 Other menus / popovers

- **Share / iframe modal**: sharing track/album/artist/playlist/clip/label/concert via copy link / HTML iframe; notification shows entity name + `"скопирована"`; link texts `notifications-info.track-link` etc.
- **Add to playlist submenu** (shared track and playlist variant): `SearchPlaylistInput`, create playlist, virtual list; for playlists (add all tracks from one playlist to another) `interface-actions.add-tracks-to-playlist` and notifications `added-tracks-to-playlist`, `already-added-tracks`, error `playlist-errors.failed-add-tracks-to-playlist`.
- **Artist context menu** / **separated artists**: `SeparatedArtistsWithContextMenuDesktop/Mobile`, artist menu entries.
- **Podcast/episode list headers**: `mark-all-listened` `"Отметить всё прослушанным"`, `mark-all-non-listened` `"Отметить всё непрослушанным"`, `subscribe`/`subscribed`, `shelf-subscribe`/`unsubscribe`.
- **Filter/sort menus**: label album sort (`sort.select-filter`, `sort-by-rating`, `sort-by-year`), playlist filters chips, quality menu.
- **Profile/auth menu**: logout, logout master, settings, report bug, account action, user item, language and theme selectors (`profile` menu is external Yandex `User` widget, not in first-party chunks; its callbacks and locale/theme props are in `430`).

---

## 9. Pointer, scroll, drag/drop, dialogs and interaction rules

### 9.1 Hover/focus/click targets

- Hover reveals action overlays on cards/rows: play circle on covers, like/pin/context menus, fullscreen button on player cover, queue/lyrics/settings/volume on player, fullscreen controls on mouse move (hide after 1.5s), sync lyrics controls auto-hide after 3s, carousels show arrows on hover (desktop) and hide when at edges or content fits.
- Row click behavior:
  - **Track row**: main click on row/play cell plays/queues context (`playContextParams` with context type/id, queue index, entitiesData); explicitly clicking play button toggles current track; clicking title/artist navigates to track/album/artist (links intercept navigation; saves query params); like/dislike buttons stop propagation; context menu button stops propagation and opens menu; clicking cover play button triggers play; row has accessible label and keyboard activation; current playing track highlighted with animated `PlayingAnimation` bars / play-pause state, explicit mark, duration, secondary color support, lightning badge (`withLightning` for popular/trending), `BackgroundProgressBar` perhaps.
  - **Entity cards** (album/playlist/artist/clip/vibe/mix): cover click opens entity/track page or player; hover play button plays entity (play icon / pause for current); like/pin/context menu overlays; card title link; explicit mark; availability (unavailable/Plus) states; `HoverSettings` delay 1s tooltips (`tooltip` custom meta).
- **Keyboard focus**: buttons are real `<button>`s/links with aria labels, tab focus, `aria-pressed`, `role=option/menuitem/menuitemcheckbox/tab`, `focusableWhenDisabled` for disabled sonata prev/next so focus remains; modal focus trap/restore; Escape closes via modal; wizard custom Escape behavior. (Not all custom components audited here; a11y is partial in official too.)

### 9.2 Seek, volume, wheel, drag

- **Seek**: `ChangeTimecode` slider with deferred mode: visual preview while dragging (`setProgress` deferred, `mode:"deferred"`), click/drag; `aria-valuetext`; `withTimecode` tooltip labels; `ChangeTimecodeBackground` progress wash; fullscreen + mobile variants; keyboard arrow seek when slider focused; touch move supported (`onTouchMove`); disabled when no track/duration.
- **Volume**: vertical slider `step .01`, mouse wheel over slider/button changes ±0.01 per event (clamped rounded 2 decimals); click speaker toggles mute/unmute restoring previous volume; `setExponentVolume`; hides on window blur/document hidden; mobile/horizontal variant used in clip player.
- **Scroll**: 
  - Page content scroll: wheel/trackpad scrolling, virtualized lists (track lists, grids, mixed blocks, queue, pins) with overscan; sticky headers/tabs with header threshold; infinite pagination when reaching bottom (`endReached`, page loaders); scroll position stored/restored via session history state; scroll to top on tab/filter change; smooth scroll for section links/landing anchors; custom scrollbar CSS hiding/short thumb; scroll wheel over sliders/volume adjusts values (not page) when target slider handles wheel; fullscreen queue scroll auto-centers current track and updates on track index change; modal scroll locking (`lockScroll` except mobile quality).
  - Sidebar pins/pins list scroll when `>=3` items; sidebar is scrollable container between nav and profile; collapse/expand animation.
- **Drag and drop**:
  - Queue: dnd-kit sortable list (56 px rows), reorder with live transform CSS vars and 0.6s transitions, keyboard drag support? dnd-kit sortable keyboard sensor default; drag handle/`DragAndDropIcon`. `WebNextPlayQueueDnD` gate; move updates order in sonata store.
  - Playlist track reorder on editable playlists: `PlaylistPageDnDList`, `handleRemove`, drag overlay; keyboard move flow: press Enter/Space to pick up, arrows to move, Enter/Space to commit, Escape to cancel; live screen-reader instructions exact strings in `drag-and-drop.playlist-*`; server update via `changePlaylist` operation MOVE; failure toast `drag-and-drop.failed-to-move` `"Не удалось переместить трек"`.
  - Collection playlists reorder: dnd-kit `CollectionPlaylistsDnD`, accessible handle label `drag-and-drop.collection-playlist-drag-handle` `"Перетащить плейлист {playlistName}."`, live instructions/over/saving/success/cancel/error messages; updates playlist order via API.
  - Touch swipe/mobile: carousels and `WheelDesktop`/`WheelMobile` swipe, fullscreen player swipe/drag, queue bottom sheet swipe on mobile, Vibe swipe artists, `useSwipeable` handlers in Vibe settings sheet (mobile bottom sheet 88vh).
- **Text input**: search input validates/cleans; clears with reset button; pressing Enter submits/updates query; Escape clears focus; Q2V input debounced; search history request on authorized; detail/playlist search input filters in-place; wizard etc.

### 9.3 Modals, sheets, dialogs inventory

Official uses a modal system (`Modal`/`Popover` components; sizes `fitContent`, `fullscreen`, `default`; placements center/right; overlay colors transparent/full; close button accessible label `interface-actions.close`; `closeOnOutsidePress`, `escapeKey`, `enableSwipe` mobile, focus trap, portal). Observed dialogs/overlays:

| Dialog / overlay | Key labels / purpose |
|---|---|
| Fullscreen player (`FULLSCREEN_PLAYER_MODAL`) | Poster, metadata, seek, controls, queue/lyrics split modes, close arrow-down |
| Queue overlay (`PLAY_QUEUE`) | Now playing / next in queue, DnD, vibe block |
| Sync lyrics | Fullscreen lyrics with lines, counter, footer authors/source |
| Track/album/artist/clip/about modals | Track modal (`track-modal.*`: about track, about episode/chapter, about clip, about concert; lyrics; similar tracks; album heading; credits/genres/rating/source/read more); artist about modal with image slider stats/links; clip about modal; concert about; image slider modal (`image-slider-modal`, counter, prev/next, close, slides); artist covers view |
| Paywall / Plus | `PaywallModal` fullscreen header w/ close (`PAYWALL_MODAL`, `PAYWALL_MODAL_CLOSE_BUTTON`), paywall tabs/sections (`music-part`, `plus-part`, `kinopoisk-part`, `books-part`, `other-services`, `family offer`, FAQ, terms links, benefits lists, footer); buy subscription bottom sheet (`listen-without-restrictions`, one-click offer, `already-in-plus`, alice/projects links); `CrackdownModal` (`crackdown.title` `"Музыка без ограничений"`, description, paywall); `FutureFeature`/download mobile app modal; `CommunicationModal`; `DisclaimerModal`; `FamilyInvite` modal (accept/reject/later/retry/success/error); `SharedVibeModal`; `AwakeLumenModal` |
| Multivibe modals | promo modal (`multivibe.promo-modal-title` `"Моя волна на двоих"`, description, co-brand), invite modals (draft/valid/invalid; title `"{name} приглашает вас в Мою волну для двоих"`, join/create buttons), enabled-room modal (`enabled-room-modal-title` `"Моя волна на двоих уже создана"`, button "Слушать"), only-member modal (`only-member-modal-title` `"В этой Моей волне для двоих только вы"`, copy link button), room limit modal (`room-limit-exceeded-title`), disabled room info modal, rename prompt (vibe actions enter-title `"Введите название"`) |
| Add-to-playlist submenu | Search field, create new playlist, playlist list, empty/loading; duplicate handling toasts |
| Share iframe modal | width/height/code/preview tabs, preview, copy button, listen link text |
| Equalizer modal | Enable toggle, presets, 10 bands + preamp |
| Quality popover | 3 options + descriptions, lock/paywall popover, footer equalizer inline toggle |
| Settings shortcuts modal | Shortcut list with `или` separators |
| About app modal | Links + disclaimer + app name + version + revision |
| Clear memory modal | Image, description, "Очистить" button |
| Wizard modal | Fullscreen preference wizard `WIZARD_MODAL`, genre tabs, artist grid, progress button, close button, Escape finishes |
| Release notes / update modal | `desktop.release-notes-modal-title` `"Что нового?"`, `desktop.on-update-available` `"Доступна версия {version}"`, `desktop.update` `"Обновить"`, `desktop.default-release-note`; content loaded from release-notes JSON via main IPC (`onLoadReleaseNotes`), markdown-like note renderer classes |
| Login / authorization | Modal/redirect via Passport/Yandex OAuth; unauthorized card prompts (`authorization.enter-*`, `enter-and-listen-button` `"Войти и слушать без ограничений"`, `start-button` `"Начать"`, `enter-title`/subtitle/text); welcome page (`welcome-page.*`); device OAuth handled natively |
| Content restriction / explicit | `DisclaimerModal`; `ExtraExplicit` child restriction dialog (title/description/open settings, confirm unsafe entities, reject); `extra-explicit.confirm-unsafe-*`; `play-unavailable` |
| Profile widget menu | Account avatar menu: settings, report bug, logout/logout master, plus link, language/theme |
| Pins / artist / album / playlist / track menus | See §8 |
| Onboarding popovers/tooltips | `LoginPopover` variants (`onboarding.authorize-to-*` texts: like/dislike/add to collection/queue/listen full/vibe by album/artist/playlist/track/genre/mood/activity/open queue/change quality/pin/sync lyrics; plus equivalents `onboarding.try-plus-to-*`), artist donation tooltip, trailer onboarding (`onboarding.trailer` `"Ищите музыку по лучшим отрывкам"`, `rewind-trailer` `"Включайте трейлер года"`), first-launch/onboarding tooltips (`NavigationOnboarding`, `NavigationOnboarding_tooltip`), `Feature`/`Plus` popovers |

- Modal semantics: backdrop click closes by default (`closeOnOutsidePress`), except fullscreen player (`false`), paywall locked mode (`false`), wizard (`escapeKey: false`), etc.; close button `labelClose` `"Закрыть"`; close-toast `Notification` auto close; overlay `full` darkens content, quality/vibe sheets use transparent overlay with right/bottom placement; body scroll lock; focus restore; `aria-modal`/role dialog via component library; portal nodes for desktop right sheets inside content root vs mobile default portal.

### 9.4 Toasts/notifications and sync behavior

- Like/unlike and dislike are optimistic in UI: player/track row state immediately toggles, API mutation (like/unlike, dislike/undislike) and toast on success/error (e.g., `notifications-info.track-added-to-collection` `"Трек {entity} добавлен в плейлист {collection}"` / removed, `notifications-info.track-available-in-recommendations` `"Теперь трек сможет появляться в ваших рекомендациях"` / unavailable; album/artist/podcast/book/clip/vibe messages; `playlist-errors.failed-to-add-track-to-playlist` on failure; `authorization-messages.need-to-authorizate` `"Сначала необходимо авторизоваться"` when anonymous). Like state is shared across all views (`entityMeta.isLiked` from server state model) — toggling in player updates rows and menus; unlike/like controls disabled for unavailable/ads; dislike state hides/marks row? In official, disliked tracks remain visible with disliked styling (`ignoreDislikedStyles`, `Chart_progress_disliked`, `isDisliked` props).
- Play queue mutations show queue notifications (`play-queue.track-will-be-played-next` `"Трек {title} добавлен в начало очереди"` / `play-last` `"…в конец очереди"`, playlist/album variants, removal notifications), repeat/shuffle toasts (`notifications-info.shuffle-enabled` `"Случайный порядок"`, `shuffle-disabled` `"Воспроизведение подряд"`, repeat context/one/none), quality toast, download toasts, offline mode, etc.
- Add-to-playlist uses collection API and shows success with linked playlist name (`notifications-info.added-track-to-playlist` / `added-tracks-to-playlist` / `added-podcast-episode-to-playlist` / `added-audiobook-episode-to-playlist`), duplicate `already-added-tracks` `"Все треки уже добавлены в данный плейлист"`, remove messages; failure error notification.
- Pins update server and sidebar live; notifications `entity-pinned-in-menu` etc.; unpin similarly; pinned state icon `pin_filled`.
- Search feedback tracking; play sends analytics/feedback; content restriction checks before playback; explicit marks; age restriction.

---

## 10. Per-route feature checklist (official) and Blood parity matrix

Legend for Blood: **Missing** = no screen/state/feature; **Partial** = approximation/hard-coded/local-only; **Broken** = implementation present but material gap/bug; **Present** = functionally equivalent for scope. Blood references are `blood/app/app.blood`, `draw.blood`, `screens.blood`.

Blood current screen/action model (`app.blood:5-10`, `screens.blood:68-76`, `draw.blood:326-470`):
- Screens only: `SCREEN_HOME`, `SCREEN_SEARCH`, `SCREEN_LIBRARY`, `SCREEN_SETTINGS`, `SCREEN_DETAIL`, `SCREEN_VIBE`.
- Sidebar (`draw.blood:326-470`): hard-coded 5 items `Поиск`, `Моя волна`, `Главная`, `Настройки`, `Коллекция`; recent playlists in rail; profile opens Settings/login; no pins, collapse button, plus/announcement/download bars, account menu, history controls, mobile/collapsed labels.
- State/app facts: only JA jobs account/home/search/library playlists/liked/album/artist/playlist/stream/device/like/dislike/wave (`net.blood:12-31`); no podcasts/books/clips/concerts/genres/labels/history/lyrics/equalizer/offline/crossfade.

### 10.1 Matrix by official route/feature group

| Official route(s) / feature | Official checklist | Blood status (current) | Gap / priority |
|---|---|---|---|
| `/` root My Wave landing vs classic Home (`430` nav, `4292` MainPage/VibePage, `L`) | MainPage with Vibe widget/animated background, play/settings buttons, context/pin, special header, entry point, actions bar/profile, footer; classic Home landing when NewWaveTab off; server skeleton blocks/tabs | **Partial**: Home is classic landing (`screens.blood:207-387`); Vibe screen (`878-1108`) is a custom hard-coded approximation, not the new My Wave root landing; no tabs/landing blocks/entry points | **P0**: implement official root choice and MainPage/landing blocks; map theme tokens per `05-*` |
| `/landing/:skeleton` (For You & Trends) | Server landing skeleton rendering with header/back/title, tabs, mixed blocks, carousels, wizard, footer | **Missing**: Home only loads fixed `home` payload (personal/albums/playlists/chart) (`model.blood` HomeData, `app.blood:326-335`); no skeleton/tab/blocks | **P0/P1** |
| `/search` | Input with Q2V placeholder/animation, corrected text, filter tabs (Top/Tracks/Artists/Albums/Playlists/Podcasts & Books/Clips/Concerts/Waves), best/other results, mixed cards, not-found, history landing/clear, landing skeleton, wizard, infinite blocks, feedback | **Partial**: 40 px input, 480 ms debounced text search, fixed track/album/playlist/artist blocks with hard caps (24/12/8/12), no tabs/correction/history/Q2V/not-found icon/clips/concerts/podcasts/mixes; only `"Ничего не найдено"` text (`screens.blood:395-534`; `app.blood:370-390`) | **P0**: tabs/history/placeholders; **P1**: Q2V/clips/concerts/mixed blocks |
| `/search/history` | Page with back, `История`, clear history, grid of history entities, empty state, loading | **Missing** | **P1** |
| `/collection` overview | Landing skeleton `WEB_COLLECTION`, collection header/color/Lumen entry, sticky header, sections, wizard, footer | **Partial**: flat library page with liked tracks/playlists/albums/artists blocks (no overview landing, no collection color, no tabs/subpages) (`screens.blood:536-690`) | **P0** |
| `/collection/albums` | Liked albums + upcoming/presaved releases, empty/error/loading, context menus | **Partial** (albums list in overview only; no upcoming, no like actions) | **P1** |
| `/collection/artists` | Liked artists, top artists, pin/unpin, follow/unfollow notifications, context menu | **Partial** (artists list only, opens detail with tracks) | **P1** |
| `/collection/clips` | Liked clips grid + clip player/modal | **Missing** | **P2** (clips absent in Blood) |
| `/collection/dislikes` | Треки/Артисты tabs, counts, un-dislike/unfollow, context menus | **Missing** (only transient `dislike_current` bool; not a list) (`app.blood:1044-1056`) | **P1** |
| `/collection/playlists` (+created/liked) | Tabs, create playlist card/dialog/navigation, DnD reorder with keyboard a11y, editorial tools, Excel, delete/privacy, empty/error | **Missing** creation/editing/DnD/tabs; list shown in overview (`screens.blood:612-637`) | **P0** (core library write actions) |
| `/collection/kids` (+ tracks/albums/playlists) | Kids collection blocks + subpages, child mode gating | **Missing** | **P2** |
| `/collection/non-music` (+liked) | Podcast/book collection + liked list, continue listening | **Missing** | **P1/P2** |
| `/collection/shelf` (+liked/new-episodes/recently-played) | Podcast/book shelf: recent, liked, new episodes, subscribe/unsubscribe, progress | **Missing** | **P2** |
| `/collection/vibes` | All/Liked/Rooms tabs, grid, create/share/copy/link toast, room limit, paywall, loading/error | **Missing** (Vibe is only one station screen; no saved vibe collection/share) | **P1** |
| `/collection/multivibes` | Rooms list, rename/pin/exit menus, onboarding, limit, empty | **Missing** | **P2** |
| `/album/:id`, `/album/:id/track/:id`, `/track/:id` | Album/non-music header (cover/view, type, title/version, artists, label, year, explicit), play/pause, versions, like/pin/trailer/donate/more menu, disc tracklist, DnD? no, related blocks/similar, non-music tabs/progress, track modal/lyrics/similar, explicit/child restriction, errors | **Partial**: cover/title/eyebrow/play/pin/more/download, local search, flat track rows (`screens.blood:704-840`); no like, context menu, versions, donations, labels, related, non-music, lyrics, track modal, sort/virtualization; `more` opens queue instead of menu (`791-793`), download writes text file (`app.blood:1072-1082`) | **P0** (album header/track context menu, real download vs offline); **P1** (related, versions, non-music) |
| `/artist/:id` + albums/compilations/discography/tracks/similar/familiar/videos/concerts | Full artist header/stats/actions, popular tracks, pick, discography/clips/concerts/similar/familiar/about/stats/links/donations, all subpages | **Partial**: artist detail only as name/cover/title + flat popular tracks in generic Detail screen (`screens.blood:704-840`; `app.blood:458-485`); no tabs/subpages/about/related/actions except global like? no artist like | **P0/P1**: at least artist header/actions/subpages; huge gap |
| `/playlist/:id`, `/playlists/:uuid` | Full playlist header cover edit/title/desc inline, actions play/trailer/pin/like/more/upload UGC, filters, virtualized track list, DnD reorder keyboard a11y, remove, add-to-playlist/copy, editorial/Excel, privacy/delete, similar playlists, error/loading/offline | **Partial**: header/gradient/cover/title/eyebrow/listen/pin/more/download, local search, flat track rows with like only (`screens.blood:704-840`); no edit/title/desc/cover/UGC/delete/privacy/DnD/remove/filters/add-to-playlist/track context menu/edit tools; pin not persisted; download = text list | **P0** (track context menu, playlist actions/DnD/edit) |
| `/chart`, `/chart/podcasts`, `/chart/podcasts/category/:id` | Chart track list with position delta/crown, themed rows/likes/dislikes/context/trailer/download; podcast chart lists/categories | **Partial**: Home chart grid of 8 tracks from chart, no dedicated chart screen/position deltas or podcast chart (`screens.blood:294-320`) | **P1** |
| `/genre/:id` + albums/artists/playlists | Genre landing blocks (popular playlists/new albums/popular artists) + all subpages, context menus, editorial tools | **Missing** | **P1/P2** |
| `/tag/:id`, `/label/:id` (+albums/artists) | Editorial tag page, label/publisher page with share, releases/artists, sort filter (rating/year), context menus | **Missing** | **P2** |
| `/kids`, `/kids/category/:id`, `/kids/editorial/*`, collection kids | Kids landing/categories/editorial, child mode setting + content restrictions | **Missing** | **P2** |
| `/non-music`, `/non-music/category/:id`, `/category/:id/albums`, editorial album/playlist, shelf | Podcasts & books landing/categories/editorial, audio/podcast/audiobook players, progress/continue, subscribe/shelf, tabs about/episodes, Plus gating | **Missing** entirely (Blood `docs/blood.md` notes no non-music) | **P1/P2** |
| `/concerts`, `/concert/:id`, `/concerts/details/:type/:id`, artist concerts | Concerts feed/top/nearby, city search dialog, concert page/details, buy/min-price/cashback, calendar months, share, onboarding | **Missing** | **P2** (needs catalog API) |
| `/post/:promoId`, `/mixes`, `/mixes/:navigationId`, `/entities/:blockType/:blockId` | Editorial promo page, mixes hub/genre groups/mix cards, generic entity block page | **Missing** | **P2/P3** |
| `/music-history` | Date tabs, per-day blocks (tracks/albums/artists/playlists/waves/queries/shuffle), playback, context/share/pin menus, empty | **Missing** | **P1** |
| `/mymusic/downloads/tracks`, `/mymusic/favorite_tracks` | Offline downloaded tracks page; legacy favorite tracks route | **Missing** (no offline download persistence; download writes text file only) | **P2** |
| `/users`, `/users/:id/playlists/:kind` | Empty `/users`; public user playlists page | **Missing** | **P3** |
| `/muzmarket`, `/pay`, `/plus`, `/landing-promo-preview`, `/promolanding/album/:id` | Marketplace/paywall/promo landings | **Missing** (only account Plus label, no paywall/purchase UI) | **P3** (OAuth/account UI covered by shell report) |
| `/settings` | Full settings list in §7.1 (offline, clear memory, lite, EQ, crossfade, AI, child restrictions, wizard, kids, shortcuts, player type, about, footer, language/theme in profile) | **Partial**: only appearance (dark/light toggle), stream quality 3 cards, account, about/refresh (`screens.blood:1106-1226`); persisted dark/quality/volume only (`net.blood:591-626`) | **P0**: add shortcuts modal, EQ, crossfade, more rows; **P1**: offline/clear memory/AI/restrictions/wizard/kids/player type; **Missing**: language/theme system-follow/profile menu |
| `/oauth`, `/login-status`, unavailable/not-found/error routes | OAuth page, technical login status, UnstableMusicScreen/SomethingWentWrong/404/not-found/restart/reload/listen-downloaded | **Partial**: login modal device flow (`draw.blood:725-774`), welcome cards, generic error cards `Повторить` (`screens.blood:177-205`); no OAuth external page/Passport, no unavailable/404/restart/unstable/offline-downloaded | **P1** (error/empty parity); auth covered by 01 report |
| `/slides/*`, `/webview`, `/video` | Embedded slides/webview special layouts, fullscreen video/clip player/modal | **Missing** | **P3** (unless clips prioritized) |
| Sidebar/navigation/account chrome | Conditional nav items, logo, collapse persisted, pins list, profile menu with language/theme/settings/logout/report bug, Plus/download bars, bar-below, banners, footer, back/forward history controls, deep-link routing | **Partial**: hard-coded 5-item rail, rolling recent playlists instead of pins, no collapse toggle/pins/profile menu/bars/footer, one-level `ACT_BACK` with disabled forward button (`screens.blood:692-701`), no deep links | **P0** (pins, profile menu, history); **P1** (conditional nav/footer/bars) |
| Player bar/fullscreen/overlays | Full bar controls, cover fullscreen button, metadata links, like/dislike, shuffle/repeat/prev/next/rewind, queue, sync lyrics, quality popover, volume vertical wheel/mute, fullscreen player modes, video/cast/speed, MediaSession OS keys | **Partial**: cover/title/artist/like/dislike/shuffle/prev/play/next/repeat/lyrics stub/queue/settings/volume/seek line (`draw.blood:478-662`); no fullscreen player, no real lyrics/sync, no timecode labels/preview, no rewind/speed/cast, no MediaSession, volume popup is a separate card not inline hover slider, quality only Settings, queue is small centered modal (`draw.blood:675-723`) with no DnD/next/now sections | **P0** (fullscreen player, queue overlay, lyrics modal/sync mode); **P1** (quality popover, rewind/speed, MediaSession, volume hover) |
| Context menus | Track/playlist/album/artist/vibe/pin/share/queue/add-to-playlist/editorial exact items | **Missing** entirely; right-click ignored (`app.blood:1480-1482`), only `⋯` buttons on player/detail/vibe open queue (`screens.blood:1049-1064`; `app.blood:887-890`). No like/share/copy link/add-to-playlist/play next/queue delete/remove track/download/about/report. | **P0** |
| Modals/toasts/empty states | All dialogs in §9.3; base notifications containers; completion/copy/error messages; skeletons/partial errors | **Partial**: login dialog, queue, volume card, one-line accent toast (`draw.blood:664-673`), generic error cards/skeleton rows; no modal framework, notification types/actions/close, no wizard/paywall/equalizer/shortcuts/about/clear-memory/share/track/expand settings sheets | **P0** (modal system + track/share/queue/settings overlays); **P1** rest |
| Keyboard shortcuts | Full official table (`K,M,↑,↓,arrows/L/J,F,D,N,P,R,S,W,Escape`) with repeatability/typing guards/context groups; shortcuts modal; Ctrl/Cmd not used | **Partial/broken relative to official**: Space play/pause (official K), N/P, arrows ±5s seek, ↑/↓ ±5% linear volume, Esc; extra Cmd+F/Cmd+1..5; no K/M/F/D/R/S/W/L/J; no mute; no shortcut modal; typing guard only basic (`app.blood:1508-1604`; `screens.blood` shortcuts not listed) | **P0** |
| Pointer/scroll/drag/drop/mouse | Hover overlays, row/card click semantics, seek preview deferred/drag, volume wheel ±1%, sticky/virtualized/infinite scroll, DnD queue/playlist/collection with keyboard a11y, scroll lock modals, touch/mobile variants | **Partial**: hover row/card, click/hit testing, direct seek/volume drag (no deferred preview/timecode), smooth wheel scroll + rail/queue scroll (`app.blood:1468-1507`), no volume wheel, no DnD, no sticky headers/virtualization/infinite scroll, no modal scroll lock (`draw.blood`), no touch/mobile | **P1** (wheel volume, seek preview; DnD P0 if playlist editing) |
| Like/dislike sync & notifications | Optimistic shared state, per-entity like/dislike, notifications with links/copy/quality/repeat/download, rollback errors | **Partial**: `toggle_heart` updates local `heart_on/off` + API and rolls back `heart_on/off` on failure (`app.blood:749-768`, `1238-1278`), toast `"Добавлено в любимые"`; `dislike_current` is a single bool for current track, not persisted/server list, error rollback toggles current bool (`app.blood:1044-1056`, `1272-1278`); no dislikes list, no shared entity state, no like action in detail/context except player | **P1** |
| Localization/themes | RU/EN/KK/UZ catalogs, system language + profile switch; dark/light/system theme via storage; separate app font system | **Partial**: Russian hard-coded UI strings; dark/light manual only persisted `dark` bool default true, no system follow/language; theme geometry differs per `05-*` (`net.blood:587-626`, `app.blood:235`) | **P1** (i18n architecture, system theme) |
| OS media keys / now playing | navigator.mediaSession metadata/playbackState/positionState + action handlers | **Missing** in renderer; no MPNowPlaying/remote command in Blood (`audio.blood` has no media session) | **P1** |

### 10.2 Blood-specific broken/simplified details found while reading

- **Forward history is explicitly a stub**: `draw_history_buttons` draws enabled-looking back and faded forward but forward hit is `ACT_NONE` with comment `"Forward history is not implemented yet"` (`screens.blood:692-701`). `ACT_BACK` only restores `prev_screen` (`app.blood:836-841`); opening detail overwrites `prev_screen` only when currently not detail, so nested detail navigation loses stack; no deep-link/path routing.
- **Detail "more" opens queue**, not a context menu; **pin** toggles `detail_pinned` and resets to false on every `open_playlist/open_album/open_artist/open_liked` (`app.blood:405-506`) and only displays toast, not synced to a sidebar pins list. Sidebar instead renders `library.playlists` with `list_top` after 5 nav rows (`draw.blood:377-470`).
- **Download** writes a text list (`album.txt`/`artist.txt`/`playlist.txt`) into config dir (`app.blood:1072-1082`), not offline audio or Excel; official "Скачать" is Plus offline track download and Excel is editorial tool. This is a functional misrepresentation.
- **Lyrics button** always shows toast `"Тексты песен пока недоступны"` (`app.blood:1061`); official has full lyrics modal + sync lyrics overlay.
- **Queue** is a centered 460 px dialog with rows jump/clear only (`draw.blood:675-723`), no reorder/delete/next-in-queue/now-playing split/vibe block/fullscreen; open from player "more" ambiguous.
- **Settings** does not persist/offer equalizer; `audio.blood` has no EQ/crossfade implementation. Quality cards labels use `"Оптимальное"/"Превосходное"/"Экономичное"` with sublabels; official labels are `"Оптимальное"/"Превосходное"/"Экономичное"` (same) with descriptive subtitles and a quality popover in player bar; Blood defaults `dark=true`, `quality=QUALITY_NQ` (optimal), `volume=0.80`; `--light` flag overrides dark but `saved.dark` still loaded; `persist_settings` writes on theme/quality changes and volume mouse-up/keyboard (volume drag saves only mouse-up).
- **Keyboard**: official uses `K` play/pause; Blood uses Space (code 49) and also no `K`; Blood shortcut behavior does not match official table or help modal; `handle_key` ignores key events when login/queue/vol open but Escape closes them sequentially; there is no `W` fullscreen player to toggle; no volume mute (`M`); no like/dislike keys; no shuffle/repeat keys.
- **No right-click context menus** anywhere (`RightClick` ignored at `app.blood:1480-1482`); all hit testing only left-click `MouseDown`.
- **No hover open timecode/volume popover** as official; Blood volume popup is a fixed-size panel anchored above player (or Vibe) and opened by click, not hover; mouse wheel over slider doesn't adjust; click outside closes (`ACT_VOL_CLOSE`).
- **Detail track search** is local substring filter without debounce, caps/formatting differ; official playlist filters are server chips + separate playlist search input? Official search in playlist context is "Поиск трека"/"Найти плейлист" in add-to-playlist, while playlist page has filter chips and list; Blood's local search row exists but official does not have a per-page text search field on album/playlist detail (this is a Blood-only approximation; keep parity notes: official uses filter chips and virtualized search in context menu).
- **No loading skeleton for detail?** Blood draws skeleton for detail initial load (`screens.blood:742-760`), home skeleton, search skeleton, library skeleton; okay partial. No `SomethingWentWrong` variants for partial block, no offline/unavailable/404.
- **Search** debounce is 480 ms; official search uses server + landing blocks and does not auto-submit typed query until? It uses URL query/text state and calls `getSearchResults` on input change? In `search/page` it calls `$(F.current, a)` when query changes via `J` and `use`? Actually search route loads results via server action when `Y` and `R.isNeededToLoad`; input updates local state and probably changes URL after submit/typing? In any case official supports search as you type? It calls `R.getSearchResults` on query change? Code `Z` sets pending; `J` sets search text and probably debounced navigation. We shouldn't overstate. Blood has submit-on-Enter and debounce; official has query in URL and live server results. Mention under gap.
- **Theme**: code persists `theme_dark` now, despite `docs/blood.md` old claim "Тема не сохраняется"; note this in report to prevent stale docs confusion.

### 10.3 Prioritized parity roadmap

**P0 — structural/credibility blockers on current Blood screens**
1. Add a real router/history model (path/back/forward stack, deep-link parsing, route guards) and render back/forward controls; stop treating every detail as one undifferentiated screen.
2. Build a reusable **track/entity context menu framework** and populate at minimum: like/unlike, dislike, play next, play last, add to queue, remove from queue, add to playlist, share/copy link, go to album/artist, lyrics, about track, download offline (truthful or clearly labelled), remove from playlist; support `⋯` buttons on player/rows/cards and right-click; add like/dislike/pin actions across detail pages.
3. Sidebar parity: replace recent-playlists rail with official **pins list** (server pins, pin/unpin from menus) + bottom profile menu (settings, logout, language, theme) + collapse toggle; keep `Настройки` accessible from profile/Settings route rather than hard-coded official missing item; implement conditional canonical nav labels (My Wave/For You & Trends/Podcasts & Books/etc. as data becomes available).
4. **Fullscreen player** overlay + **queue overlay** (now playing/next in queue, remove, DnD) + **lyrics** modal & sync lyrics view + **volume** inline hover slider with mute/wheel.
5. **Shortcuts** exact official mapping (`K/M/F/D/N/P/←/→/L/J/↑/↓/R/S/W/Escape`), context/typing/repeat guards, shortcuts help modal (and remove/adjust Blood-only conflicting bindings or document them).
6. **Home / My Wave landing**: render official-style server landing/skeleton blocks with tabs (For You & Trends/My Wave) and proper empty/loading/error states; stop hardcoding chart-based "moods" as official Vibe data; use Rotor/Vibe meta (contexts, moods, pin, settings, share) when available.
7. **Settings**: add equalizer (10 bands ±12 dB, preamp 0.5–1.5, 19 presets, persistence), crossfade toggle, shortcuts modal, player type, about links; restructure theme/language into profile menu and follow system theme by default; add clear memory/offline/lite/AI/child restriction/preferences/kids rows when backend APIs exist.
8. **Search**: filter tabs, search history (page + landing block/clear), corrected query, not-found state, Q2V placeholder/suggestions (if backend), mixed best/other result blocks; keep debounce but use server pagination.

**P1 — official product breadth**
9. Collection overview/landing + subroutes (albums/upcoming, artists/top, playlists created/liked with create/edit/privacy/DnD, dislikes list, non-music/liked, shelf, vibes, multivibes, kids) and collection-level like/pin/context menus.
10. Album/artist/playlist detail full parity: versions, labels/donations, related sections, artist tabs/subpages/about/stats/links, playlist edit cover/title/description/UGC/filters/remove/DnD/editorial, non-music modes/tabs/progress/subscribe, track modal (`О треке`/lyrics/similar).
11. Chart, genres, radio/mixes, music history, search history, editorial pages; clips/concerts when API scope allows; action notifications/toasts with links/actions and optimistic state sync across all views.
12. Media Session / OS now-playing integration, pointer hover/focus states, seek deferred preview/timecode, wheel volume, virtualization/sticky headers/infinite scroll, modal scroll lock/focus trap, error/offline/unavailable/404 pages.

**P2/P3 — long tail**
13. Kids, books/podcasts/categories/shelf, concerts details/city dialog, labels, tags, editorial post, users, paywall/plus, promo landings, slides/webview/video, offline downloads, localization (en/kk/uz), full accessibility roles/labels/keyboard traversal, remote config/experiments server model.

---

## 11. Quick reference: exact strings for UI parity

Selected high-value strings (full catalog in `rea-work/ui/all_strings.txt` and `locale_ru.json`):

- Nav: `Поиск`, `Моя волна`, `Для вас и Тренды`, `Концерты`, `Подкасты и книги`, `Детям`, `Коллекция`, `Ваш Плюс`, `Музмаркет`, `Настройки`, `Свернуть сайдбар`, `Развернуть сайдбар`, `Закрепленное`, `Войти`, `Выйти`.
- Search: `Трек, альбом, исполнитель`, `Что вы чувствуете или ищете?`, `Лучшие результаты`, `Другие результаты`, `Треки`, `Исполнители`, `Альбомы`, `Плейлисты`, `Подкасты и книги`, `Клипы`, `Топ`, `Ничего не нашли`, `Попробуйте написать по-другому`, `Возможно, вы искали {text}`, `История`, `Очистить историю`, `История поиска пуста`, `Думаю, что предложить`, `Новые подсказки уже в пути`.
- Collection: `Коллекция`, `Любимые треки`, `Плейлисты`, `Альбомы`, `Артисты`, `Новый плейлист`, `Вы собрали`, `Вам понравилось`, `Все`, `На двоих`, `Мои дизлайки`, `Моя полка`, `Подкасты и книги`, `Добавленные подкасты и книги`, `Моя волна на двоих`, `Список моих плейлистов`, `Список любимых альбомов/исполнителей/плейлистов/подкастов и книг`.
- Detail/actions: `Слушать`, `Пауза`, `Перемешать`, `Повтор`, `В случайном порядке`, `Играть следующим`, `Добавить в конец очереди`, `Удалить из очереди`, `Удалить из плейлиста`, `Добавить трек в плейлист`, `Добавить в другой плейлист`, `Поделиться`, `Скопировать ссылку`, `HTML-код`, `Показать текст песни`, `Включить текстомузыку`, `Скрыть текстомузыку`, `О треке`, `Похожие треки`, `О треке/О выпуске/О главе/О клипе/О концерте`, `Читать полностью`, `Не нравится`, `Нравится`, `Закрепить`, `Открепить`, `Показать жанры`, `Показать majors`, `Показать дубликаты`, `Перейти к исполнителю`, `Перейти к альбому`, `Перейти к исполнителям`, `Перейти к треку`, `Сообщить о проблеме`, `Скачать`, `Остановить скачивание`, `Удалить с устройства`, `Трейлер`, `Поддержать донатом`.
- Settings: `Оформление`, `Тёмная`, `Светлая`, `Качество звука`, `Оптимальное`, `Превосходное`, `Экономичное`, `Аккаунт`, `О приложении`, `Офлайн-режим`, `Очистить память`, `Включить lite-версию`, `Эквалайзер`, `Плавные переходы между треками`, `Меньше ИИ`, `Ограничить контент для детей`, `Уточнить предпочтения`, `Показывать раздел «Детям»`, `Горячие клавиши`, `Вид плеера`, `Стандартный`, `Уточка`, `Машинка`, `Правообладателям`, `Пользовательское соглашение`, `Правила рекомендаций (РФ)`, `Справка`.
- Equalizer: `Своя настройка`, `По умолчанию`, `Классическая музыка`, `Клубная музыка`, `Танцевальная музыка`, `Усиление НЧ`, `Усиление НЧ и ВЧ`, `Усиление ВЧ`, `Колонки ноутбука`, `Большой зал`, `Концерт`, `Вечеринка`, `Поп`, `Регги`, `Рок`, `Ска`, `Мягкое звучание`, `Софт-рок`, `Техно`.
- Player/queue: `Сейчас играет`, `Далее в очереди`, `Очередь воспроизведения`, `Управление громкостью`, `Управление таймкодом`, `На весь экран`, `Включить/выключить звук`, `Назад на 15 секунд`, `Вперед на 30 секунд`, `Скорость`, `Выбор устройства`, `Настройки звука`.
- Errors/notifications: `Что-то пошло не так`, `При загрузке … произошла ошибка`, `Не удалось загрузить часть страницы`, `Перезагрузить часть страницы`, `Обновить страницу`, `Перезагрузить`, `Слушать скачанное`, `Музыка работает нестабильно`, `Ничего не нашлось`, `Попробуйте поискать в этом разделе`, `Войдите в аккаунт…`, `Не удалось выполнить действие`, `Нажмите` etc.

---

## 12. File:line index for Blood references

- Screen constants and state: `blood/app/app.blood:5-10` (screens), `149-275` (`App.new`/saved settings/initial state), `638-641` (`persist_settings`), `1468-1507` (`handle_events`, RightClick ignore at `1480-1482`, scroll), `1508-1604` (`handle_key`), `1620-1683` (pointer/drag/seek/volume).
- Actions: `blood/app/app.blood:821-1108` (`perform_action`: nav 831-835, back 836-841, play 846-875, shuffle/repeat 877-886, queue 887-910, login/logout 912-1004, theme/quality 1006-1021, search 1027-1042, like/dislike 1043-1056, lyrics 1061, pin/download 1064-1082, vibe 1083-1094, retry 1095-1105).
- API jobs: `blood/app/net.blood:12-31`, `257-400`; settings persistence `net.blood:579-626`.
- Canvas/hit actions: `blood/app/canvas.blood:5-61`; layout/hit/canvas primitives `canvas.blood:64-143`.
- Draw/chrome: `blood/app/draw.blood:326-376` (nav labels/actions), `377-470` (sidebar), `478-614` (player bar), `616-663` (volume popup), `664-673` (toast), `675-723` (queue dialog), `725-774` (login dialog).
- Screens: `blood/app/screens.blood:68-78` (screen dispatch), `177-205` (error/welcome), `207-387` (home), `390-534` (search), `536-690` (library), `692-701` (history buttons stub), `704-840` (detail), `878-1108` (vibe), `1106-1226` (settings).
- Audio: `blood/app/audio.blood:30-31` (AVPlayer volume), `56` (default 0.80), `158-160` (`set_volume`); no EQ/crossfade/mediaSession.
- Theme: `blood/app/theme.blood:1-136` (dark/light palettes; compare tokens in `05-design-assets-vibe.md`).
- Model/data: `blood/app/model.blood:5-90` (Track/Album/Artist/Playlist/Account/HomeData/LibraryData), `330-415` (search/home/chart parsers).

## 13. Limitations of this inventory

- Official product strings are from the embedded Russian catalog and route chunks; the live server can return additional server-defined strings/experiment labels (landing titles, genre names, charts, concert/editorial data, Vibe restriction groups) that are not statically present. All such cases are marked “server-defined”.
- The official app's mobile layout / touch components exist in chunks (mobile player bar, bottom sheets, swipeable Vibe settings, mobile downloads) but the desktop Electron window enforces minimum 768×650, so mobile paths are secondary; they are noted where implemented.
- Several official dialogs are lazy-loaded chunks (webview, slides, some paywall campaign assets, dynamic product widgets). Only their entry modules/chunk references and catalog strings were inspected when no first-party UI was in the route chunk.
- Blood docs (`docs/blood.md`) contain stale claims relative to current source (notably "Тема не сохраняется" — current `app.blood`/`net.blood` persist dark/quality/volume; this report reflects source, not the old doc). No Blood files were edited.
