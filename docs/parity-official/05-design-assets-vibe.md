# 05 · Official Yandex Music 5.133.2 — design system, assets, and Vibe / «Моя волна» visuals

Scope: visual design system, fonts, icons, reusable assets, and the full official implementation of the Vibe («Моя волна») animation/audio reaction, compared against the Blood native client in `blood/`.

Sources (read-only):
- Extracted official app: `/private/var/folders/6q/sq7s6vv508v1cf1wrg2n7bpr0000gn/T/opencode/ym-official/extracted-5.133.2` (`app/` = renderer web app, `index.js`/`preload.js` = Electron main/preload, `node_modules/`).
- Reference design demo: `/Users/yakushev/Desktop/YM` (`css/tokens.css`, `css/icons.css`, `vibe.html`, `assets/*`).
- Blood source: `/Users/yakushev/Documents/GitHub/YandexMusic/blood` (`app/theme.blood`, `app/canvas.blood`, `app/draw.blood`, `app/screens.blood`, `app/app.blood`, `app/audio.blood`, `kit/atlas.blood`, `kit/gpu.blood`, `kit/shaders.blood`, `kit/cover.blood`, `kit/picture.blood`, `main.blood`, `package.blood`).
- Selected copies of useful assets: `/private/var/folders/6q/sq7s6vv508v1cf1wrg2n7bpr0000gn/T/opencode/ym-official/selected-assets/` (76 files, 11,271,324 bytes).
- Temp analysis artifacts: `/private/var/folders/6q/sq7s6vv508v1cf1wrg2n7bpr0000gn/T/opencode/ym-official/rea-work/design/`.

## 0. REA evidence ledger

| Evidence ID | What it proves | Notes |
|---|---|---|
| `ev_736393551e33e6db0ed321fa325ec59b889727c27e65c4dda32bff0a9d9f3dd2` | `app-5.133.2.asar` inventory (7,654 files, complete) | REA `inspect-artifact --detail summary`; parent `ev_f53927328c7cb49f0eac3f5fd0e12724f71ba9d696c39ba36130bb2d638320f6`; sha256 `098bbc8531598a60de7e8657002384c9e617f794281ca4ba51f0db08a70739ea` |
| `ev_9e352a5f7104b96d941be354dba486f9cece6bb0d20dd1434b76c0ac7d1fa6ec` | Older `app.asar` inventory | parent `ev_1cee5c18a295e9d466fb1e7315ab4188f1d301e983e1ffe7b624f6db9e5f525e`; sha256 `8a92a352c3295577367080b8b38464c391fc975ce62d5edad90c5fe6e35671f1` |
| `ev_46aadae554f1071da1dfc64c3a067f92beb5244fffe502255d0bbee61211b519` | REA static analysis of the extracted Electron app with selected renderer sources (`3502`, `7404`, `9171`, `2179`, `9562`, `4449`, `4292`, `540`, `7006`, `3594`) | REA `analyze-javascript-application`; parent evidence `ev_3d5bc5f9104c2a8a113a9ca25361f50d21b051d418b61cc5fb648ebbd89844d3`; bundle `rea-work/design/JS_APP.json` (189 MB). Confirms JS/worker structure, endpoints, models, and route chunks. |
| `ev_e93683239fe62595556c9ef77420e5eb5d4fa08ed2acf3f1068bcd2992ca0951` | Byte-entropy record for `vibe_animation_fallback_dark.mp4` | sha256 `77f369234bc2f548954deb0b3605049dce948442a6108fd40626f343249b5b0e`; REA `inspect-artifact` rejects raw MP4/SVG (`unsupported binary format`), so container facts below are from `ffprobe`, symbol facts parsed from `sprite.svg`, and shader facts from decoded worker JS. |
| `ev_6f1c5346ea225a9b121175b3a34a968febdc1e18d49b41005be6715c2152371d` | Byte-entropy record for `YSText-Regular.woff2` | sha256 `5895185cf878a38cd172286ed97976e6ab620b2c5fd7f7810f9c9d2f7169da6d` |

---

## 1. Fonts

### 1.1 Inventory — `app/fonts/` (30 files: 15 WOFF2 + 15 WOFF, 0.04–0.08 MB each)

All files live at `extracted-5.133.2/app/fonts/`. `fc-scan` (FreeType) reads both WOFF and WOFF2 and reports these exact families/subfamilies:

| File (WOFF2 / WOFF) | WOFF2 bytes | WOFF bytes | Family (fc-scan) | Style / subfamily | CSS weight assignment in `app/styles/fonts.css` |
|---|---:|---:|---|---|---:|
| `YSMusic-HeadlineBold.*` | 61,952 | 82,648 | `YS Music Headline` (also alias `YS Music Headline Bold`) | Bold | **100, 300, 400, 500, 700, 800, 900 — all map to this single Bold file** |
| `YSText-Thin.*` | 49,896 | 64,824 | `YS Text` | Thin, Regular | 100 |
| `YSText-Thin-Italic.*` | 46,232 | 59,236 | `YS Text`, `YS Text Thin` | Thin Italic | 100 italic |
| `YSText-Light.*` | 50,224 | 64,852 | `YS Text` | Light, Regular | 300 |
| `YSText-Light-Italic.*` | 46,664 | 59,808 | `YS Text`, `YS Text Light` | Light Italic | 300 italic |
| `YSText-Regular.*` | 41,636 | 53,700 | `YS Text` | Regular | 400 |
| `YSText-Regular-Italic.*` | 41,544 | 53,336 | `YS Text`, `YS Text Regular` | Regular Italic | 400 italic |
| `YSText-Medium.*` | 49,548 | 63,964 | `YS Text` | Medium, Regular | 500 |
| `YSText-Medium-Italic.*` | 49,076 | 62,392 | `YS Text`, `YS Text Medium` | Medium Italic | 500 italic |
| `YSText-Bold.*` | 49,556 | 63,932 | `YS Text` | Bold, Regular | 700 |
| `YSText-Bold-Italic.*` | 48,764 | 62,268 | `YS Text`, `YS Text Bold` | Bold Italic | 700 italic |
| `YSText-Heavy.*` | 49,032 | 63,840 | `YS Text` | Heavy, Regular | 800 |
| `YSText-Heavy-Italic.*` | 47,596 | 61,248 | `YS Text`, `YS Text Heavy` | Heavy Italic | 800 italic |
| `YSText-Black.*` | 43,996 | 57,232 | `YS Text` | Black, Regular | 900 |
| `YSText-Black-Italic.*` | 42,684 | 55,040 | `YS Text`, `YS Text Black` | Black Italic | 900 italic |

Exact CSS declarations (`app/styles/fonts.css`, 4,120 bytes): `font-display:swap`, `font-family:YSMusic Headline` for the headline face, `font-family:YS Text` for text faces, `src:url(../fonts/<file>.woff2) format("woff2"),url(../fonts/<file>.woff) format("woff")`.

The HTML preloads only four faces (`app/index.html`):
`/fonts/YSText-Regular.woff2`, `/fonts/YSText-Medium.woff2`, `/fonts/YSText-Bold.woff2`, `/fonts/YSMusic-HeadlineBold.woff2` (`type="font/woff2" crossorigin`).

### 1.2 Where fonts are used

Token definitions (`app/_next/static/css/1d39aa9337a03444.css`, 35,300 bytes; also injected by `.ym-font-music` on `<body class="ym-font-music desktop">`):
- `--ym-font-heading: "YSMusic Headline",sans-serif`
- `--ym-font-text: "YS Text",sans-serif`

30 CSS rules use `font-family:var(--ym-font-heading)`: `PlayButton_root` (Vibe play button, `--ym-font-size-vibe-s` 2rem / vibe-m 2.125rem at ≥1920px, weight 900, line-height 3rem, letter-spacing -0.0075rem, color gradient `--ym-controls-color-primary-text-vibe`), `VibePlayerbarTrackName_trackNameText`, `VibePlayerbarTimecodeWithOverlay_timecode`, `VibeResetButton_context`, `VibePage_text.important`, headline typography classes (`_root_size_xs…xxxxxl`), `PageHeaderTitle`, `PageHeaderShimmer_title`, `WizardModal_title`, `SyncLyricsLine_root`, `ConcertDate_day`, `PlusModal_title`, `BuySubscription*_heading`, `NewRelease_artistCaption`, `CommunicationModal_title`, `InfoBlock_infoTitle`, `TrailerHeader_text`, debug modals. Everything else (body, labels, controls, track rows, inputs) uses `var(--ym-font-text)`.

### 1.3 Official typography tokens (from `:root` / theme blocks, rem = 16 px)

| Token | Value | px |
|---|---|---:|
| `--ym-font-size-headline-xxxxxl` / line-height | 5rem / 5rem | 80 / 80 |
| `--ym-font-size-headline-xxxxl` / lh | 4.25rem / 4.25rem | 68 / 68 |
| `--ym-font-size-headline-xxxl` / lh | 3.5rem / 3.5rem | 56 / 56 |
| `--ym-font-size-headline-xxl` / lh | 3rem / 3rem | 48 / 48 |
| `--ym-font-size-headline-xl` / lh | 2rem / 2rem | 32 / 32 |
| `--ym-font-size-headline-l` / lh | 1.625rem / 1.75rem | 26 / 28 |
| `--ym-font-size-headline-m` / lh | 1.5rem / 1.625rem | 24 / 26 |
| `--ym-font-size-headline-s` / lh | 1.375rem / 2rem | 22 / 32 |
| `--ym-font-size-headline-xs` / lh | 1.25rem / 1.375rem | 20 / 22 |
| `--ym-font-size-label-l` / lh | 1rem / 1.5rem | 16 / 24 |
| `--ym-font-size-label-m` / lh | 0.875rem / 1.25rem | 14 / 20 |
| `--ym-font-size-label-s` / lh | 0.8125rem / 1.125rem | 13 / 18 |
| `--ym-font-size-label-xs` / lh | 0.75rem / 0.625rem | 12 / 10 |
| `--ym-font-size-label-xxs` | 0.5rem | 8 |
| `--ym-font-size-vibe-s` / `-vibe-m` / `--ym-font-line-height-vibe` | 2rem / 2.125rem / 3rem | 32 / 34 / 48 |
| `--ym-font-weight-thin/light/normal/medium/bold/extra/black` | 100 / 300 / 400 / 500 / 700 / 800 / 900 | |
| `--ym-letter-spacing-l/m/s/vibe` | -0.015rem / -0.005rem / -0.0025rem / -0.0075rem | |

Headline text sizes (`_root_size_*`) use weight **700** except `xxxxxl` which uses weight 900; letter-spacing `normal`.

### 1.4 Can Blood embed WOFF/WOFF2? Recommendation for CoreText

- CoreText (`CTFontManagerRegisterFontsForURL`, `CTFontCreateWithName`, `CTFontCreateCopyWithAttributes`) does **not** load WOFF/WOFF2. Blood currently uses `CTFontCreateUIFontForLanguage(2|3, …)` (`kit/atlas.blood` `face_spec`: kind 3 for Display/Hero/Page/Title/Strong, kind 2 for Body/Small) which resolves to the macOS **system UI font (SF Pro)** — not YS Text or YS Music Headline. `fc-scan` already proves the WOFF2 files are valid SFNT payloads wrapped in WOFF2, so they can be losslessly decompressed offline.
- Recommended conversion (build time, not runtime):
  1. `pip install fonttools brotli` (or `fonttools ttLib.woff2 decompress`) and convert the 4 preloaded faces plus italics/other weights you need: `fonttools ttLib.woff2 decompress app/fonts/YSText-Regular.woff2 -o YSText-Regular.ttf` (or `.otf` if the payload is CFF; check with `fc-scan --format '%{fontformat}'` / `fonttools ttLib.TTFont(...).sfntVersion`). WOFF1 can be decompressed with `fonttools ttLib.woff2`/`woff` utilities as well.
  2. Bundle converted fonts in `YandexMusic.app/Contents/Resources/Fonts/` (update `build.sh` to `cp -R` them; Blood `std.sys.Env`/`Fs` can locate `NSBundle`/executable-relative Resources; the simplest deterministic path is `Contents/Resources/Fonts/<name>.ttf` via `std.sys.Env` or `CFBundle`).
  3. Add FFI symbols in `blood/package.blood`: `CTFontManagerRegisterFontsForURL` (with `kCTFontManagerScopeProcess = 1`, URL from `NSURL fileURLWithPath:` which Blood already has in `Mac.file_url`), optionally `CTFontManagerCopyAvailablePostScriptNames` for verification, `CTFontCreateWithName`, `CTFontCreateCopyWithSymbolicTraits` (italic). All are in CoreText/CoreFoundation (already linked).
  4. Register once before `Atlas.cut`; use PostScript names from `fc-scan %{postscriptname}` (e.g. `YSText-Regular`, `YSText-Medium`, `YSText-Bold`, `YSMusicHeadline-Bold`; verify after decompression).
  5. Extend `bloodkit.Atlas` (`kit/atlas.blood`): replace `face_spec(style) -> (u32, f64)` with `(postscript_name, size, weight)` and create fonts with `CTFontCreateWithName(CFString, size, NULL)` instead of `CTFontCreateUIFontForLanguage`. Suggested style map matching official:
     - `Display` 103 px → YS Music Headline Bold (official Vibe display 103 px on the reference screenshot; official token `headline-xxxxxl` is 80 px and Vibe play button 32/34 px)
     - `Hero` 48 → YS Music Headline Bold
     - `Page` 32 → YS Music Headline Bold
     - `Title` 24 → YS Music Headline Bold
     - `Strong` 14 → YS Text Bold (700) — official controls/labels are YS Text Medium/Bold; current Blood `Strong` uses system bold
     - `Body` 14 → YS Text Medium (500)
     - `Small` 13 → YS Text Medium (500)
  6. Keep ASCII 95 + Cyrillic 96 + Latin-1 + extras coverage; YS Text has full Cyrillic/Latin. Add italic faces only if lyrics/italic UI is needed. WOFF2 files are ~0.6 MB total for the 4 core faces; TTF will be ~0.8–1.2 MB, easily bundleable.
- Legal note: the official app ships these fonts; redistribution rights are not verified by this analysis. For a personal/native parity client bundling the extracted faces is technically straightforward; for public distribution confirm the YS font license or substitute with a metric-compatible fallback.

Selected copies: `selected-assets/fonts/*.woff2` (all 15), `selected-assets/css/fonts.css`.

---

## 2. Icons

### 2.1 `app/icons/sprite.svg` anatomy

- One SVG sprite, **455,241 bytes**, `<defs>` with **270 `<symbol>`** entries in **154 base families** (`id="<family>_<size>"`), nearly all a single `fill-rule="evenodd"` path (some clip-path `<g>`), 371 `currentColor` occurrences. Symbols have `fill="none"`, paths inherit/rely on currentColor in CSS/`<use>` context.
- ViewBox / size convention (tokens `--ym-icon-size-*`):

| suffix | token | px | viewBox in sprite (majority) |
|---|---|---:|---|
| `_xxxs` | `--ym-icon-size-xxxs` | 18 | `0 0 18 18` (13 of 16; exceptions `add_xxxs`, `crown_xxxs` etc use 20, `close_outlined_xs` special) |
| `_xxs` | `--ym-icon-size-xxs` | 20 | `0 0 20 20` (66 of 76; some 24 / 64 / 19x12) |
| `_xs` | `--ym-icon-size-xs` | 24 | `0 0 24 24` (63 of 75; some 28 / 32 / 20 / 18 / `-1 0 24 24`) |
| `_s` | `--ym-icon-size-s` | 28 | `0 0 28 28` (12 of 14) |
| `_m` | `--ym-icon-size-m` | 32 | `0 0 32 32` (33 of 35) |
| `_l` | `--ym-icon-size-l` | 40 | `0 0 40 40` (13 of 14; `speed_*` uses 24 for some) |
| `_xl` | `--ym-icon-size-xl` | 48 | `0 0 48 48` (7 of 9) |
| `_xxl` | `--ym-icon-size-xxl` | 64 | `0 0 64 64` (7 of 10) |
| `_xxxl` | `--ym-icon-size-xxxl` | 72 | `0 0 72 72` (attention_xxxl) |
| no suffix | — | component-specific | brand wordmarks/lockups: e.g. `musicLogoCenterRu` 327x40, `musicLogoLeftRu` 171x48, `musicLogo` 48x48, `yandexPlusRu` 408x60, `yandexBooksRu` 676x96, `yandexPayRu` 136x49, `kinopoiskRu` 330x45, `bandlink` 52x52, `plus` 24x24, `plusOutlined` 30x30, `macos`/`windows` 20x20 etc. |

### 2.2 How the official app uses them

- React `Icon` component (`app/_next/static/chunks/7984-3d531ee1f2c9bdd7.js`, also duplicated in `4162-*`, `8934-*`, etc.) keeps a runtime map `{ add_xxxs: "/icons/sprite.svg#add_xxxs", … }` for every symbol. It renders:
  `<svg class="_root_size_<size> <component class>" aria-hidden><use xlinkHref="/icons/sprite.svg#<variant>_<size>"/></svg>`.
- `_root_size_<size>` CSS (`1d39…`/component CSS) sets `width/height: var(--ym-icon-size-<size>)`; so the CSS box is the token size while the `<symbol>` viewBox is the design grid (e.g. an `_xxs` icon is drawn in a 20 px box).
- `app/index.html` has only 3 static sprite references (`arrowLeft_xxs`, `attention_xxl`, `musicLogo`) because icons are rendered client-side; CSS has 51 `mask-image` rules (used for cards, glow masks, Vibe widget leaf mask, shimmer etc.), but **no direct `url(...sprite.svg#...)` CSS mask** — masks are data-URI/inline assets, icons are `<use>`.
- Reference demo `/Users/yakushev/Desktop/YM/css/icons.css` takes a different approach: 24 px PNG masks per icon (`.icon.<name> { --glyph: url(data:image/png;base64,…) }`, 26 CSS lines).

### 2.3 Full symbol inventory (154 families × variants)

`addToPlaylist_xxs`; `add_l, add_xxs, add_xxxs`; `adult_s, adult_xs, adult_xxs, adult_xxxs`; `album_l, album_s, album_xl, album_xs, album_xxs`; `arrowDown_xs, arrowDown_xxs, arrowDown_xxxs`; `arrowLeft_xs, arrowLeft_xxs`; `arrowRight_xs, arrowRight_xxs, arrowRight_xxxs`; `artist_xxs`; `attention_xxl, attention_xxxl`; `bandlink`; `bucket_xxs`; `cast_xs`; `chain_xs, chain_xxs`; `chartDown_xxs`; `chartNew_xxs`; `chartSame_xxs`; `chartUp_xxs`; `check_xs, check_xxl, check_xxs, check_xxxs`; `clip_xl, clip_xxs`; `close_filled_xs`; `close_outlined_xs`; `close_xs, close_xxs, close_xxxs`; `code_xxs`; `collections_m, collections_selected_m`; `complain_l,m,s,xl,xs,xxl,xxs,xxxl,xxxs` (all 24x24 variants); `crown_xxs`; `dislike_s,xs,xxs`; `disliked_s,xs,xxs`; `donation_xxxs`; `download_l, download_xxs`; `downloaded_xxs`; `dragDots_xxs`; `edit_xxs`; `exclamation_s,xs,xxs,xxxs`; `explicit_s,xs,xxs,xxxs`; `eye_crossed_xxs`; `filter_xs, filter_xxs`; `fullscreen_xs`; `gift_xxs`; `googlePlay`; `history_m`; `home_m, home_selected_m`; `huaweiAppGallery`; `infinity_xs`; `info_xxs`; `kids_m, kids_selected_m`; `kinopoiskEn, kinopoiskRu`; `lightning_xxs`; `likeVariant_xxs`; `like_l, like_m, like_xs, like_xxs`; `likedVariant_s, likedVariant_xxs`; `liked_m, liked_xs, liked_xxs`; `link_rounded_xxs`; `link_xxs`; `listen_xxxs`; `liteVersion_xs`; `lock_m, lock_xs, lock_xxs`; `lyrics_xxs`; `macos, macos_xxs`; `menuArrow_xxs`; `moreOutlined_xxs, moreOutlined_xxxs`; `more_m, more_xs, more_xxs`; `musicLogo`; `musicLogoCenterEn, musicLogoCenterRu`; `musicLogoLeftEn, musicLogoLeftRu`; `navigationCollection_selected_xs, navigationCollection_xs`; `navigationConcerts_selected_xs, navigationConcerts_xs`; `navigationForYouAndTrends_selected_xs, navigationForYouAndTrends_xs`; `navigationKids_selected_xs, navigationKids_xs`; `navigationMuzmarket_m, navigationMuzmarket_xs`; `navigationMyVibeNDA_xs`; `navigationMyVibe_xs`; `navigationNonMusic_selected_xs, navigationNonMusic_xs`; `navigationPlus_xs`; `navigationSearch_xs`; `next_xs, next_xxl, next_xxs`; `non_music_m, non_music_selected_m`; `note_l,m,s,xl,xs,xxs,xxxs`; `offline_xxl`; `pause, pause_m, pause_xs, pause_xxs`; `pauseVibe_s`; `pause_filled_l,m,xl,xs,xxl`; `pencil_xxs`; `picture_s, picture_xl, picture_xs`; `pin_filled_xs, pin_filled_xxs`; `pin_xs, pin_xxs`; `play, play_m, play_xs, play_xxs, play_xxxs`; `playLast_xxs`; `playNext_xxs`; `playQueue_m, playQueue_xs, playQueue_xxs`; `playVibe_s`; `play_filled_l,m,xl,xs,xxl`; `playlist_s, playlist_xl, playlist_xs`; `plus`; `plusOutlined, plusOutlined_m`; `podcasts_xxs`; `previous_xs, previous_xxl, previous_xxs`; `repeat_infinity_one_xs, repeat_infinity_one_xxs`; `repeat_infinity_xs, repeat_infinity_xxs`; `repeat_one_xs, repeat_one_xxs`; `repeat_xs, repeat_xxs`; `reset_xxs, reset_xxxs`; `rewindBackwards_xs, rewindBackwards_xxs`; `rewindForward_xs, rewindForward_xxs`; `ruble_m, ruble_xxs, ruble_xxxs`; `search_l, search_m, search_xs, search_xxl`; `search_selected_m`; `settings_xs, settings_xxs`; `share_m, share_xxs`; `shuffle_xs, shuffle_xxs`; `site_xs`; `speed_1_25x_centered_m,xs`, `speed_1_25x_l`; `speed_1_5x_centered_m,xs`, `speed_1_5x_l`; `speed_1_75x_centered_m,xs`, `speed_1_75x_l`; `speed_1x_centered_m,xs`, `speed_1x_l`; `speed_2x_centered_m,xs`, `speed_2x_l`; `syncLyrics_m, syncLyrics_xs, syncLyrics_xxs`; `thumbDown_xs, thumbDown_xxs`; `thumbUp_xs, thumbUp_xxs`; `ticket_m, ticket_selected_m`; `trailer_xs, trailer_xxs`; `twoUsers_xxs`; `unavailable_xl, unavailable_xs`; `unpin_xxs`; `upload_xxs`; `users_xxxs`; `vibe_xxs`; `volumeOff_xs`; `volume_xs`; `windows, windows_xs`; `yandexBooksEn/Ru`; `yandexPayEn/Ru`; `yandexPlusEn/Ru`.

### 2.4 Mapping to Blood's hand-drawn icons — status and gaps

Blood icon primitives are in `blood/app/draw.blood:171-368`: `icon_burst`, `icon_search`, `icon_music`, `icon_sliders`, `icon_library`, `icon_heart`, `icon_dislike`, `icon_shuffle(_arrows)`, `icon_repeat`, `icon_prev`, `icon_next`, `icon_pause`, `icon_volume`, `icon_queue`, `icon_lyrics`, `icon_more`, `icon_pin`, `icon_download`, `icon_return`, `icon_chevron`; several are drawn from `c.rect`/`c.circle`/`c.triangle`, others from font glyphs (`♥ ♡ ↻ × + ↻ ‹ ›`). Navigation mapping (`draw_nav_icon2`): Search=`icon_search`, My Vibe=`icon_burst`, Home=`icon_music`, Settings=`icon_sliders`, Collection=`icon_library` (heart+bar) — note Blood's nav order is Search, Vibe, Home, Settings, Collection, while official nav items are `navigationSearch_xs`, `navigationMyVibe_xs`, `navigationForYouAndTrends_xs`, `navigationCollection_xs` (primary set), plus `navigationNonMusic_xs`, `navigationKids_xs`, `navigationConcerts_xs`, `navigationPlus_xs`, `navigationMuzmarket_xs`, `navigationMyVibeNDA_xs`.

| UI area | Official sprite symbol(s) | Blood current | Verdict / action |
|---|---|---|---|
| Logo / sun | `musicLogo` (48), `musicLogoLeftRu/En` (171/138x48), `musicLogoCenterRu/En` (327/276x40) | `icon_burst` (sun with squares) | **Wrong** — hand-drawn burst is not the Yandex Music note-in-circle logo. Bundle official `musicLogo*` paths as vector/raster. |
| Nav Search | `navigationSearch_xs` (24) | `icon_search` (ring+handle) | Approximate; stroke weight/shape differs. |
| Nav My Vibe | `navigationMyVibe_xs` (24), `vibe_xxs` (20), `navigationMyVibeNDA_xs` | `icon_burst` | **Wrong** — official Vibe glyph is a wave/`vibe` mark, not a sun burst. |
| Nav Home / For you & trends | `navigationForYouAndTrends_xs` (24), `navigationForYouAndTrends_selected_xs` | `icon_music` (note) | **Wrong** — official nav uses a home/trends glyph; note glyph is `note_*`. |
| Nav Collection | `navigationCollection_xs` (24), `collections_m` (32), `collections_selected_m` | `icon_library` (heart + shelf bars) | **Wrong** — official is a collection/vinyl/library glyph, not heart+bars. |
| Nav Settings | `settings_xs` (24), `settings_xxs` (20) | `icon_sliders` | **Wrong** — official is gear/settings glyph (also `settings_xs` is not sliders). |
| Like / Liked | `like_xs, like_xxs, like_l, like_m`, `liked_xs, liked_xxs, liked_m`, `likeVariant_xxs`, `likedVariant_s, likedVariant_xxs` | `icon_heart` uses `♥` text glyph; unliked uses `♡` text | **Wrong** replacement — should use official filled/outline heart paths; current typographic glyph mismatches size/weight/centering and doesn't support like scale animation (official `LikeButton_scale` 1→1.1→1, 0.2s). |
| Dislike / Disliked | `dislike_xs, dislike_xxs, dislike_s`, `disliked_xs, disliked_xxs, disliked_s` | `icon_dislike` = `♡` + 4 squares | **Wrong** — official is thumb-down style; `thumbDown_xs/xxs`, `thumbUp_xs/xxs` also exist. |
| Shuffle | `shuffle_xs, shuffle_xxs` | `icon_shuffle_arrows` (two bars + triangles) | Approximate; wrong proportions. |
| Repeat / Repeat one / Infinity | `repeat_xs, repeat_xxs`, `repeat_one_xs, repeat_one_xxs`, `repeat_infinity_xs, repeat_infinity_xxs`, `repeat_infinity_one_xs/xxs` | `icon_repeat` = `↻` glyph, no repeat-one/infinity states | **Wrong + missing states** — Blood `repeat_mode` has 0/1/2 but always draws `↻`. |
| Prev / Next | `previous_xs, previous_xxs, previous_xxl`, `next_xs, next_xxs, next_xxl` | `icon_prev`/`icon_next` bars+triangles | Approximate (official is skip-track with bar; `rewindBackwards/Forward` are 10/30s arrows). |
| Play / Pause | `play, play_m, play_xs, play_xxs, play_xxxs`, `play_filled_l/m/xl/xs/xxl`, `pause, pause_m, pause_xs, pause_xxs`, `pause_filled_*`, `playVibe_s`, `pauseVibe_s` | `icon_pause` bars, play triangle drawn in `draw_vibe_screen`/`listen_pill` | Approximate; **missing** `playVibe_s`/`pauseVibe_s` (SVG 28px Vibe transport), `play_filled_*`. |
| Volume / Mute | `volume_xs` (24), `volumeOff_xs` (24) | `icon_volume` (speaker + 3 squares) | **Wrong + missing mute state** — official has proper waves and `volumeOff_xs`. |
| Queue / PlayQueue | `playQueue_xs, playQueue_xxs, playQueue_m` | `icon_queue` (3 dots+lines) | Approximate. |
| Lyrics / Sync lyrics | `lyrics_xxs` (20), `syncLyrics_xs/xxs/m` | `icon_lyrics` (lines + bars) | Approximate; sync lyrics state missing. |
| More / Menu | `more_xs, more_xxs, more_m`, `menuArrow_xxs`, `moreOutlined_xxs/xxxs` | `icon_more` 3 dots | Approximate; menu arrow missing. |
| Pin / Unpin | `pin_xs, pin_xxs, pin_filled_xs, pin_filled_xxs`, `unpin_xxs` | `icon_pin` diagonal squares | Approximate; **missing unpin**. |
| Download / Downloaded | `download_xxs, download_l`, `downloaded_xxs` | `icon_download` arrow + tray | Approximate; **missing downloaded state**. |
| Return / Back / Arrows / Chevron | `reset_xxs/xxxs`, `arrowLeft_xs/xxs`, `arrowRight_xs/xxs/xxxs`, `arrowDown_xs/xxs/xxxs`, `rewindBackwards_*`, `rewindForward_*` | `icon_return`, `icon_chevron` uses `‹ ›` glyphs | **Wrong** for chevrons (font glyph vs path); missing 10/30s rewind buttons. |
| Explicit badge | `explicit_xxs, explicit_xs, explicit_s, explicit_xxxs` | `draw_explicit` hand-drawn rounded square + "18+"? (screens.blood:9-21) | Verify visual parity; official path is "EXPLICIT" badge box. |
| Add / Plus / Plus badge | `add_xxs, add_xxxs, add_l`, `plus`, `plusOutlined`, `plusOutlined_m`, `navigationPlus_xs` | Drawn `+` text/plus badge | Approximate; brand Plus gradient badge uses `icon_plus_badge` custom; official uses Yandex Plus gradient wordmark. |
| Search / Filter / Close / Check / Exclamation / Info | `search_xs/m/l/xxl`, `search_selected_m`, `filter_xs/xxs`, `close_xs/xxs/xxxs`, `close_filled_xs`, `close_outlined_xs`, `check_xs/xxs/xxxs/xxl`, `exclamation_s/xs/xxs/xxxs`, `attention_xxl/xxxl`, `info_xxs`, `eye_crossed_xxs` | `icon_search`, `×` text, `↻` text, no check/filter/info/exclamation icons | **Missing** most utility icons (filter, close variants, check, info, exclamation, eye-crossed). |
| Share / Link / Chain / Cast / Code / Site | `share_m, share_xxs`, `link_xxs`, `link_rounded_xxs`, `chain_xs, chain_xxs`, `cast_xs`, `code_xxs`, `site_xs` | None | Missing. |
| Editing / Moderation | `edit_xxs`, `pencil_xxs`, `complain_*` (9 sizes), `bucket_xxs`, `dragDots_xxs`, `upload_xxs`, `gift_xxs`, `crown_xxs`, `lock_m/xs/xxs`, `donation_xxxs`, `ruble_m/xxs/xxxs`, `ticket_m/selected_m`, `users_xxxs`, `twoUsers_xxs`, `adult_*` | None | Missing (needed for context menus/modals/settings). |
| Playback extras | `speed_1x/1_25x/1_5x/1_75x/2x(_centered)` (3 sizes each), `playNext_xxs`, `playLast_xxs`, `trailer_xs/xxs`, `clip_xl/xxs`, `picture_s/xs/xl`, `fullscreen_xs`, `infinity_xs`, `syncLyrics_*` | None | Missing (audiobooks/podcasts/speed/fullscreen/lyrics). |
| Charts / badges | `chartUp_xxs`, `chartDown_xxs`, `chartNew_xxs`, `chartSame_xxs`, `lightning_xxs`, `offline_xxl`, `unavailable_xs/xl`, `downloaded_xxs`, `listen_xxxs`, `liteVersion_xs` | None | Missing. |
| Content nav | `history_m`, `home_m`, `kids_m`, `non_music_m`, `collections_m`, `note_*`, `album_*`, `playlist_*`, `artist_xxs`, `podcasts_xxs`, `playVibe_s`, `clip_*` | Some covers gradients / music icon | Missing dedicated type icons. |
| Brand / platforms | `yandexPlusRu/En`, `yandexBooksRu/En`, `yandexPayRu/En`, `kinopoiskRu/En`, `bandlink`, `googlePlay`, `huaweiAppGallery`, `macos`, `macos_xxs`, `windows`, `windows_xs` | None | Missing. |

**Recommended Blood icon strategy:** do not keep growing the rect/circle/glyph approximations. Pre-rasterize the needed subset of sprite symbols (navigation set, transport, like/dislike, shuffle/repeat + one/infinity, volume/mute, queue, lyrics/sync, more, pin/unpin, download/downloaded, close/check/filter/info/exclamation, arrows/chevron/reset, explicit, plus, logo) from `sprite.svg` at 2x of their token size (18..64 px → 36..128 px) into a single R8 alpha icon atlas (white on transparent) at build time (e.g. `rsvg-convert`/`resvg` per symbol, keep `<symbol>` viewBox), or parse selected path `d` attributes once into `CGPath` via a small SVG-path parser and rasterize through CoreGraphics into the same atlas. Then add an `icon_quad` kind (sample alpha, tint with ink, optional 2x2 source) and preserve vector crispness at 1x/2x. Bundle `selected-assets/icons/sprite.svg` as the source of truth.

---

## 3. CSS / design tokens

### 3.1 Where tokens live and how theming works

- `app/_next/static/css/1d39aa9337a03444.css` (35,300 bytes) is the root token sheet: 186 `--ym-*` custom properties total across files; a complete dark block and light block each define **179 variables**; **69 differ** between dark and light.
- Blocks:
  - `@media(prefers-color-scheme:dark){:root{…dark…}}` and `@media(prefers-color-scheme:light){:root{…light…}}`
  - Explicit overrides: `.ym-dark-theme{…}` and `.ym-light-theme{…}` (same 179 vars each)
  - `.ym-font-music{--ym-font-heading:"YSMusic Headline",sans-serif;--ym-font-text:"YS Text",sans-serif}`
- Theme switching (`chunks/7161-d5a4fda3fe5c1acb.js` + `chunks/430-14f71b7548cd441b.js`):
  - Enum `Theme = { Dark: "dark", Light: "light" }`.
  - `ThemeProvider` (module 22110): initial state = `getThemeFromStorage()` (blackbox store key `"theme"`, `{expires:180}`) else `null`; subscribes to `window.matchMedia("(prefers-color-scheme: light)")`; `getSystemTheme()` returns `Light` when matches else `Dark`. If no stored theme, `setThemeToStorage(systemTheme)`.
  - `useLayoutEffect` calls module `47938`: `document.body.classList.remove("ym-dark-theme","ym-light-theme"); document.body.classList.add(className)` — i.e. the class goes on `<body>`, alongside `ym-font-music desktop`.
  - Also `document.body` class selector `.ym-dark-theme` / `.ym-light-theme` drives all component tokens.
  - Splash theme selection reads the same stored theme fallback to system (`chunks/app/(product)/layout-96e01d0e5659cf99.js:60826`).
- Blood equivalent: `theme_for(dark) -> Theme` struct (`blood/app/theme.blood`) + `theme_dark` flag in `App` persisted in settings; no system-follow and no token layer (colors hardcoded per struct field).

### 3.2 Color tokens — exact dark / light values (key subset; full 179 in `selected-assets/css/ym-tokens-dark-light.css`)

| Token (`--ym-…`) | Dark | Light |
|---|---|---|
| `background-color-primary-enabled-basic` | `#000` | `#f5f5f5` |
| `background-color-primary-enabled-content` | `#121212` | `#fff` |
| `background-color-primary-enabled-popover` | `#1a1a1a` | `#f5f5f5` |
| `background-color-primary-enabled-player` | `#141414` | `#999` |
| `background-color-primary-enabled-header` | `rgba(0,0,0,.5)` | `hsla(0,0%,100%,.24)` |
| `background-color-primary-enabled-menu` | `rgba(26,26,26,.7)` | `hsla(0,0%,96%,.7)` |
| `background-color-primary-enabled-overlay` | `rgba(0,0,0,.5)` | `rgba(0,0,0,.8)` |
| `background-color-primary-enabled-vibe` | `linear-gradient(180deg,#000,#141414)` | same |
| `background-color-primary-enabled-tooltip` | `#0449c8` | `#0449c8` |
| `background-color-secondary-enabled-blur` | `#3d3d3d` | `#d9d9d9` |
| `background-color-primary-enabled-shimmer` | `linear-gradient(90deg,rgba(41,41,41,.5) 40%,rgba(94,94,94,.3) 50%,rgba(41,41,41,.5) 60%)` | `linear-gradient(90deg,hsla(0,0%,69%,.5) 40%,hsla(0,0%,90%,.5) 50%,hsla(0,0%,69%,.5) 60%)` |
| `controls-color-primary-default-enabled` (accent) | `#ff0` | `#fe0` |
| `controls-color-primary-default-hovered` | `#dada0b` | `#f5e400` |
| `controls-color-primary-default-pressed` | `#ffff80` | `#fff780` |
| `controls-color-primary-default-focused_stroke` | `rgba(255,255,0,.5)` | `rgba(255,238,0,.5)` |
| `controls-color-primary-on_default-enabled` | `#000` | `#000` |
| `controls-color-primary-outline-enabled` | `#333` | `#e6e6e6` |
| `controls-color-primary-text-enabled` | `hsla(0,0%,100%,.5)` | `#666` |
| `controls-color-primary-text-enabled_variant` | `#e6e6e6` | `#1a1a1a` |
| `controls-color-primary-text-disabled` | `#4d4d4d` | `#4d4d4d` |
| `controls-color-primary-text-vibe` | `linear-gradient(180deg,hsla(0,0%,100%,.92) 8.63%,hsla(0,0%,100%,.72) 77.58%)` | `linear-gradient(167.52deg,rgba(0,0,0,.92) 27.43%,hsla(0,0%,4%,.92) 50.08%,rgba(35,35,35,.9) 95.09%)` |
| `controls-color-primary-text-vibe_icon` | `hsla(0,0%,100%,.72)` | `rgba(0,0,0,.9)` |
| `controls-color-secondary-default-enabled` | `hsla(0,0%,100%,.08)` | `rgba(0,0,0,.07)` |
| `controls-color-secondary-default-hovered` | `hsla(0,0%,100%,.12)` | `rgba(0,0,0,.1)` |
| `controls-color-secondary-default-pressed` | `hsla(0,0%,100%,.24)` | `hsla(0,0%,100%,.64)` |
| `controls-color-secondary-card-enabled` | `rgba(26,26,26,.9)` | `rgba(26,26,26,.9)` |
| `controls-color-secondary-card-hovered` | `rgba(51,51,51,.9)` | same |
| `controls-color-secondary-on_default-enabled` | `#e6e6e6` | `rgba(0,0,0,.9)` |
| `controls-color-secondary-on_default-enabled_variant` | `hsla(0,0%,100%,.5)` | `hsla(0,0%,100%,.64)` |
| `controls-color-secondary-text-enabled_variant` | `#fff` | `#e6e6e6` |
| `controls-color-secondary-outline-enabled_stroke` | `#4d4d4d` | `rgba(0,0,0,.3)` |
| `controls-color-secondary-outline-selected` | `#292929` | `#e6e6e6` |
| `controls-color-secondary-outline-selected_stroke` | `#e6e6e6` | `#000` |
| `controls-color-accent-default-enabled` | `#d5594d` | `#d5594d` |
| `controls-color-accent-default-hovered` | `#da6c62` | `#da6c62` |
| `controls-color-accent-default-pressed` | `#fff1cc` | `#fff1cc` |
| `controls-color-plus-default-enabled` | `linear-gradient(90deg,#ff5c4d,#eb469f 30%,#8341ef 75%,#3f68f9)` | same |
| `controls-color-plus-default-hovered` | same with `.9` alpha stops | same |
| `controls-color-plus-on_default-enabled` | `hsla(0,0%,100%,.9)` | same |
| `logo-color-primary-enabled` | `#fff` | `#000` |
| `logo-color-primary-player` | `#ff0` | `#fe0` |
| `logo-color-primary-text` | `#ff0` | `#000` |
| `message-color-error-text-enabled` | `#fb2904` | `#fb2904` |
| `message-color-successful-text-enabled` | `#37c84f` | `#37c84f` |
| `slider-color-primary-enabled` | `#e6e6e6` | `#e6e6e6` |
| `slider-color-primary-progress` | `hsla(0,0%,100%,.16)` | `rgba(0,0,0,.16)` |
| `surface-color-primary-enabled-list` | `hsla(0,0%,100%,.08)` | `rgba(0,0,0,.08)` |
| `surface-color-primary-enabled-entity` | `rgba(0,0,0,.64)` | `rgba(77,77,77,.5)` |
| `outline-color-primary-disabled` | `hsla(0,0%,100%,.04)` | `rgba(0,0,0,.1)` |

Shadows are **color tokens**, not composed shadows (component CSS composes e.g. `box-shadow:0 .0625rem 1.5rem 0 var(--ym-shadow-xl),0 -.0625rem 1.5rem 0 var(--ym-shadow-s)`):

| Token | Dark | Light |
|---|---|---|
| `--ym-shadow-xxs` | `rgba(0,0,0,.08)` | `rgba(0,0,0,.12)` |
| `--ym-shadow-xs` | `rgba(0,0,0,.16)` | `hsla(0,0%,100%,.16)` |
| `--ym-shadow-s` | `rgba(0,0,0,.24)` | `hsla(0,0%,100%,.24)` |
| `--ym-shadow-m` | `rgba(0,0,0,.32)` | `hsla(0,0%,100%,.32)` |
| `--ym-shadow-l` | `rgba(0,0,0,.4)` | `hsla(0,0%,100%,.4)` |
| `--ym-shadow-menu` | `rgba(0,0,0,.48)` | `rgba(0,0,0,.16)` |
| `--ym-shadow-xl` | `rgba(0,0,0,.48)` | `hsla(0,0%,100%,.48)` |
| `--ym-shadow-xxl` | `rgba(0,0,0,.56)` | `hsla(0,0%,100%,.56)` |
| `--ym-shadow-xxxl` | `rgba(0,0,0,.64)` | `hsla(0,0%,100%,.64)` |
| `--ym-shadow-modal-s` / `-modal-xl` | `rgba(0,0,0,.24)` / `.48` | same |

### 3.3 Spacing, radii, icon sizes, z-index, duration

| Group | Values (rem → px) |
|---|---|
| Spacer sizes | `xxxxs` 0.125 (2), `xxxs` 0.25 (4), `xxs` 0.375 (6), `xs` 0.5 (8), `s` 0.625 (10), `m` 0.75 (12), `l` 1 (16), `xl` 1.25 (20), `xxl` 1.5 (24), `xxxl` 2 (32), `xxxxl` 2.5 (40), `xxxxxl` 3 (48) |
| Radius sizes | `xs` 0.25 (4), `s` 0.375 (6), `m` 0.5 (8), `l` 0.75 (12), `xl` 1 (16), `xxl` 1.5 (24), `xxxl` 6.25 (100), `round` 50% |
| Icon sizes | `xxxs` 1.125 (18), `xxs` 1.25 (20), `xs` 1.5 (24), `s` 1.75 (28), `m` 2 (32), `l` 2.5 (40), `xl` 3 (48), `xxl` 4 (64), `xxxl` 4.5 (72) |
| z-index | header 200, player 300, popover 400, popover_level_up 401, modal 500, notification 600, overlay 700, loader 999; splash root 1002; Vibe debug 1000/1001 |
| durations | `--ym-duration-transition: 0.2s` (one override `0.3s`), `--ym-duration-transition-delay: 0.1s` |
| layout | `--navbar-full-width: 12.75rem` = **204 px**, `--navbar-collapsed-width: 4.5rem` = **72 px**, nav transition width .15s; `--player-bar-height: 5rem` = 80 px (mobile/reduced variant 4.125rem = 66 px); `--gap-between-contents` etc.; Vibe: `--play-button-size: 4rem` (64 px; mobile 6rem=96), `--album-cover-size: 6rem` (96 px; small height 4rem), `--vibe-player-progress-height: 4rem` (64 px; mobile 3.5rem), `--player-block-height: 16.75rem` (268 px; mobile 11.5rem), VibePlayerBar width `min(48rem,100%)` = 768 px (mobile `min(28.75rem,100%)` = 460 px) |

Note the official desktop sidebar is **204 px** (collapsed 72 px), not the reference `--rail: 224px`. Blood uses `SIDEBAR_WIDE 224`, `SIDEBAR_MID 204`, `SIDEBAR_NARROW 80` (`draw.blood:5-9`), so wide/narrow are 20 px / 8 px off official; player 80 px and panel radius 16 px match official `player-bar-height 5rem` and `radius-xl`.

### 3.4 Glass / blur / gradients / motion

- 92 `backdrop-filter` occurrences, 125 gradient occurrences, 51 `mask-image` rules.
- Main blur recipes:
  - Sticky/inner/header backdrop: `backdrop-filter: blur(.5rem) brightness(100%) saturate(140%)`, background `linear-gradient(180deg, var(--ym-background-color-primary-enabled-content), transparent 50%)`, height 200% with mask `linear-gradient(180deg,#000 0 50%,transparent 50% 100%)`.
  - Carousel controls: `backdrop-filter: blur(1rem) brightness(100%) saturate(140%)`.
  - Popover / VibeSettings / Equalizer presets: `backdrop-filter: saturate(180%) blur(.9375rem)` (15 px) + `background-color: var(--ym-background-color-primary-enabled-popover)` + 1 px border `var(--ym-outline-color-primary-disabled)` + radius `--ym-radius-size-xl` (16 px) + shadow `0 1px 24px 0 var(--ym-shadow-xl), 0 -1px 24px 0 var(--ym-shadow-s)`.
  - Vibe context chips / settings toggle: `backdrop-filter: blur(3.125rem)` (50 px); VibeContext chip radius `--ym-radius-size-xxxl` (100 px), `padding-block-end:.875rem`, inline padding from spacer tokens; bg `--ym-controls-color-secondary-default-enabled`, color `--ym-controls-color-secondary-on_default-enabled`, gap 4 px, max-width 80% mobile.
  - Context menus / notifications: `saturate(180%) blur(.9375rem)`.
  - VibeCardView uses `:after` full-size `backdrop-filter: blur(var(--blur-size))` with `mask-image: linear-gradient(135deg,#000,#000 30%,transparent 50%,#000 70%,#000)` for the card halo; disabled (`blur:none`, opacity 0) while loading.
- Material-like glass also exists in the reference demo (`/Users/yakushev/Desktop/YM/css/components.css`) and Blood implements a custom `glass` shader in `kit/shaders.blood` (quarter-res shrink + 17-tap separable Gaussian + refraction/bend/grain/rim); official values above are the target tuning.
- 137 keyframes. Representative UI motion: `LikeButton_scale`/`PinButton_scale`/`PlayQueueButton_scale`/`SyncLyricsButton_scale` 1→1.1→1 .2s; unscale shake ±1 px; `_ripple`/`Vibe*_ripple` scale(4) opacity 0 (0.6s linear, triggered on press); `PlayingAnimation_bubble-out` 0.7s ease-in-out infinite both (1.6→1→1.6) on the yellow 8 px bubble; `PlayButton_applying-setting` 50% opacity 1s linear infinite; `VibePage_meta-fade-in` .5s; WordsCard appear/pulse; `SplashScreen_fade-out` .2s; `MainSuspenseLoader_heartbeat` 1→1.2→1; Toastify bounce/slide/zoom set; `_rotate` 1turn spin; `AnimatedSearchInput*` gradient blur/mask sweeps; `QueryToVibeBase_caption-pulse` 2s; `Equalizer_enter-collapse` max-height 20.75rem; `PlayQueue*` track reorder slide/spring; `WheelMobileBlur` etc; `WheelMobile_tap-scale` .95; `WheelMobileBlades_wheel-cards-in`.
- Breakpoints: dominant `max-width:767.98px` (570 rules) / `min-width:768px` (56); `max-width:1024px` (63); `min-width:1920px` (36); `min-width:960px` (33); `min-width:360px/500px/890px` (30 each); `1024–1920` (30); `min-width:1280px` (21); `max-width:480px` (20); `max-width:1060px` (16); `1690–1920` (14); `1240–1400` (13); `1400–1690` (13); `1550–1920` (11); `1240–1550` (10); reduced-motion queries 333 (plus 93 `screen and`), `any-hover:hover`, `forced-colors:active`. Vibe also uses **container queries** `container-name: vibe-page; container-type: size` with `max-height: 800/640/560/540/480px`, `max-aspect-ratio: 3/2`.
- Vibe animation canvas responsive CSS (`a32f5b59dfe74d9f.css`):
  - `.VibeAnimation_root` `opacity:0; transition: opacity 1s ease-in-out`; visible/enter/exit states `opacity:.8`; enter from 0, exit to 0 (timeout 1000 ms in React transition).
  - canvas forced square `100vw×100vw`; `@media(max-width:1600px)` 120vw; `@max-width:1366px` 140vw; `@max-width:1024px` 120vh. It is centered by parent (`VibePage_vibeAnimation` `position:absolute; top:50%; left:50%; transform:translate(-50%,-50%); width:250%`; mobile `width:220%`; pointer-events:none; z-index 0; hidden opacity 0 when big-card panel opens).
  - Edge fade: wrapper `div` `box-shadow: 0 0 1.875rem 1.875rem var(--ym-background-color-primary-enabled-content)` and `div:before` inset same 30 px shadow (so the square blends into page bg), plus `:after` bottom gradient `linear-gradient(1turn, var(--ym-background-color-primary-enabled-content) 0, hsla(0,0%,5%,0) 100%)`, height `6.25rem` (100 px). Under `prefers-reduced-motion:reduce` transitions are removed.

### 3.5 Compare with reference demo tokens and Blood `theme.blood`

Reference `/Users/yakushev/Desktop/YM/css/tokens.css` is a subset matching the dark screenshot: `--canvas:#000; --surface:#121212; --edge:#1b1b1b; --selection:#252525; --control:#333; --line:#4d4d4d; --ink:#e6e6e6; --secondary:#ffffff80; --accent:#ffff05; --pink:#d3166f; --book-olive:#6d6d5f; --book-purple:#60357e; --book-berry:#912061; --playlist-gradient:linear-gradient(#3d3d3d,var(--surface) 340px); --rail:224px; --gutter:12px; --inset:24px; --player:80px; --row:56px; --size:40px; --cover:204px;` and typography `--display:700 103px/1 "YS Music"; --hero:700 48px/52px; --page:700 32px/36px; --section:700 24px/26px; --subtitle:700 20px/24px; --lead:500 16px/20px "YS Text"; --body:500 14px/20px; --label:700 14px/20px; --caption:500 13px/18px;`. It has no light theme and no 179-token system.

Blood `app/theme.blood` vs official:

| Item | Blood dark | Official dark | Blood light | Official light | Gap |
|---|---|---|---|---|---|
| Accent | `#FFFF05` | `#FF0` (`#ff0`) | `#FFDB4D` | `#FE0` (`#fe0`) | Light accent is too orange (`#FFDB4D` vs `#FE0`); hover/pressed/focus variants absent |
| Accent text (link/active) | `#FFFF05` | `#dada0b` hover; `#e6e6e6` text; primary text 50% white | `#707000` | `#0449c8`? (`controls-color-primary-text-hovered` light `#0449c8`; `text-enabled` `#666`; `text-enabled_variant` `#1a1a1a`) | Blood uses yellow text for active/primary links; official uses `#e6e6e6`/`#1a1a1a` with yellow reserved for fills/outlines and hover `#dada0b` |
| Background top/bottom | `#000` | basic `#000`, content `#121212`, vibe gradient `linear-gradient(180deg,#000,#141414)` | `#F5F5F5` / `#EDEEF0` | basic `#f5f5f5`, content `#fff` | Blood light uses gray `#EDEEF0` bottom not in official tokens; content panel should be `#121212`/`#fff` |
| Surface/card | `#121212` | content `#121212` | `#FFFFFF .97` | `#fff` | close |
| Elevated / chip / control | `#252525` / `#333333` | popover `#1a1a1a`; secondary-default 8% white; outline `#333` | `#EBEBEB` / `#E4E4E4` | popover `#f5f5f5`; secondary-default 7% black; outline `#e6e6e6` | Blood lacks translucent token model; light values not from official |
| Player bg | `#333333` | **`#141414`** | `#FFFFFF .97` | `#999` (per token; player bar in dark clearly `#141414`) | Blood player dark `#333` is substantially lighter than official `#141414` |
| Sidebar | `#000` | basic `#000` / menu `rgba(26,26,26,.7)` | `#FFFFFF .9` | basic `#f5f5f5` / menu `hsla(0,0%,96%,.7)` | translucency/glass menu not modeled |
| Border | white .07 | outline disabled white .04; secondary outline `#4d4d4d` 1px | black .08 | outline `rgba(0,0,0,.1)`/`.3` | |
| Text | `#E6E6E6` | enabled_variant `#e6e6e6`; enabled 50% white | `#1A1A1A` | `#1a1a1a`; enabled `#666` | Blood `dim` dark = white 50% matches `--ym-controls-color-primary-text-enabled`; light `dim #666` matches |
| Faint | `#808080` | disabled `#4d4d4d` | `#666666` | `#4d4d4d` | |
| Danger / good | `#FF6B6B` / `#48D17D` | error `#fb2904`; success `#37c84f` | `#D64545` / `#188F50` | same `#fb2904`/`#37c84f` | Blood danger/good are soft custom colors, not official semantic colors |
| Pink | `#D3166F` | no `pink` token; `#d5594d` accent is a muted terracotta; `#ff0` primary | same | | Blood pink is used for brand-ish gradient covers/decoration only |
| Glass | white .08 | secondary-default 8% dark / 7% black light; blur 50px context | black .06 | same | value close but Blood glass shader effect differs from official `backdrop-filter` |
| Hero gradient | `#3D3D3D`→`#121212` | page header gradient `linear-gradient(180deg, #3d3d3d, var(--surface) 340px)` in reference | `#E3E3E3`→`#FFF` | no direct official token; header uses color-mix of cover color (`--cover-color`, light alpha .48 vs dark .4, and `--track-color`/`--lumen-color`) | official page header is cover-color-driven, Blood has fixed gray |
| Cover placeholders | 8 hardcoded two-stop gradients (`cover_colors`) | official shows real covers with shimmer; fallback placeholders remote | same | | Blood procedural gradients are fallback only, fine |

Also missing in Blood `Theme`: `--ym-controls-color-plus-default-*` (Plus gradient), `--ym-background-color-primary-enabled-shimmer`, `--ym-controls-color-primary-text-vibe` gradient, `--ym-logo-color-primary-player` light `#fe0` vs dark `#ff0`, focus-stroke tokens, overlay/tooltip/header/menu tokens, shadow color scale, z-index scale, duration tokens, and a system-follow theme mode.

---

## 4. Vibe / «Моя волна» visual + audio reaction — deep analysis

### 4.1 Components and where Vibe appears

Official Vibe surfaces (CSS names → files):
1. **Full-page Vibe backdrop** — `VibePage_vibeAnimation` wrapping `VibeAnimation` (`chunks/7404.0974d47a589a3a24.js` module 47404/55758/89171; also split into `chunks/9171.603444516124fc83.js`). Contains either live `<canvas>` shader or `VibeFallbackAnimation` `<video>` mp4.
2. **Home Vibe block** — `VibeBlock_vibeAnimation` (`chunks/4292-fc3cf8ef6fab98b6.js` around 52917): experiment `WebNextShaderFallbackEnabled === "on"` → `VibeFallbackAnimation` (mp4); else `VibeAnimation` shader (canvas). Block layout: flex row centered; controls min-width 23.125rem (370 px; responsive 350/300/250 px); play button 3.875rem (62 px) max-width 20.4375rem; freemium canvas opacity .8.
3. **Home/section Vibe widget** — `VibeWidgetAnimation` (`chunks/2179.70cec0da6e153075.js` module 2179/69562/84834; duplicate fallback in `chunks/9562.02186dc4f23fc09d.js`). Live shader or `VibeWidgetFallbackAnimation`: remote image mask `avatars.mds.yandex.net/get-music-misc/2419084/img.69c4e2a11982013a65e2121b/%%` (400 px mask) + remote 400 px image (`34161/img.69f094ae...` when `appearance.image === "reshuffle"`), `mix-blend-mode: luminosity`, colored variant via `backgroundColor` + `maskImage`, wrapper mixBlendMode from `appearance.blendMode`; CSS `fallback {inline-size:50%; mask-position:center; mask-repeat:no-repeat; mask-size:contain}`; `image {aspect-ratio:1; mix-blend-mode:luminosity}`, `.image_original {mix-blend-mode:normal}`. Used in cards/rows with `averageColor` + `isTrackColors` → `W()` custom HSL colors: no track colors → top HSL(50°,100%,50%) = yellow, middle (330°,100%,50%) pink, bottom (300°,100%,50%) magenta; with track colors → top (h, s+15, l+10), middle (h, s+15, l+5), bottom (h, s, l) from average cover color.
4. **VibeCardView** — cover 82%×82% square/round with blurred masked backdrop; shader animation overlay when loading.
5. **Vibe page layout** (`VibePage_*` CSS, `screens.blood` equivalent): `container-name: vibe-page; container-type:size; display:flex; height/width 100%`; meta column flex 1 1 60%, padding block 40 px…64 px, `--meta-padding-block-end:4rem`, `--meta-padding-block-start:2.5rem`, padding inline start 24 px / end 48 px; max-height `entity-meta-max-height:1080px`; player block 16.75rem (mobile 11.5rem); album cover 6rem; play button 4rem (mobile 6rem); context block height 3rem; `VibePage_vibeAnimation` 250% width behind (`z-index:0`), meta `z-index:1`; words big-card animations 300 ms fade 150 ms scale .7.
6. **VibePlayerBar** — width `min(48rem,100%)` (mobile 28.75rem); progress row 64 px (mobile 56 px), color `hsla(0,0%,100%,.7)`, opacity 0→1 on hover/visible; buttons `background:hsla(0,0%,100%,.08)`, hover `.1`, padding 16 px (mobile? `--ym-spacer-size-l`), play button background `--ym-logo-color-primary-player` (`#ff0` dark / `#fe0` light), icon black 32 px, playing state bg `hsla(0,0%,100%,.25)` with accent icon; VibePlayerControls gap 32 px margin-top 20 px; skip buttons color `--accent-color` (`--ym-logo-color-primary-player` on reshuffle root); Vibe play button text gradient (`PlayButton_root`: 2rem/34px black 900, letter-spacing -0.0075rem, gradient-clipped text).
7. **VibeContext chips** — flex row gap 16 px centered; chip backdrop blur 50 px, bg secondary-default-enabled, radius 100 px, padding `.875rem 24px`, gap 4 px; reset button color 50% white, hover `#e6e6e6`.
8. **VibeSettings popover** — 25.625rem max-width, 15 px blur + 180% saturate, popover bg, 16 px radius, inset 1 px outline, shadow; context items (image 100 px, title), diversity buttons (image 40 px, radius xl), moodEnergy buttons (image 52 px, round circle + label below), language text buttons (radius xxxl); `RestrictionButton_applying-setting` 50% border pulse; `VibeRestrictions_moodEnergy` grid 4 columns.
9. **Vibe page big-card background** — `VibePage_bigCardPanelBackground`: radial gradient `ellipse 50% 50% at top` with `--track-color` blurred 100 px; on visible switches to `aspect-ratio:722/532`, `radial-gradient(ellipse 63.5% 62.7% at 50.3% 47.6%, currentColor, #000)` with `--lumen-color`, border-radius 50%, `inline-size:min(100%, 135.714cqh)`, translateY(-60%) → 0; hidden while big-card panel open (`vibeAnimation` opacity 0); Lumen color variables from module `23192` in `430-14f71...`.

### 4.2 Fallback MP4 vs shader vs Lottie: exact decision tree

From `chunks/7404…` (module 47404, `VibeAnimation`) and `chunks/2179/9562` (VibeWidget) and `chunks/4449…` (module 47749 `useVibeAnimation` in `{ isFallback, vibeAnimationState }`):

- `isFallback` comes from FPS measurement in `chunks/4449.94d4c5227dc69624.js` module 47749:
  - Every rAF measures frame deltas; after 600 samples, drops top/bottom 5% and computes average FPS; sends RUM mark `my-vibe-animation-fps`.
  - If avg FPS **< 20**: counter increments (must be reset on ≥20). On 3 consecutive below-20 windows → state `LITE` (stats `liteAnimation`), then if still below 20 on next cycle → `isFallback = true`, sets `settings.liteVersionMode = ENABLED`, shows persistent toast `NotificationLiteVersion` with actions to settings. `liteVersionMode` can also be manually enabled.
  - `vibeAnimationState` enum: `DEFAULT` (3 blobs) / `LITE` (2 blobs — `circleCount = 2`, shader recompiled with 2 layers) / fallback.
- Render choice in `VibeAnimation`:
  1. `fallback = isFallback || settings.isLiteVersionModeEnabled || typeof Worker === "undefined"` (also error state `H` when worker reports error/`transferControlToOffscreen` missing → `VibeFallbackAnimation`). Worker passed `OffscreenCanvas.transferControlToOffscreen()`; Worker created from a base64 Blob in `chunks/3502…` module 54683.
  2. Not fallback → `VibeAnimationComponent` with `<canvas>` + worker. If `experiment WebNextShaderV3 === "on"` → V3 three-pass cached-noise renderer; else legacy single-pass renderer. Shader options for page animation are defaults: `transparent:false, antialias:false, canvasSize:{mobileSizePx:430, desktopSizePx:650, mobileScale:.4, desktopScale:.35}`. For VibeWidget, `shaderOptions:{transparent:true}` (transparent canvas over widget, `preserveDrawingBuffer:true`).
  3. Transition between shader/fallback: Material UI transition `mode:"out-in"`, timeout **1000 ms**, appear, CSS opacity classes `.enter 0 / .enter_active .8 / .enter_done .8 / .exit .8 / .exit_active 0 / .exit_done 0` (root transition opacity 1s ease-in-out; visible opacity `.8`).
  4. Effects: worker `ENABLE`/`DISABLE` on `isIntersecting && document.visibilityState==="visible"`; `PLAY_ANIMATION({hue, energy, collectionHue})` when `sonataState.isPlaying && isVibeContext`, else `IDLE_ANIMATION()`; `LIKE_ANIMATION` on like event (for contexts where liking triggers); `APPLY_SETTINGS({backgroundColor})` on theme change; `UPDATE_LAYOUT({isMobile})` from settings; `ENABLE_LITE_ANIMATION` if state becomes LITE.
- Theme background for shader: `backgroundColor = theme === Dark ? 0.0705 : 0.9607` (normalized sRGB; 0.0705 ≈ 18/255 = `#121212`, 0.9607 ≈ 245/255 = `#F5F5F5`).
- Reduced motion: CSS removes transitions; the worker is not explicitly disabled in CSS, but `prefers-reduced-motion` removes many UI animations.

### 4.3 Fallback MP4 specs — `app/media/vibe_animation_fallback/`

| Property | Dark | Light |
|---|---|---|
| File | `vibe_animation_fallback_dark.mp4` | `vibe_animation_fallback_light.mp4` |
| Size | 3,000,342 bytes | 2,290,168 bytes |
| Container/codec | MP4 (ISO 14496-14), H.264 Main, yuv420p, **video only, no audio stream** | same |
| Resolution / aspect | **1000×1000** square | 1000×1000 |
| Duration / FPS / frames | **4.000 s, 25 fps, 100 frames** | 4.000 s, 25 fps, 100 frames |
| Bitrate (ffprobe) | ~6.00 Mbps (5,976,548 stream bits/s) | ~4.56 Mbps (4,556,112) |
| Loop seam | loop=true in `<video>`; mean abs diff frame 0 vs frame 99 ≈ 1.19/255 → effectively seamless | ≈ 1.01/255 |
| Poster | `vibe_animation_fallback_dark.jpeg`, 1000×1000, 21,289 B | `..._light.jpeg`, 1000×1000, 22,994 B |
| Look | abstract 3-lobed fluid flame/aura centered on a near-black `#121212` field: yellow-white core left-bottom, orange/red body, magenta/pink upper-right and purple wisps, 3 thin horizontal light rays; fills ~60–70% of square | same organic shape on near-white `#F5F5F5` field: yellow/orange core, red-orange upper center, pink/magenta lower-left, pale yellow/mint top, red/pink rays; softer pastel halo |
| Playback logic (`VibeFallbackAnimation` in 89171 / 69562) | `<video preload="metadata" loop autoPlay muted playsInline disablePictureInPicture width=1000 height=1000 src="/media/vibe_animation_fallback/vibe_animation_fallback_${theme}.mp4" poster="...jpeg">`; `playbackRate = playingVibe ? Math.max(1.5 * energy, 1) : 0.8`, where `energy = sonataState.entityMeta?.trackParameters?.energy ?? 1`. So idle/dark loop runs at 0.8× (5 s), playing at 1.5×–… depending on track energy (minimum 1×). No audio reactivity in fallback beyond this rate. | |

Fallback is also the only Vibe animation when `settings.isLiteVersionModeEnabled`, Worker unavailable/throws, WebGL context creation fails, or experiment `WebNextShaderFallbackEnabled` is on for the home Vibe block.

### 4.4 Live shader engine — decoded from worker inside `chunks/3502-f6246324c998ee22.js`

The worker source is a base64 blob decoded at module load (`rollup-plugin-web-worker-loader`, 84,265 bytes). Decoded copy saved to `selected-assets/vibe/shaders/vibe-worker.js`; GLSL templates extracted to `selected-assets/vibe/shaders/template_*.glsl` (the big single-pass `template_7_56095.glsl` has JS `${}` placeholders; `template_8_63590.glsl` noise cache; `template_10_66921.glsl` spark LUT; `template_11_68815.glsl` composite). It uses Three.js (r?) WebGL1/2 renderer (from module 4086 bundled in worker) on the OffscreenCanvas.

**Renderer / performance**
- Canvas backing size: **650×650** desktop, **430×430** mobile (square, fixed regardless of CSS size); `fragmentScale = baseScale * (isMobile ? 0.4 : 0.35)` → default **0.35** desktop (vScale=0.35, so the shader's normalized UV maps to ±1/0.35 = ±2.86 field, i.e. the blobs occupy the central ~35% of the 650 px texture → when upscaled by CSS to 100–140vw they appear at ~50–80% viewport). `transparent` option false for page (alpha false, clear to background color), true for VibeWidget; antialias false; `preserveDrawingBuffer = transparent`.
- Ticker: fixed **25 fps** (`class xt(25, render)` using rAF with fractional accumulator); each tick calls render(msSinceLast) → `uniforms.update(dt)` then draw.
- Geometry: 2×2 plane; single pass legacy shader or 3-pass V3.
- Worker protocol types: `vibe-animation-worker-init/error/update-layout/apply-settings/idle-animation/play-animation/like-animation/enable/disable/audio-analyzer-frequencies/enable-lite-animation`.
- Tick/visibility: `ENABLE`/`DISABLE` starts/stops ticker; default enabled.

**Uniforms & temporal state** (`class Rt` / `Mt` / `yt`)
- `vTime`: initialized `random 0..3600` s; each tick `vTime = (vTime + energy.value * dt_ms / 1000) % 86400` (so playback energy speeds time; idle 0.2× speed, playing default .6× or API energy mapped `.4*(energy+1)`).
- `vScreenSize = (650,650)` desktop / `(430,430)` mobile; `vScale = baseScale * 0.35` (desktop) / `*0.4` (mobile); default `baseScale = 1`.
- `vColorBackground`: grayscale vec3 set from theme: dark **0.0705**, light **0.9607**.
- `vColor[6]`: start/end RGB colors for 3 layers (bottom/middle/top pairs). `vColor[0..2]` = start colors for layers 0/1/2, `vColor[3..5]` = end colors. Derivation (`class yt`, `At`, `_t` HSL→RGB):
  - HSL→RGB helper `_t(h, s, l)` standard `h/30 % 12`, `c = (1 - |2l-1|) * s`, `x = c*(1-|(h/30 mod 2)-1|)`, output `[m+c, m+x, m]` for hue sector 0 (with sector permutation via offsets 0,8,4 in the R/G/B slots) — standard CSS HSL.
  - Initial parts from `collectionHue` (or 10): `e = (hue + 280) % 360`; `i = (e >= 280 && e < 360) ? ((e + rand(30..40)) % 360) : e + rand(30..40)`; arrays: `bottomStart = HSL(e,1,.5)`, `middleStart = HSL(300,1,.5)`, `topStart = HSL(50,1,.5)`, `bottomEnd = HSL(i,1,.5)`, `middleEnd = HSL(320,1,.5)`, `topEnd = HSL(50,1,.5)`. `value` returns `[bottomStart, middleStart, topStart, bottomEnd, middleEnd, topEnd]`.
  - On `APPLY_SETTINGS({hue, collectionHue})` (numeric hue from track): `i = (hue + 280) % 360`; `s = Et(i + rand(40..80), i)`; `n = (collectionHue + 280) % 360`; `topStart = HSL(i)`, `topEnd = HSL(Et(i+rand(30..40), i))`, `middleStart = HSL(s)`, `middleEnd = HSL(Et(s+rand(30..40), i))`, `bottomStart = HSL(n)`, `bottomEnd = HSL(Et(n+rand(30..40), i))`. So track hue drives gold/primary top & middle hue families, collection hue drives the bottom hue; each channel transitions toward target using `current += (target - current) * clamp(elapsed/3000ms,0,1)` per tick (`Tt` duration **3000 ms** for colors, **1000 ms** for energy, **600 ms** for like/react pulses). The random offsets mean a given hue still yields a slightly varied neighbor palette (per session).
  - Custom colors (VibeWidget): `{top:{h,s,l}, middle:{…}, bottom:{…}}` directly update start & end for each pair (s,l clamped 0..1, h 0..360); `useDefaultHue` switches to `createParts(10)` every frame (default palette: bottom hue 290? `bt(10)=290`, top 50, middle 300/320, end 320..330/40? — deterministic default).
  - `vRotation[3]`: fixed per layer `[(-0.3, 0.3, 0.2), (-0.3,-0.3,-0.2), (-0.3,-0.3,0.2)]` — xy drift offset, z rotation speed rad/s.
- `vAudio[3]`: low/mid/high from WebAudio analyser (see 4.5). `vReact[3]`: like pulses.
- `vInteractionPoint` / `vInteraction` exist in uniform contract but are never updated (always `[0,0]`, 0) — compatibility only, no mouse interaction in current app.
- `playAnimation({hue, energy, collectionHue})`: `updatePlayingState(true)`, `applySettings({...t, energy: t.energy ?? 0.6})`. `idleAnimation()`: `energy = 0.2`, `playing = false`. `applySettings` energy is normalized: `energy = .4 * (energy + 1)` if provided, i.e. input 0→0.4, 0.6→0.64, 1→0.8; `hue` clamped 0..360; `backgroundColor` gray; `baseScale` clamped 0..1.
- `likeAnimation()`: sets `reactTop=0.7` immediately, `reactMiddle=0.7` at +100 ms, `reactBottom=0.7` at +150 ms, then back to 0 at +850 / +950 / +1050 ms (each `Tt` duration 600 ms).
- `updateAudioFrequencies({low,middle,high})`: stored; each tick audio values move toward targets: `getUpdatedAudioParam(current, target)` clamps both 0..1; if target > current → immediate jump to target (attack instant); if target < current → `current - min(0.02, current-target)` (linear release 0.02 per 25-fps frame = 0.5/s); multiplied by `audioRatio.value`, a `Tt(1000ms)` that ramps 1 while playing and 0 while paused. So audio bands are zero when not playing (fade over 1 s).
- `vAudio` in shader scales blob outer radius and glow intensity; `vReact` is the "like" pulse scaling outer radius (`baseReaction * (1 + max(like, audio*0.6) * 50 * baseReaction)`), plus white hot boost `+0.6*likeReaction*(1-smoothstep(0.2, outerRadius*.8, len))`.

**Legacy single-pass shader (`template_7_56095.glsl`)** — the exact look:
- UV: `uv = gl_FragCoord.xy / vScreenSize`, mapped `*2-1`, x multiplied `vScreenSize.x / min(w,h) / vScale`, y multiplied `vScreenSize.y / min(w,h) / vScale`.
- `spark` from `triNoise3D` evaluated along polar angle `idx = atan(uv.y,uv.x)/π/2`, with seam blend, then `spark = spark*0.2 + pow(spark,10)`, `smoothstep(0, spark, .3)*spark` — radial light-ray spikes around the blob.
- `n0 = snoise3(vec3(uv*1.2, vTime*.5))` global noise.
- Loop `i = 0..circleCount-1` (3 default, 2 LITE):
  - `radius = 0.95 - 0.15*i`, blob base radius `mix(radius, radius+0.3, n0)`, `width = 0.8 - 0.2*i`, `baseReaction = (1.0 - 0.3*i) * spark`, `offset = 0 + 1.57*i`, `noiseOffset = rotate(vRotation[i].xy, vTime * vRotation[i].z)`.
  - `makeBlob`: `outerRadius = blob + width*.5 + baseReaction*(1 + max(like, audio*.6)*50*baseReaction)`; `strength = max(like, audio)`; `makeNoiseBlob2(uv*(1 - like*.5)+noiseOffset, color1=vColor[i], color2=vColor[i+3], strength, offset)`:
    - `n0 = snoise3(vec3(uv2*1.2 + offset, vTime*.5 + offset))*.5+.5`; `r0 = mix(0,1,n0)`; `d0 = distance(uv2, r0/len*uv2)` = `|len - r0|`; `v0 = smoothstep(r0 + .1 + (sin(vTime+offset)+1), r0, len)` (alpha);
    - `v1 = light(0.15*(1 + 1.5*(-sin(vTime*2 + offset*.5)*.5)) + 0.3*strength, 10.0, d0)` with `light(i, atten, dist)=i/(1+dist+dist*atten)`;
    - `col = mix(color1, color2, uv2.y*2) + v1`, clamped; alpha `v0` masked by `smoothstep(outerRadius, 0.5, len)`; `+0.6*like*(1-smoothstep(0.2, outerRadius*.8, len))`.
  - Composite over background: opaque (`color = mix(color, blob, alpha)`), final `gl_FragColor = vec4(color, 1)`.
- Constants: `CIRCLE_WIDTH_BASE 0.8` step 0.2, `SPARK_STRENGTH_BASE 1.0` step 0.3, `CIRCLE_RADIUS_BASE 0.95` step 0.15, `CIRCLE_OFFSET_BASE 0` step 1.57.
- This produces 3 nested noisy liquid blobs with rotating/simplex-warped edges, a bright inner rim (`glow = 0.15*(1 - 0.75*sin(vTime*2 + offset*.5))`), angular spikes/rays from the spark term, and palette from track hue + collection hue. Not a fixed SVG shape: silhouette moves with simplex noise and pulses with energy via `vTime` speed (energy speeds the whole time).

**V3 (experiment `WebNextShaderV3`) three-pass**:
1. Noise cache: render target half-res (`round(650*.5)=325²`, `round(430*.5)=215²`), RGBA8: `r = sharedNoise*0.5+0.5` with `sharedNoise = clamp(snoise3(vec3(uv*1.2, vTime*0.5)),-1,1)`; `g/b/a = getLayerNoise(uv, vReact[0..2], vRotation[0..2], offset=1.57*i)` = clamped `.5+.5*snoise3(vec3(localUv*1.2+offset, vTime*.5+offset))`, `localUv = uv*(1 - reaction*.5)+rotate(rotation.xy, vTime*rotation.z)`.
2. Spark LUT 512×1 RGBA8: for each texel x, `angleIndex = x/512`? fragment `textureUv.x-0.5`; `getRawSpark(angleIndex)` computes `triNoise3D(vec3(angleIndex,0,0))` with seam handling `seamWeight = smoothstep(0.9,1.0,sin((shiftedAngle+π)*.5))`, blending `triNoise3D(vec3(shiftedIndex,0,shiftedIndex))`; `triNoise3D` 5-octave triangle-wave noise with `timeShift = vTime*0.01`, `smoothstep(0,8, result + sin(result + sin(z)*2.8)*2.2)`.
3. Composite: `shapeSpark(raw) = spark*gate` where `spark = raw*.2 + raw^10` (`spark8*spark2`), `gateInput = clamp(0.3/max(spark,1e-5),0,1)`, `gate = smoothstep(gateInput)`; `getEffectUv` same as legacy with `vScale`; samples `vNoiseCache` (r shared noise → `sharedNoise = r*2-1`; g/b/a layers) and `vSparkLut` at `x = fract(atan(uv.y,uv.x)*INV_TWO_EFFECT_PI + .5)`; `makeBlobFromCachedNoise`: same `outerRadius` formula; early out if `baseLen >= outerRadius`; `localUv = uv*(1-like*.5)+rotate(rotation.xy, vTime*rotation.z)`; `localLen=length(localUv)`; `layerNoise` from cache; `distanceToNoise = abs(localLen - layerNoise)`; `innerEdge = layerNoise + 1.1 + sin(vTime+offset)`; `alpha = (1-smoothstep(layerNoise, innerEdge, localLen)) * (1-smoothstep(.5, outerRadius, baseLen))`; `intensity = 0.15*(1 - 0.75*sin(vTime*2 + offset*.5)) + 0.3*strength`; `glow = intensity/(1 + 11*distanceToNoise)`; `color = clamp(mix(c1,c2,localUv.y*2)+glow,0,1)`; `color += .6*like*(1-smoothstep(.2, outerRadius*.8, baseLen))`. Same math as legacy, but noise is precomputed once per frame into a lower-res cache and spark is a 1D LUT; layer count for `circleCount` 3/2 (V3 also supports up to 3, LITE recompiles 2 layers). This is the intended faster production path.

**Audio reactivity — exact analyser chain** (`chunks/app/(product)/layout-96e01d0e5659cf99.js`, module `tv` and `tT` around offset 177k–193k):
- Playback audio element is routed through a WebAudio graph: `AudioContext` → `createMediaElementSource(audioElement)` → optional equalizer biquad bands / gain → `AnalyserNode` → destination. `createAnalyzerNode`: `fftSize = 32` (**16 frequency bins**), `smoothingTimeConstant = 0`.
- `getAverageFrequencies(bands)` reads `analyser.getByteFrequencyData(spectrum)` (Uint8Array 16), `binHz = context.sampleRate / bufferLength` (with sampleRate 44.1/48 kHz → bin width ~2.76/3 kHz), converts band low/high Hz to bin indices `floor(low/binHz)..floor(high/binHz)`, builds prefix sum of `byte/256` normalized bins, returns average `(prefix[end+1]-prefix[start])/(end-start+1)` (0..1; empty range → 0). It does not throw if current graph null (returns []).
- Vibe hook calls it at **25 Hz** (passed as render callback into `new Rv(25, callback)` ticker in module 54683; `p4 = 25`), with bands **low: 0–250 Hz, middle: 500–2000 Hz, high: 2000–4000 Hz**, and sends `{low, middle, high}` to worker `AUDIO_ANALYZER_FREQUENCIES` (rounded nulls to 0). So audio reaction is 3-band average spectrum, not bass-only and no FFT visual output.
- In worker, as above, instant attack / 0.02-per-frame release (25 fps → 0.5/s), gated by audioRatio ramp 1000 ms to 1 when `playAnimation`, 0 when `idleAnimation`; audio only affects outer radius and glow strength (and like pulse overlay).
- Cover-color extraction is **not** used for the full Vibe page shader; page colors come from API `trackParameters.hue` / `energy` / `userCollectionHue` (and `collectionHue` from user profile). VibeWidget uses **average cover color** (`averageColor`) to derive 3 custom HSL colors (top/mid/bottom) as described in 4.1, and `isTrackColors` chooses default yellow/pink/magenta vs cover-derived HSL. Separate color helpers for header/cards use cover colors with theme-specific lightness (e.g. module 20924 `--trailer-color` `(h, .8, light? .6:.35)`, module 37821 `--cover-color` `(h, .8, light? .48:.4)`, card glow helper in `search/history` page module: dark color `(h, s+5, l-40 clamped 12..25)`, glow1 `(h, s-5, l clamped 45..60)`, glow2 `(h, s+35, l clamped 80..90)`; light color `(h, s-2, l+43 clamped 80..95)`, glow1 `(h, s+5, l clamped 45..75)`, glow2 `(h, s, l clamped 35..55)`; fallback if no custom: `(h, s>25?min(s+25,60):s, l>20?min(l+15,...))`). These feed page header gradients (`--track-color`, `--lumen-color`), not the Vibe canvas.
- `trackParameters` fields are **not present** in the static HTML fixtures (search 0 hits for `trackParameters`/`collectionHue` in `app/*.html|txt`); they arrive from API rotor/session responses (`entityMeta.trackParameters.hue/energy/userCollectionHue`). Blood `Track` model (`app/model.blood:4-14`) currently does not parse hue/energy/userCollectionHue/collectionHue.

### 4.5 Mood list, contexts and settings data

Official Vibe wheel data is server-driven: `GET rotor/wave/settings?seeds=…` (with cache timeout 180 s; `chunks/3594…` `waveSettings`), `rotor/wave/last`, `POST rotor/wave/last/reset`, `POST rotor/session/new` with `{seeds:[…], queue:[], includeTracksInResponse:true}`, `POST rotor/session/{id}/tracks`. `VibeSettings` model (`chunks/540…` module model `VibeSettings`, ~319k):
- `settingRestrictions.diversity` (`type: "diversity"`), `.moodEnergy` (`type: "moodEnergy"`), `.language` (`type: "language"`): each `{name, possibleValues:[{value,name,serializedSeed,imageUrl,unspecified}]}`; selection seeds are prefixed `settingDiversity:*`, `settingMoodEnergy:*`, `settingLanguage:*` (toggle code `e.split(":")[0]` and replaces any seed with same prefix; context seed fallback `"<name>:<value>"`; special contexts flag `specialContext` with `specialContextImage`).
- `blocks[type="contexts"].items`: context cards `{title, seed, specialContext?, specialContextImage?}`.
- The `vibeSettings` UI shows sections titled `interface-actions.my-vibe-context-settings` = «Под занятие» / «By activity», diversity title from API, moodEnergy title from API, language title from API; images 40 px (diversity), 52 px (moodEnergy), 100 px (context special image).

**Fallback wheel ("PUMPKIN")** when the API wheel request yields an empty response (`chunks/540…` around 270338–273300) — 8 items, all type `WAVE`, with name/description locale keys, seeds, remote agent animation URI (Lottie/agent animation), cover URI (AVATARS `%%` template, remote) and cover color:

| id | Russian name / desc | English name / desc | seed | agent.animationUri | cover uri suffix | cover color |
|---|---|---|---|---|---|---|
| `activity:wake-up` | Просыпаюсь / Моя волна под занятие | Waking up / My Vibe by activity | `activity:wake-up` | `https://music-custom-wave-media.music.yandex.net/JVsyUlrs9Y` | `get-music-misc/28592/rotor-activity-wake-up-agent-cover-RSUMc/%%` | `#FFFFD6` |
| `activity:road-trip` | В дороге | On-the-Road | `activity:road-trip` | `.../Foah9sRLsS` | `.../70683/rotor-activity-road-trip-agent-cover-S1vPp/%%` | `#FFFFDF` |
| `activity:work-background` | Работаю | Working | `activity:work-background` | `.../tsXpFHIBjM` | `.../2413828/rotor-activity-work-background-agent-cover-5t6qb/%%` | `#FFFFFF` |
| `activity:workout` | Тренируюсь | Working out | `activity:workout` | `.../PexWCCcEc9` | `.../2413828/rotor-activity-workout-agent-cover-Wcrjo/%%` | `#EBFFFE` |
| `activity:fall-asleep` | Засыпаю | Falling asleep | `activity:fall-asleep` | `.../J9QAoYnnPe` | `.../28592/rotor-activity-fall-asleep-agent-cover-XaOnj/%%` | `#FAFFFF` |
| `mood:energetic` | Энергичное / Моя волна по настроению | Dynamic / My Vibe by mood | `mood:energetic` | `.../e6Ptlara08` | `.../70683/rotor-mood-energetic-agent-cover-NrJtV/%%` | `#FDFAFF` |
| `mood:happy` | Радостное | Joyful | `mood:happy` | `.../EzOBeQmIXi` | `.../70683/rotor-mood-happy-agent-cover-JWFjr/%%` | `#FFFFE8` |
| `mood:sad` | Грустное | Sad | `mood:sad` | `.../rrF2I4tUvZ` | `.../30221/rotor-mood-sad-agent-cover-IN0O6/%%` | `#EAFFFF` |

- Default/reset seed for personal Vibe is `user:onyourwave` (also used by Blood `wave_seed` default; official reset sets meta seeds `[ow.M1]` where `M1` is that constant; `isMyVibe` = exactly one seed `user:onyourwave`; `isShuffleVibe` = single seed containing shuffle marker). Vibe wheel has a dedicated resource `WheelResource` (module names `WheelResource`, `wheelNew({context, feedbacks})`), active index 1; desktop `WheelDesktop`/`WheelItem`, mobile `WheelMobileBlades` (shader background + petals; `petal-blur.png` 160×270 is a mobile wheel petal asset).
- Collection Vibes empty state uses `empty-vibes.webp` 560×464 with caption `error-messages.empty-collection-vibes-title` «Ставьте лайки, и здесь появятся волны» / “Like Vibes, and they'll appear here”; `vibeCover.png` 40×40; `lumen*.webp`, `q2v*.webp`, `q2v-glow-w120..400.webp` are Query-to-Vibe / Lumen agent assets (not the core Vibe canvas).
- Desktop home Vibe block has no mood list; mood wheel is on the Vibe/My Vibe page (`myvibe.html` / multivibe / collection vibes). Blood currently hardcodes 7 mood stations with different names/seeds: `genre:pop`, `genre:alternative`, `mood:energetic`, `user:onyourwave`, `mood:happy`, `activity:workout`, `genre:electronic` (`app/app.blood` `vibe_mood_seed` 781-792, `vibe_mood_station` 794-805), and draws icons/gradients per index in `draw_vibe_screen` (`screens.blood:842-1090`) — it mirrors the *reference screenshot*, not the official wheel data (which has 5 activity + 3 mood fallback items, no genres, no "Альтернатива и другое"/"Заряд энергии" items; those strings come from `/Users/yakushev/Desktop/YM/vibe.html`).

### 4.6 Lottie and other animation assets

- `app/_next/static/lottie/car.904122a58c242aba.json` — 670,027 B, Lottie v5.7.5, **3196×853**, `fr: 100`, `ip: 0`, `op: 100` (1.0 s), 2 layers, 2 assets.
- `app/_next/static/lottie/duck.e11f578f2f0888c7.json` — 379,686 B, Lottie v5.7.5, **490×464**, `fr: 100`, `ip: 0`, `op: 150` (1.5 s), 57 layers, 19 assets.
- These are **not Vibe**. Both are lazy-loaded (`chunks/8765…` → car, `chunks/8962…` → duck) by settings, `CustomPlayerThumbItem` enum `{ DUCK, CAR }` (THUMB names `branded-player.duck`/`branded-player.car`, thumb sizes 50×50 / 143×38). They preview the branded player skins (“duck”/“car” player bar thumbnails) in Settings → Appearance/Player; rendered via `@lottiefiles/dotlottie-react` (`chunks/b94a13cb-…`, `8147-…`, `8934-…`, `577-…`) with `dotlottie-player.6ac60574.wasm` (1,225,695 B, 41 files in static media).
- Recommendation for Blood: skip dotlottie/WASM entirely; if branded player previews are needed, parse/render the two Lottie JSONs offline into short frame sequences (car 1 s, duck 1.5 s) or use the official mp4-style fallback; not on the Vibe critical path. Vibe agent animations (`agent.animationUri` remote from `music-custom-wave-media.music.yandex.net`) are remote Lottie/agent files, not bundled and not required for the wheel background.

### 4.7 Splash screen

- `app/media/splash_screen/splash_screen_dark.webm` 225,752 B, VP9, **2436×2436**, yuv420p, 30 fps, 3.0 s, video only.
- `splash_screen_light.webm` 145,533 B, same 2436×2436 VP9 30 fps 3.0 s.
- CSS (`c37d1370ea926834.css`): `.SplashScreen_root` fixed 100vw/100dvh flex center, `z-index:1002`, drag region; dark bg `#000`, light bg `#fff`; `.SplashScreen_root_hidden` `animation: fade-out .2s forwards` (and 0s reduced variant); `.SplashScreen_video` `aspect-ratio:1; width:65%`. React (`layout-96e01…` module 60826): play `<video autoPlay muted playsInline><source src="/media/splash_screen/splash_screen_${theme}.webm" type="video/webm">`; hide on `animationend`/`error`/`ended`.
- Blood has no splash animation currently (window opens directly to Home/loading). Optional parity: bundle webm (dark 221 KB, light 146 KB) or extract 3 s sequence/use static poster; playback at 65% width is a subtle logo reveal. Since Blood uses CAMetalLayer, AVPlayerLayer can host it, or skip.

### 4.8 Best Blood implementation strategy for Vibe

Given Blood's Metal primitives (`kit/gpu.blood` renders scene → shrink/blur → finish + one panel pass with quad kinds SOLID/GLASS/LETTER/GRADIENT/COVER/TRIANGLE/WAVE; `kit/shaders.blood` `panel_fragment` already has a `kind == 6` WAVE quad computing an approximate magenta/gold plasma in one pass), the best path:

**A. Port the official shader to Metal (recommended for full parity)**
1. Add a dedicated Vibe render target: RGBA8Unorm `650×650` (desktop) / `430×430` (mobile) texture+render pass, redrawn at **25 fps** only when Vibe is visible and app active (mirror `ENABLE`/`DISABLE` and `PLAY/IDLE` API). You can implement the legacy single-pass shader first (one fragment pass, 3 blobs, simplex noise `snoise3` + `triNoise3D`, exact constants above) — cheaper than adding 2 extra render targets and visually identical to official non-V3. Later add V3 (`noiseCache` 325×325 RGBA8 at half res + `sparkLut` 512×1 RGBA8 + composite) if profiling needs it. MSL supports all GLSL constructs used (replace `gl_FragCoord` with pixel coordinates from `in.at`, `texture2D` → `sample`, vec4 uniform arrays with a small `VibeUniforms` buffer; `snoise3`/`triNoise3D` translate directly; use `float` literals).
2. Present it behind page content as a textured full-panel quad (reuse covers texture path or add a `BACKDROP` quad kind) with **opacity 0.8**, the 30 px inner+outer edge fade to page background (`#121212` dark / `#F5F5F5` light) and the bottom 100 px gradient fade (`linear-gradient(to top, contentColor, transparent)`), sized ~square centered behind the meta column (`width:250%` of meta, or full content panel with 30 px feather). Draw actual page UI on top as today.
3. Feed uniforms per official: `vTime` initialized random 0..3600, advanced `time += energy * dt_ms / 1000` modulo 86400; `energy` = idle 0.2 or playing API energy/default 0.6 mapped `0.4*(energy+1)`, smoothed over 1000 ms; `hue`/`collectionHue` → official color derivation (ports `_t`, `Et`, `bt`, `yt`, `At`) so the palette follows track hue (top gold/primary + middle + bottom collection hue). Parse `trackParameters.hue/energy/userCollectionHue` and profile `collectionHue` from API responses in Blood `model.blood`/`net.blood` (currently missing).
4. `likeAnimation`: on like trigger, animate `vReact` [0.7 at 0/100/150 ms, back to 0 at 850/950/1050 ms] with 600 ms easing; applied to outerRadius + white core boost as in shader.
5. Audio reaction: Blood uses `AVPlayer` only (`app/audio.blood`). Three options, in order of fidelity/effort:
   - **MTAudioProcessingTap** on `AVPlayerItem` (`AVMutableAudioMix` + `AVMutableAudioMixInputParameters.audioTapProcessor`) + Accelerate/vDSP to compute 3 band energies (0–250, 500–2000, 2000–4000 Hz) 25×/s, feeding the same attack/0.02 decay/audioRatio ramp. Requires adding AVFoundation MTAudioProcessingTap C callbacks and Accelerate FFI (`vDSP` / `FFT`), doable in Blood but non-trivial.
   - Or decode/estimate from the API `energy` metadata + procedural beat pulses (current Blood sine beat at 10.37 Hz is not audio analysis).
   - Or attach an `AVAudioEngine`/`AVAudioPlayerNode` streaming pipeline (larger change; loses AVPlayer's HLS/stream handling).
   Until a tap exists, keeping official hue/energy + like pulses already gives 80% of the look; audio bands only modulate blob radius/glow subtly.
6. Bools: theme background uniform `0.0705` dark / `0.9607` light; `baseScale` 1; `vScale` 0.35 desktop / 0.4 mobile; LITE mode = 2 layers; fallback on GPU fail.
7. Extracted GLSL/MSL-ready sources are in `selected-assets/vibe/shaders/` (if using template files, substitute the JS `${}` pieces or use `vibe-worker.js` where template assembly is visible; `template_7` = full single-pass, `template_8/10/11` = V3 passes; `template_10`/`template_11` already contain full constants).

**B. Interim / fallback: bundled official MP4**
- Bundle `vibe_animation_fallback_dark.mp4` / `_light.mp4` + jpegs (2.2–3.0 MB each, total ~5.3 MB; already copied to `selected-assets/vibe/media/`). Play via `AVPlayerLayer` added as a sublayer (or `AVPlayerItemVideoOutput` copied into an MTLTexture) inside the Vibe content panel: `muted`, `loop` (set `AVPlayerLooper` or seek to 0 on `AVPlayerItemDidPlayToEndTime`), aspect 1:1, centered, `opacity 0.8`, edge feathers approximated with dark/light gradient quads (or shader sampling edge fade); `rate = max(1.5 * energy, 1.0)` when playing Vibe, `0.8` when idle/paused (official `playbackRate` logic); pick dark/light by theme. This is exactly what official does in Lite/fallback mode and gives a visually faithful animated backdrop with zero shader risk; it won't change color with track hue or react to audio bands. Use as automatic fallback and for `prefers-reduced-motion`/low-power.

**C. Small parity pieces**
- VibeWidget (home): official fallback is a remote masked cover image with luminosity blend; files not bundled. Either implement the shader (pass `customColors` derived from average cover color — Blood can compute average RGB from its decoded 256×256 cover pixel buffer in `kit/cover.blood`) or leave a static gradient. Low priority vs full page.
- Replace Blood `wave_quad` hardcoded palette/drift (`kit/shaders.blood` `wave_light_ramp` #c93467/#cdb413/#ccca2a/#ccc420, magenta halo #cd0b77→#a4097d→#51034e, core #cc0c73→#ce0d79→#c00aa3, 5 gaussian blobs, fixed positions ~0.67/0.34, sine “beat” 10.37 Hz) with the official uniform-driven shader: no hardcoded colors, no fixed 5-blob butterfly, no 3 rays; official silhouette is purely noise/radius/rotation/audio/reaction driven. The current Blood wave is visibly a stylized approximation of the reference `wave.svg`, not the official look.
- Vibe page layout gaps vs official (see §6): mood data/settings, context chip, reset pill, VibeSettings popover, track color/lumen background, header actions, full-width player bar/like animation, Vibe widget/home integration.

---

## 5. Asset inventory and selected copies

### 5.1 Reusable official assets (source paths under `extracted-5.133.2/app/`)

| Asset | Path | Size (bytes) | Notes / use in Blood |
|---|---|---:|---|
| YS Text / YS Music WOFF2 (15) | `fonts/*.woff2` | 41,544–61,952 each (total ~714 KB) | Convert to TTF/OTF for CoreText; bundle 4 core faces min. |
| YS Text / YS Music WOFF (15) | `fonts/*.woff` | 53,336–82,648 each (~950 KB) | Not needed if WOFF2→TTF done; WOFF1 fallback. |
| Icon sprite | `icons/sprite.svg` | 455,241 | 270 symbols; source for icon atlas. |
| Font-face CSS | `styles/fonts.css` | 4,120 | Exact family/weight mapping. |
| Root tokens CSS | `_next/static/css/1d39aa9337a03444.css` | 35,300 | 179 dark/light `--ym-*` vars + `.ym-font-music`; 69 differ. |
| Vibe fallback dark mp4 | `media/vibe_animation_fallback/vibe_animation_fallback_dark.mp4` | 3,000,342 | 1000², 4 s, 25 fps, H.264 no audio; fallback/AVPlayerLayer. |
| Vibe fallback light mp4 | `.../vibe_animation_fallback_light.mp4` | 2,290,168 | same light. |
| Vibe fallback dark/light jpeg | `.../…_dark.jpeg`, `…_light.jpeg` | 21,289 / 22,994 | 1000² posters. |
| Splash dark/light webm | `media/splash_screen/splash_screen_dark.webm`, `_light.webm` | 225,752 / 145,533 | 2436² VP9 30 fps 3 s. |
| Paywall family offer | `media/paywall_family_offer/family_offer.webp` (37,444), `family_offer.mp4` (999,143) | | Plus family paywall promo; optional. |
| Lottie car / duck | `_next/static/lottie/car.904122a58c242aba.json` (670,027), `duck.e11f578f2f0888c7.json` (379,686) | | Branded player thumbs in Settings; not Vibe. |
| dotlottie wasm | `_next/static/media/dotlottie-player.6ac60574.wasm` | 1,225,695 | Needed only for web player Lottie; skip in Blood. |
| Vibe empty state | `_next/static/media/empty-vibes.8813f658.webp` | 24,610 | 560×464; Collection → Vibes empty. |
| Vibe cover | `_next/static/media/vibeCover.8445dd82.png` | 1,177 | 40×40 small cover placeholder. |
| Vibe solid cover / logo | `_next/static/media/logo.060eb96c.webp` | 89,842 | 400×400 Yandex Music logo/sticker. |
| Covers/art | `heart.638cad77.webp` 280×280 (7,526), `avatar.e9a40453.png` 72×72 (882), `artist…webp` 32,306, `clearMemory…` 30,054, `desktop…` 215,868, `mobile…` 138,066, `bookshelf…` 1,032, `newEpisodes…` 3,050, `unavailable…` 17,826, `unstable-music-screen…` 44,478, `recommendations-unavailable-logo…` 5,004, ticket_* 4 webp (~2.5 KB each) | | | Use where applicable (empty states, webview promos, tickets). |
| Q2V / Lumen | `q2v.08d8cb75.webp` 512×512 (40,750), `lumen.1a45b1d2.webp` 360×360 (22,340), `lumen-face.061816fc.webp` 180×180 (13,930), `q2v-glow-w120..w400.webp` 8 files 19,844–33,062 | | Query-to-Vibe / Lumen AI, not core Vibe. |
| Masks / SVGs | `mask.0aa3309d.svg` 438, `mask-wide.ccd35328.svg` 442, `mask.a4bd3ae5.svg` 493, `top-concerts-mask.b653027d.svg` 798, `recommendations-unavailable-glow.ccdfaed9.svg` 728, `plus.e731b15a.svg` / `plus.0bddd56c.svg` 496/565, `bear*.svg` 1,007–2,210 | | Plus badge, masks, empty states. |
| Petal blur | `_next/static/media/petal-blur.b239f3b0.png` | 14,891 | 160×270 mobile wheel petal blur. |
| Favicon / manifest | `favicon.svg` 614, `favicon.ico` 15,086, `favicon-48x48.png` 1,404, `favicon-64x64.png` 1,283, `apple-touch-icon.png` 12,730, `web-app-manifest-192x192.png` 13,646, `web-app-manifest-512x512.png` 37,867 | | App icon/manifest. |
| Locale strings | `_next/static/chunks/6400…` (ru), `8606…` (en), `9687…` (kk), `9002…` (uz) | 129 KB each | Vibe strings, mood names, errors. |

### 5.2 Selected copies — `/private/var/folders/6q/sq7s6vv508v1cf1wrg2n7bpr0000gn/T/opencode/ym-official/selected-assets/` (76 files, 11,271,324 bytes)

```
css/fonts.css (4,120)
css/ym-tokens-dark-light.css (35,300)
fonts/YSMusic-HeadlineBold.woff2 (61,952)
fonts/YSText-Regular.woff2 (41,636), YSText-Regular-Italic.woff2 (41,544)
fonts/YSText-Medium.woff2 (49,548), YSText-Medium-Italic.woff2 (49,076)
fonts/YSText-Bold.woff2 (49,556), YSText-Bold-Italic.woff2 (48,764)
fonts/YSText-Light.woff2 (50,224), YSText-Light-Italic.woff2 (46,664)
fonts/YSText-Heavy.woff2 (49,032), YSText-Heavy-Italic.woff2 (47,596)
fonts/YSText-Black.woff2 (43,996), YSText-Black-Italic.woff2 (42,684)
fonts/YSText-Thin.woff2 (49,896), YSText-Thin-Italic.woff2 (46,232)
icons/sprite.svg (455,241)
vibe/media/vibe_animation_fallback_dark.mp4 (3,000,342)
vibe/media/vibe_animation_fallback_light.mp4 (2,290,168)
vibe/media/vibe_animation_fallback_dark.jpeg (21,289)
vibe/media/vibe_animation_fallback_light.jpeg (22,994)
vibe/media/splash_screen_dark.webm (225,752)
vibe/media/splash_screen_light.webm (145,533)
vibe/media/family_offer.mp4 (999,143), family_offer.webp (37,444)
vibe/lottie/car.904122a58c242aba.json (670,027)
vibe/lottie/duck.e11f578f2f0888c7.json (379,686)
vibe/shaders/vibe-worker.js (84,265)
vibe/shaders/template_7_56095.glsl (6,722)  # single-pass full Vibe shader
vibe/shaders/template_8_63590.glsl (2,949)  # V3 noise cache pass
vibe/shaders/template_10_66921.glsl (1,491) # V3 spark LUT pass
vibe/shaders/template_11_68815.glsl (3,101) # V3 composite pass
vibe/shaders/shader_72439.glsl (162), shader_81444.glsl (94) # vertex shaders
static-media/ (41 files, 4.4 MB): all app/_next/static/media files listed in §5.1
  artist.d238337d.webp (32,306), avatar.e9a40453.png (882), bear-focus.318123ba.svg (1,007),
  bear-plus.db85de9b.svg (2,210), bear.682c86c0.svg (1,007), bookshelf.2d18c915.webp (1,032),
  clearMemory.194125c6.webp (30,054), desktop.1e0910e6.webp (215,868),
  dotlottie-player.6ac60574.wasm (1,225,695), empty-vibes.8813f658.webp (24,610),
  heart.638cad77.webp (7,526), logo.060eb96c.webp (89,842), lumen-face.061816fc.webp (13,930),
  lumen.1a45b1d2.webp (22,340), mask-wide.ccd35328.svg (442), mask.0aa3309d.svg (438),
  mask.a4bd3ae5.svg (493), mobile.3fa5bdc0.webp (138,066), newEpisodes.954176a7.webp (3,050),
  petal-blur.b239f3b0.png (14,891), plus.0bddd56c.svg (565), plus.e731b15a.svg (496),
  q2v-glow-w120…w400.webp (8 files, 19,844–33,062), q2v.08d8cb75.webp (40,750),
  recommendations-unavailable-glow.ccdfaed9.svg (728), recommendations-unavailable-logo.24730bd4.webp (5,004),
  ticket_dark_selected.5dae649d.webp (2,834), ticket_dark.e3f71083.webp (2,506),
  ticket_light.d040592e.webp (2,682), ticket_light.b4d7c8f5.webp (2,566),
  top-concerts-mask.b653027d.svg (798), unavailable.354f4109.webp (17,826),
  unstable-music-screen.a86467db.webp (44,478), vibeCover.8445dd82.png (1,177)
```

(Note: `selected-assets/vibe/media/` also contains the family offer files copied from media; `selected-assets/vibe/lottie/` holds the two non-Vibe player Lottie JSONs for completeness.)

---

## 6. Concrete visual parity gaps vs Blood

Reference comparison: `blood/app/theme.blood`, `canvas.blood`, `draw.blood`, `screens.blood`, `app.blood`, `model.blood`, `net.blood`, `audio.blood`, `kit/atlas.blood`, `kit/shaders.blood`, `kit/gpu.blood`, `kit/cover.blood`, `kit/picture.blood`, `main.blood`, `package.blood`.

1. **Fonts** — Blood renders all text with macOS system UI font via `CTFontCreateUIFontForLanguage(2|3)` (`kit/atlas.blood:74-83,171`); official uses YS Text (400/500/700 etc) and YS Music Headline Bold for headings/Vibe display. Result: wrong letterforms/weights/widths across every screen, no italic, and only 7 coarse styles (Display 103, Hero 48, Page 32, Title 24, Strong 14 bold, Body 14, Small 13) vs official's 9 headline + 6 label sizes and weights 100–900. No game-font fallback issue since Cyrillic is in SF, but metrics differ from official tokens. Fix per §1.4.

2. **Icons** — Spirit/glyph approximations: wrong Home (`icon_music` vs `navigationForYouAndTrends_xs` home glyph), Vibe (`icon_burst` vs `navigationMyVibe_xs`), Collection (`heart+bars` vs `navigationCollection_xs`), Settings (`sliders` vs `settings_xs`), logo (`burst` vs official `musicLogo`), repeat (`↻` text glyph, no repeat-one/infinity), mute state missing, like/dislike using `♥/♡` text glyphs (misaligned with official paths), chevrons `‹ ›` text, close `×` text, plus `+` text, no filter/check/info/exclamation/share/cast/edit/speed/syncLyrics/downloaded/unpin/rewind/playNext/playLast/clip/podcast/kids/audiobook metadata etc. Blood also uses `♡` fallback in `draw_track_row` and heart button. Fix: rasterized official sprite atlas + icon quad kind (§2.4).

3. **Theme tokens** — `theme.blood` hardcodes a 31-field palette; light accent `#FFDB4D` vs official `#FE0`; dark accent `#FFFF05` vs `#FF0`; dark player `#333333` vs `#141414`; light bottom bg `#EDEEF0` not official; danger/good custom soft colors vs `#fb2904`/`#37c84f`; active text uses accent yellow instead of official `#e6e6e6`/`#1a1a1a` with hover `#dada0b`/`#0449c8`; missing Plus gradient, gradient Vibe text, shimmer, focus strokes, shadow/overlay/tooltip/menu tokens, z-index/duration tokens, system-theme follow and class-based switching. Light/dark switch only via Settings buttons (`ACT_THEME_DARK/LIGHT`) and persisted `theme_dark`; official initializes from stored `theme` then `prefers-color-scheme` and applies `ym-dark-theme`/`ym-light-theme` on body.

4. **Layout metrics** — Blood `SIDEBAR_WIDE 224`, `SIDEBAR_MID 204`, `SIDEBAR_NARROW 80` (`draw.blood:5-9`); official desktop navbar **204 px**, collapsed **72 px**. Player 80 px matches official desktop `--player-bar-height:5rem`; gutter 12 px vs reference 12; panel radius 16 px matches `radius-xl`; page inset 24/20 vs official `--meta-padding/xxxxxl` conventions. Header hero gradient in Blood fixed `#3D3D3D→#121212` / `#E3E3E3→#FFF`; official header/hero is cover-color-driven with `--cover-color`/`--track-color`/`--lumen-color` HSL (dark alpha .4, light .48 for `--cover-color`; trailer .35/.6; Vibe big card radial ellipses).

5. **Glass / blur** — Blood custom glass shader (`kit/shaders.blood` `glass`, refraction bend 30 px, grain, rim) with `theme.glass` = white .08 / black .06 approximates official `.5rem`/`1rem` blur, `saturate(140%)`, popover `saturate(180%) blur(.9375rem)` (15 px), context `blur(3.125rem)` (50 px). Official popovers also use 1 px outline + dual shadow; Blood cards use flat `edge/elevated` rects and 16 px radius, often without shadows. Tuning/optional per-surface `backdrop-filter` values needed for exact match.

6. **Typography scale** — Blood atlas has only 7 styles and uses 103 px display for the Vibe title (reference screenshot scale); official Vibe PlayButton uses 32/34 px (headline black 900, line-height 48 px, gradient text), the Vibe page main word uses a dynamic font-size (`--dynamic-font-size`/`--dynamic-line-height`), labels are 14/20 medium, captions 13/18 medium, track titles 14/20 medium/bold. Blood `Display 103` is used for «Моя волна» (`screens.blood:1019`) and `Hero 48` for welcome/track-mood labels; official page heading is 32 px scale on the Vibe play button and big display typography is for hero/demo banners. Needs re-mapping after custom fonts.

7. **Vibe animation** — Blood `wave_quad` (`kit/shaders.blood`) is a static-coordinate 5-blob butterfly with hardcoded magenta/gold palette, 3 rays and hash sparks; driven by sine `beat = 0.5+0.5 sin(t*10.37)` and `breath` 0.62 Hz (`screens.blood:890-908`), energy `0.72+0.28*beat` playing / `0.30+0.12*breath` idle; full panel `(panel_x..w-gutter, 0..h)` with no opacity .8, no edge feather/gradient fade, no zoom sizing, canvas drawn directly at 60 fps in panel pass, no 650→up scale, no 25 fps ticker. Official: noise-based 3-layer blobs (simplex + tri-noise sparks), hue/collectionHue-derived palette, API energy, 3-band WebAudio reactivity, like pulses, LITE 2-layer state, 4 s fallback mp4 with playbackRate, V3 cache passes. **Biggest single visual gap.**

8. **Vibe data/state model** — Blood `vibe_mood_seed`/`vibe_mood_station` hardcode 7 reference-screenshot stations with genre seeds; official wheel is server data (`wheelNew`) with fallback PUMPKIN 8 items (5 activities + 3 moods), Vibe settings restrictions (`diversity`, `moodEnergy`, `language`, `contextItems`), `setting*` seeds, context/special contexts, Vibe like/bookmark/reset state, `user:onyourwave` default. Blood lacks the settings popover and context chip; reset pill exists as simple click-to-hide (`ACT_VIBE_RESET`) with hardcoded dark pill `#31002D` .40 and `×` glyph. Blood does not parse `trackParameters` hue/energy/userCollectionHue nor profile `collectionHue`; missing per-track hue palette and energy speed.

9. **Vibe page layout** — Official: centered meta column max-height 1080, player block 268 px, album cover 96 px, play button 64/96 px, context chip row above title, VibePlayerBar 768 px with 64 px progress hover row and like button in transport; Vibe backdrop 250% meta width behind; big-card Lumen radial background; freemium block; Vibe word reveal animations. Blood: absolute percentage positions (`cy = ah*0.295/0.505/0.685/0.79/0.8805`), 48 px glass controls, info pill 64 px, 64 px play circle, support/badge/version text from reference demo, no context chip/settings popover, no word animations, no Lumen big-card, no VibePlayerBar progress-on-hover, no empty-vibes artwork, no wheel/settings UI. `Vibe` screen is hidden behind `SCREEN_VIBE` flag and `vibe` background is drawn full height even over player/header regions (official animation is inside VibePage content only).

10. **Vibe cards/widgets/collection** — Blood has no VibeWidget animation (home only has section link; official home Vibe block uses shader/mp4 animation with play button 62 px and freemium opacity .8), no VibeCardView masked blur, no Collection → Vibes page / empty-vibes.webp state, no MultiVibe / Vibe for two, no Vibe-by-track/album/artist/playlist actions, no like animation. `audio.blood` has no analyser/tap (no WebAudio equivalent), so audio-reactive behavior is entirely absent.

11. **Splash/boot** — Blood has no splash webm/poster or fade-out; official shows 3 s 2436² VP9 dark/light at 65% width over #000/#fff with 0.2 s fade-out. Minor visual gap.

12. **Asset loading** — Blood loads covers via ImageIO (`kit/cover.blood`) into 256 px atlas; no bundled icon/font resources at all (`build.sh` only copies `Info.plist` into Resources). Adding `Resources/Fonts`, `Resources/Icons`, and optionally `Resources/Vibe` is the concrete packaging change needed for parity.

---

## 7. Priority implementation order (design/assets/Vibe)

1. **Fonts**: decompress 4 core faces (`YSText-Regular/Medium/Bold`, `YSMusic-HeadlineBold`) to TTF/OTF → bundle in `Contents/Resources/Fonts` → register via `CTFontManagerRegisterFontsForURL` → remap `atlas.blood` styles → verify metrics against official tokens.
2. **Theme tokens**: replace hardcoded `theme_for` values with official token names/values (attention: dark player `#141414`, accent `#ff0`/`#fe0`, light content `#fff`, hover/pressed/focus, danger `#fb2904`, good `#37c84f`, plus gradient); add system-follow + stored theme; adjust sidebar widths to official 204/72 and drive hero colors from cover colors.
3. **Icons**: build R8 icon atlas from `sprite.svg` for the core 40–60 UI symbols; add `icon_quad` kind / `Canvas.icon`; replace wrong nav/transport/heart/repeat/volume/chevron glyphs first.
4. **Vibe shader**: port official single-pass shader to a Metal fragment pass rendering 650×650 RGBA8 at 25 fps with official uniforms (hue/energy/collectionHue/background/like/audio); draw behind Vibe page with opacity .8 + 30 px feather + 100 px bottom fade; parse hue/energy from API; add MTAudioProcessingTap later for audio bands.
5. **Vibe fallback**: bundle official dark/light mp4 + jpeg and implement AVPlayerLayer/texture fallback with playbackRate rule; wire to low-FPS/LITE detection.
6. **Vibe data/UI**: replace hardcoded 7 moods with official wheel fallback (8 items) + `rotor/wave/settings` restrictions (`diversity`, `moodEnergy`, `language`, `contextItems`), add Vibe settings popover/context chip, player bar progress/like animation, Vibe improvements.

---

*End of report.*
