# 02 — API & Network Parity: Official Yandex Music Desktop 5.133.2 vs Blood / Rust

Status: research report only. No Blood or Rust source files were modified while producing this document.

## Scope and evidence

Target: official Yandex Music desktop build `5.133.2` (`buildInfo.BRANCH=858726efdc041e764f22fd8895e6e5b1e40b0e1b`, built `2026-12-23T15:17:20Z`), extracted at:

`/private/var/folders/6q/sq7s6vv508v1cf1wrg2n7bpr0000gn/T/opencode/ym-official/extracted-5.133.2`

The desktop app is a Next.js web application wrapped by Electron. The network/API implementation lives in the Next.js chunks under `app/_next/static/chunks`; Electron-specific auth, runtime/device identity, and error reporting live in `index.js` and `preload.js`.

Evidence was gathered from the shipped artifacts and with REA analysis bundles (saved under `.../ym-official/rea-work/api/`). Chunk files are single-line minified bundles; references below use `chunk file` plus webpack module id / method name. Line references are used for `index.js`, `blood/app/net.blood`, `blood/app/model.blood`, and `src/api.rs`.

| Evidence subject | REA evidence id |
|---|---|
| `3594.50d160ad0c40e957.js` (all API resource classes, endpoints, request bodies) | `ev_240b2ec22d4fbf1188e71dcd1de6d24d0edf9d707baeaffb487289f8160fb06b` |
| `3881-ce533225094f1725.js` (base HTTP client, headers, account, landing, get-file-info, signing helper) | `ev_d964edabe395014029a72a22f064001848c87e9ba1c0291dcb7542546a62b0a6` |
| `3760.75dba9b7dbded462.js` (production config: hosts, keys, Ynison, telemetry, OAuth) | `ev_f7d648ea1e87fc1ab01fe946cd1b5f4aef29bbf9df3b3aa72cf3d6a86ad511fb` |
| `3025.0ae1eb16db7f30a5.js` (desktop DI container, auth, resource wiring) | `ev_476949ca850828c7909b10d0a897368f786626e87e954f101be47b3632085a0c` |
| `9673-8abd0b506e45f6a9.js` (plays resource, progress resource, codecs, change reasons) | `ev_ffcc03a64e68fea10b714f93da49210cdad34758caed4c3e2c5664e3cdfca371` |
| `app/(product)/(app)/search/page-42366ce198fee577.js` | `ev_0f0a1a26a7717c4245be9bde4417a3f58a42336c050df3a5146e5dbd012d351e` |
| `540-db9e51e54024aad0.js` (models/actions: search, collection sync, lyrics, plays, rotor, pins, history) | `ev_1555be1191151d80444549f1d9085f4d613d08de4628ec10a58a6bbe74ddede0` |
| `2499-e44056789d72f946.js`, `5200-c4a3e19b022e48a7.js`, `22.d544a9de0d891195.js` (client header, platform enum, retry policy, timeouts) | `ev_53abd6ed02ce3381400205a672896ec334d6e6cee31d473fe705b68201d5b25d` |
| `6820-fa95bc2465788ddd.js`, OAuth page, production config (downloads/encraw, OAuth callback) | `ev_69e1fdb2fce92f2ae9c504a326e83a17358e7eca104d97ba0049f723501932bf` |
| `index.js` (Electron main: auth cookies, device identity, error booster) | `ev_2f756b3094095e3d10fb3e430ee9f4ce07de833f4858cb7c044b870e7d6a5ae0` |
| `9622-e86dda9a709cf1fe.js` + `761.d53849c5505d6873.js` (Ynison WebSocket) | `ev_64f900e80727a5eefe353519af0cd534130a3427f05dd0a7542ce5269c1436dd` |

Key source files referenced for comparison:

- `blood/app/net.blood` (current working tree; note it already contains partial macOS/client-header updates)
- `blood/app/model.blood` (current working tree; note it contains a partial `payload()` unwrapping helper)
- `src/api.rs` (unchanged in this working tree; still uses the older Windows client identity and legacy endpoints)

---

## 1. Executive parity findings (prioritized)

### P0 — things that break official behavior or produce empty/wrong data

1. **File-info response envelope and request shape are wrong in Rust; Blood still uses the old raw/legacy signing shape.**
   - Official desktop playback calls `GET /get-file-info` or, behind experiment `WebNextResourcesFileInfo`, `GET /resources/v2/file-info`.
   - Old `/get-file-info` response JSON has a **top-level** `downloadInfo` (`{...json, responseTime, url}` then caller reads `l.downloadInfo`). New `/resources/v2/file-info` returns the download-info object itself as the JSON body.
   - `src/api.rs:2923` reads `json.result.downloadInfo`; this is wrong for the old endpoint and also wrong for the new endpoint. `blood/app/model.blood:624-627` now unwraps `result` and reads `downloadInfo`, which handles the old top-level shape but not the new raw-object shape.
   - Official playback codecs are `flac,aac,he-aac,mp3,flac-mp4,aac-mp4,he-aac-mp4` with transport `encraw` on desktop; Blood/Rust send small codec subsets with transport `raw` (`blood/app/net.blood:71-93`, `src/api.rs:2890-2925`).
   - Official retries `encraw → raw` when the returned codec is not one of `[flac-mp4, aac-mp4, he-aac-mp4]`; the code handles this in `app/(product)/layout-96e01d0e5659cf99.js` (`getMediaSource`).

2. **Rust still identifies as the wrong desktop client and signs with the wrong platform key.**
   - Official macOS header: `YandexMusicDesktopAppMacOS/5.133.2`; official signing key for `darwin`: `uz0zSpaYCLmgk6C7YLdo5F`.
   - Blood `net.blood:9-10` has already been updated to macOS/5.133.2 and the darwin key. Rust `src/api.rs:269-270` still has `YandexMusicDesktopAppWindows/5.95.0` and win32 key `kzqU4XhfCaY6B6JTHODeq5`.
   - Official desktop sends the client identity in `x-yandex-music-client`, **not** as `User-Agent`. Rust sets `.user_agent(DESKTOP_CLIENT)` (`src/api.rs:1248`) and sends `Yandex-Music-Client`; official uses lowercase `x-yandex-music-client` (HTTP headers are case-insensitive, but the value and extra headers matter).

3. **Auth flow is not the official desktop flow.**
   - Official desktop uses Passport web auth + implicit OAuth (`response_type=token`) with client id `97fe03033fa34407ac9bcf91d5afed5b`, scopes `music:content music:read music:write`, `origin=music_desktop`, and stores the token in the `oauth` cookie/storage key after checking `state`.
   - Blood and Rust implement OAuth device flow (`client_id=23cabbbdc6cd418abb4b39c32c41195d`, secret `53bc75238f0c4d08a118e51fe9203300`, `/device/code`, `/token`). The official 5.133.2 desktop app does not call the device endpoints at all.
   - Official also requires a Passport `yandex_login` cookie (read by Electron IPC) before exposing the token; missing passport login removes the token and reloads.

4. **Many official new endpoints return top-level JSON, while Rust (and parts of Blood) parse a legacy `result` wrapper.**
   - Examples: `/account/about`, `/search/instant/mixed`, `POST /tracks`, `/tracks/v2/tracks/get-batch`, `/tracks/{id}/lyrics`, `/albums/{id}/with-tracks`, `/artists/{id}/info`, `/users/{uid}/playlists/{kind}`, `/playlist/{uuid}`, `/rotor/session/new`, `/rotor/wave/settings`, `/landing/skeleton/{id}`, `/landing3/chart`.
   - Rust generally does `.get("result")` and loses these responses. Blood added `payload()` (`blood/app/model.blood:113-118`), which helps several parsers, but `parse_account` still requires an `account` nested object and `parse_search` still expects the legacy sectioned search shape.

5. **Search endpoint is completely different.**
   - Official: `GET /search/instant/mixed` with `text`, `type` (comma-separated type enum), `page`, `pageSize=36`, `withLikesCount=true`, optional `filter`, `withBestResults`, `locations`, etc.
   - Blood `net.blood:269` and Rust `src/api.rs:1535-1605` use legacy `/search` and `/search/suggest`. The official app has no `/search/suggest` usage and no legacy `/search` usage.

6. **Collection/likes flow is different.**
   - Official collection uses `POST /collection/sync` with revision/all-values sections and reads `values.likedAlbums`, `values.likedArtists`, etc. (`540` module action; `3594` module `45576`).
   - Blood `net.blood:271-283` and Rust `src/api.rs:2461-2510` use `GET /users/{uid}/likes/tracks?if-modified-since-revision=0` and then `POST /tracks` form data.
   - Official likes mutations use query parameters and `/{entityId}/remove` endpoints; Blood/Rust use `add-multiple`/`remove` form endpoints for tracks/playlists and `dislikes/tracks/remove` form body for undislike.

7. **Missing telemetry/state endpoints that drive official behavior.**
   - `/plays` (play reports), `/streams/progress/sync` + mark/save-current, `/lyric-views`, `/search/feedback`, `/search/suggestions/q2v/feedback`, `/account/settings`, `/account/experiments`, `/account/experiments/details`, pins, wave rooms, Ynison WebSocket, OTLP/RUM/ErrorBooster, `/log` and `/perf` player telemetry.
   - Rust has only a partial `sync_stream_position`; Blood has none of these.

### P1 — endpoint drift and missing features

- `GET /landing3?blocks=...` is legacy; official uses `/landing/skeleton/{id}` (e.g. `main`, `main_nologin`, `web_main`, `web_collection`, `non_music`, `kids`, `Search`, `artist_web`, `concerts`, `concert_page`) plus block source URLs. Official does **not** call `/landing/skeleton/main/tabs`.
- Official `POST /tracks` is `multipart/form-data` with repeated `trackIds`, `removeDuplicates`, `withProgress`, `withMixData`; Blood/Rust send URL-encoded `track-ids` + `with-positions`.
- Official tracks v2 endpoints: `GET /tracks/v2/tracks/{id}`, `PUT /tracks/v2/tracks/get-batch` JSON `{trackIds}`, `GET /tracks/{id}[:albumId]/full-info` (ETag via `if-none-match`).
- Official artist info is `GET /artists/{id}/info`; there is no official `/artists/{id}` bare call, no `/artists/{id}/blocks/artist-concerts`, no `/concerts/{id}/blocks/place`, no `/tracks/{id}/similar` in the 5.133.2 chunks, and no `/rotor/stations/list`.
- Official playlist move/insert/delete uses `POST /users/{uid}/playlists/{kind}/change-relative` with URL-encoded `diff` + `revision`. Rust `playlist_move_track` still posts to `/change` with extra `kind` form field (`src/api.rs:2815-2846`).
- Official `get-file-info` supports batch and new `/resources/v2/file-info`; official uses `encraw` downloads with AES-CTR decryption and 1 MiB byte ranges; Blood downloads via curl without encryption/range semantics.
- Official image URLs use a nearest-size bucket from `[30,50,80,100,200,300,400,600,800,1000]`, `orig`, and retina `m{n}x{n}`; avatars use `avatars.mds.yandex.net/get-yapic/{avatarId}/islands-middle` (or `islands-retina-middle`). Rust still uses `login.yandex.ru/info` + `avatars.yandex.net/.../islands-200`; Blood `parse_account` has no avatar parsing.

### P2 — robustness / protocol details

- Official retry policy: at most 2 total requests, constant backoff 1–2 s for `408, 429, 500, 502, 503, 504, NON_HTTP_ERROR, TIMEOUT` (`5200` module `71242`). Rust retries 3 attempts with exponential 250/500 ms (`src/api.rs:1362-1391`).
- Official adds `x-request-id` (UUID) and `x-retry-count` on retries; Rust sends neither.
- Official sends `x-yandex-music-without-invocation-info: 1` by default (omitted for a few resources, e.g. liked playlists and artist concerts); Blood has now added this header in `curl_run`/`curl_json`, Rust does not send it.
- Official captcha JSON `{type:"captcha", captcha:{"captcha-page": "..."}}` triggers a redirect; official resource errors preserve status and retry hooks.
- Official `GET /log`/`POST /log` telemetry is prefixless with **no API headers**; Rust has no equivalent.

---

## 2. Hosts, base URLs, and production configuration

### 2.1 Desktop environment values

- Desktop Next.js HTML base setup contains `"backendHostTld":"net"` (`app/index.html`, repeated 83 times across extracted pages). The API prefix is therefore `https://api.music.yandex.net`.
- Base API template in `3881` module `94846` / `3594` module `94846`: `` `https://api.music.yandex.${tld}` ``; desktop passes `tld="net"` into `createDesktopContainer` (`3025` module `23025` / `22` module `70047`).
- OAuth and Passport hosts are built with `.ru` for the desktop flow: `oauthUrl` calls `getPassportHostWithTld(..., RU, ...)`, yielding `https://oauth.yandex.ru`; Passport yields `https://passport.yandex.ru`.
- `index.js:30` build metadata: `VERSION: "5.133.2"`, branch hash above, build time above.

### 2.2 Host table

| Purpose | Host / URL | Evidence |
|---|---|---|
| API base | `https://api.music.yandex.net` | `app/index.html` baseSetup; `3881`/`3594` module `94846`; config `3760` |
| OAuth (implicit token) | `https://oauth.yandex.ru/authorize` | `3025` `eL.oauthUrl`; `3760` `oauthCredentials` |
| Passport auth | `https://passport.yandex.ru/auth` | `3025` `eL.authorizationUrl`; `3760` `passportCredentials` |
| OAuth callback page | `${window.origin}/oauth?redirectUri=...&language=...` (desktop origin is the custom app scheme, e.g. `music-application://desktop/oauth?...`; web origin is `https://music.yandex.<tld>`) | `3025` `eL.getRedirectUri`; `app/(technical)/oauth/page-7460846dcf9fe758.js` |
| Avatars (prod) | `https://avatars.mds.yandex.net/get-yapic/{avatarId}/islands-middle` / `islands-retina-middle` | `69658` module (`User`/Avatar); `540` |
| Avatars (test) | `https://avatars.mdst.yandex.net/get-yapic/...` | same module |
| Covers/images | `https://avatars.yandex.net/.../%%` (also `avatars.mds.yandex.net`, `music-avatars.music.yandex.net`) | `23672`/`33580` `lU`; CSP config `3760` |
| OTLP telemetry | `https://telemetry.music.yandex.net/telemetry/frontend` (timeout 10 s, export 60 s) | `3760` `techMetrics`; `3025` module `90692` |
| Player log | `https://log.strm.yandex.ru` (test: `https://log-test.strm.yandex.net`) | `3760` `player.telemetry.telemetryUrl` |
| Player perf | `https://strm.yandex.ru/perf` | `3760` `player.telemetry.perfLogUrl` |
| RUM / ErrorBooster click | `https://yandex.ru/clck/click` | `3760`; `index.js:201-205`, `250-260`; `30282` RUM config |
| Metrika | `mc.yandex.<tld>` / plus hosts; counter `0x65cd571` | `3760` CSP; `12862` module |
| Ynison redirector | `wss://ynison.music.yandex.ru/redirector.YnisonRedirectService/GetRedirectToYnison` | `3760` `ynisonConnectionConfig`; `9622` |
| Ynison hub (main connector) | `wss://{host}/ynison_state.YnisonStateService/PutYnisonState` | `3760` `hubConnectioPath`; `9622` `hubConnectionConfig` |
| Ynison hub (shadow connector, v2) | `wss://{host}/ynison_state.v2.YnisonStateService/PutYnisonState` | `3760` `hubV2ConnectionPath`; `3025` shadow connector overrides `hubConnectioPath` with `hubV2ConnectionPath` |
| Outage notice | `https://runtime-config.music.yandex.net/v1/apps/music/properties/outage-notice` | `3760`; `3025` module `23025` |
| Network reachability probe | `https://api.browser.yandex.ru/generate_204` | `3760` `networkReachability` |
| Lumen | `https://lumen.yandex.ru` | `3760` CSP; `3594` lumen resource |
| Video/clip player | `https://frontend.vh.yandex.ru/player/` with `service=ya-music&from=ya-music` | `3760` `vhMediaProvider` |
| Wave Lottie assets | `https://music-custom-wave-media.music.yandex.net/...` | `39585` module; CSP `3760` |
| Error booster form | `https://forms.yandex.ru/surveys/13927606.57c794e681ec872f6fc90d62251af7e85503f289` | `3760` `bugReport.formUrl` |
| Update endpoint | `https://desktop.app.music.yandex.net/stable/` | `index.js:30` `common.UPDATE_URL` |
| Acquisition/paywall offers | `https://api.acquisition-gwe.plus{env}.{sld}.{tld}/api/{version}/offers{composite}` (Yandex), `https://egw.acquisition.play{env}.{sld}.{tld}/api/{version}/offers{composite}` (Yango) | `5452` module `ey` |

### 2.3 Platform secrets and enums

[REA `ev_f7d648ea1e87fc1ab01fe946cd1b5f4aef29bbf9df3b3aa72cf3d6a86ad511fb` for config; `ev_53abd6ed02ce3381400205a672896ec334d6e6cee31d473fe705b68201d5b25d` for platform/client header construction.]

From `3760` `player.secretKey`:

| Platform | `x-yandex-music-client` suffix | Secret key |
|---|---|---|
| `web` | `YandexMusicWebNext` | `7tvSmFbyf5hJnIHhCimDDD` |
| `win32` | `Windows` | `kzqU4XhfCaY6B6JTHODeq5` |
| `darwin` | `MacOS` | `uz0zSpaYCLmgk6C7YLdo5F` |
| `linux` | `Linux` | `uVNvVMAvdrvjtwN0VlhEt2` |

Client header construction (`2499` module `8438` + `30282.CP`):

```text
`${"YandexMusicDesktopApp"}${"Windows"|"MacOS"|"Linux"}/${runtime.version}`
=> macOS 5.133.2: "YandexMusicDesktopAppMacOS/5.133.2"
```

Codec enum (`9673` module `87928`): `mp3`, `flac`, `aac`, `he-aac`, `flac-mp4`, `aac-mp4`, `he-aac-mp4`.

Quality enum (`3881` module `59359`): `lossless`, `hq`, `nq`, `lq`, `preview`, `smart_preview`.

Transport enum (`3881` module `60691`): `raw`, `encraw`.

Product quality → API quality mapping (`540`/`23797`):
`HIGH_QUALITY → lossless`, `BALANCED → nq`, `EFFICIENT → lq`, `PREVIEW → preview`, special entities → `smart_preview`.

Playback codec selection (`app/(product)/layout-96e01d0e5659cf99.js` `sk`):

```js
// Non-Safari desktop (the normal case):
{ transport: "encraw", codecs: ["flac","aac","he-aac","mp3","flac-mp4","aac-mp4","he-aac-mp4"] }
// i$.iy = ["flac","aac","he-aac","mp3"]; i$.DM = ["flac-mp4","aac-mp4","he-aac-mp4"]
// Safari/iOS cases use reduced lists; generative entities force transport "raw".
```

Offline downloader (`layout` trackDownloadTaskParams):

```js
secretKey: platformSecret, transport: "encraw",
variables: { chunkSize: 1048576, coverSize: 1000, codecs: ["flac","aac","he-aac","mp3"] }
maxConcurrentDownloads: 5
```

### 2.4 Device identity (`x-yandex-music-device`)

Electron main (`index.js:393`, `429-433`, `486-493`, `2193-2212`) creates runtime info:

```js
deviceInfo = {
  manufacturer: "",
  model: "",
  uuid: <persisted uuid v4>,
  os: os.platform(),            // "darwin" / "win32" / "linux"
  os_version: "",
  device_id: <sha256(hostname + platform + machine + totalmem + first valid MAC)>,
  clid: 0
}
runtime = { version: "5.133.2", branch, platform: deviceInfo.os, deviceInfo, deviceHostname: os.hostname().slice(0,50).trim() }
```

Preload exposes `window.musicDesktop.runtime` via `desktop:bootstrap` (`preload.js:2`, `165-210`). Renderer `e9.h` (`3025` module `47720`) serializes deviceInfo as:

```text
manufacturer=; model=; uuid=<uuid>; os=darwin; os_version=; device_id=<sha256>; clid=0
```

That exact string is sent in `x-yandex-music-device`.

### 2.5 Request headers (`3881` module `9666`, `3025` container)

`createRequestHeadersFromParams` builds:

| Header | Value / rule |
|---|---|
| `authorization` | `OAuth <token>` when token exists |
| `x-yandex-music-client` | `YandexMusicDesktopApp<Platform>/<version>` (desktop) |
| `accept-language` | current UI language (`ru`, `en`, `uz`, `kk`, etc.) |
| `x-yandex-music-device` | device string above |
| `x-yandex-music-multi-auth-user-id` | passport UID when multi-auth / present |
| `x-yandex-music-without-invocation-info` | `"1"` by default (`withoutInvocationInfo ?? true`); omitted when explicitly `false` (e.g. `getLikedPlaylists`, `getConcerts`) |
| `x-request-id` | random UUID if absent; set by `20049.xW` beforeRequest hook |
| `x-retry-count` | added on retry; also rewrites `x-request-id` as `<uuid>.<retryCount>` (`20049.ie`) |
| `x-request-deadline-ms` | `String(Date.now() + timeout)` when `sendRequestDeadline` is enabled |
| `x-ya-user-ticket`, `x-ya-service-ticket` | optional blackbox/TVM tickets |
| `x-yandex-icookie` | optional icookie |
| `x-forwarded-for-y`, `x-forwarded-for` | optional client IP forwarding |
| `tracestate`, `traceparent`, `referer` | optional tracing/referer |
| `cache-control` | optional per-request cacheControl |
| `X-Yandex-Music-Crowdtest-Token` | optional crowdtest token |
| `X-Yandex-Music-Content-Type` | rotor session requests: `contentType` (`adult`/`child` restriction mode) |
| `X-Yandex-Music-AI-Content-Rate` | rotor session requests when `aiContentReductionEnabled`: `reduced` |

Rotor session resources (`3594` module `34405` `createSessionRequestHeaders`) add the last two headers on top of the normal headers.

`createHttpOptions` also supports `excludeHeaders`, `withoutHeaders: true`, `withoutPrefixUrl: true`, and per-resource timeouts.

### 2.6 Retry policy and timeouts

Retry config (`5200` module `71242`):

```js
{
  statusCodes: {
    408: { attempts: [2000] }, 429: { attempts: [2000] },
    500: { attempts: [1000] }, 502: { attempts: [1000] },
    503: { attempts: [1000] }, 504: { attempts: [2000] },
    NON_HTTP_ERROR: { attempts: [1000] }, TIMEOUT: { attempts: [500] }
  },
  totalRequestsLimit: 2
}
```

- Policy is `constant-backoff`; with `totalRequestsLimit: 2`, this is one retry after the listed delay (unless `Retry-After` is present, in which case retry uses that).
- Retries apply to methods `GET/POST/PUT/PATCH/DELETE/HEAD` (`5200` module `R`).
- Rust `get()` (`src/api.rs:1362-1391`) does 3 attempts with exponential `250ms << attempt` + jitter; this differs.

Notable per-resource timeouts (`22` module `50383`; default 10 000 ms):

| Resource | Timeouts (ms) |
|---|---|
| account | experiments 130, experimentsDetails 600, settings 190, about 600 |
| search | getInstantMixedSearch 1000, sendFeedback 170, sendQ2vSuggestionsFeedback 2000 |
| tracks | getStorageData 140, getTracksMeta 2700, getLyrics 80, getFullInfoTrack 600, getCredits 400, getDisclaimer 150 |
| albums | getAlbumWithTracksIds/WithEtag/Rich 5000, getDisclaimer 150, getRelatedContent 1000, getAlbums 1000 |
| artists | getArtistTracks 650, getArtistTrackIds 310, getSafeDirectAlbums 210, getSimilarArtists 90, getConcerts 100, getInfo 2000 |
| users | getLikedAlbums/Artists 250, getDislikedArtists 200, getLikedPlaylists 480, createPlaylist 500, getPlaylistsByKinds 800, getCreatedPlaylists 670, getPlaylistWithRichTracks 1500, likeTrack 300, unlikeTrack 60, likeArtist 230, likeAlbum 120, likePlaylist 120, presaves 200–300 |
| rotor | getStationInfo 180, sessionNew 2000, sessionTracks 2000, sessionFeedback 450, waveLast 170, waveSettings 180, waveLastReset 30 |
| landing | getSkeleton 5000, getBlock 2000, getSpecialHeader 500, getPromoPreview 2000 |
| getFileInfo / resources | getFileInfo 2000, getByteRange 2000, batch 2000 |
| streams | progressSync/mark 150, markFinished 350, lyricViews 140 |
| telemetry | log/perfLog 2000 |

### 2.7 Error and captcha handling

- API error JSON is parsed by client/error code; official error handling distinguishes status codes and preserves request/response info. `index.js`/`3881`/`540` define `BaseException`/`GX` with `statusCode`, `code`, `data`.
- Captcha response detection in `22` module `eK.afterResponse`: if a JSON response (without `content-range`) is `{ type: "captcha", captcha: { "captcha-page": "<url>" } }`, the app replaces `window.location` with `captcha-page`.
- Official resource layer logs and retries; `401` is treated as auth/session failure; `404`/`400` often map to `NOT_FOUND` UI state.
- Prefixless endpoints (`/log`, `/perf`, lyrics download URL, file upload URL) use `withoutHeaders: true` and omit API headers (some also exclude `x-request-id`/`x-retry-count`).

---

## 3. Authentication and token storage

### 3.1 Official desktop flow

[REA `ev_476949ca850828c7909b10d0a897368f786626e87e954f101be47b3632085a0c` for desktop auth/container; `ev_2f756b3094095e3d10fb3e430ee9f4ce07de833f4858cb7c044b870e7d6a5ae0` for Electron passport cookie IPC; `ev_69e1fdb2fce92f2ae9c504a326e83a17358e7eca104d97ba0049f723501932bf` for OAuth callback page.]

1. **Passport login cookie is the source of truth.** Electron main reads cookie `yandex_login` on domain `.yandex.ru` and `Session_id` for diagnostics (`index.js:204-212`, `2627-2665`; `preload.js:11-12`, `183-184`). It also reads `yandexuid` for the Yandex ID.
2. Renderer auth class `eA` (`3025` module `23025`) loads passport login and yandexuid via `window.musicDesktop.authorization.getPassportLogin()` / `getYandexUid()`. `token` getter only returns the stored token if `passportLogin` is truthy.
3. If `passportLogin` is missing and token exists → `removeToken()` + reload. If token is missing and passport login exists and not on `/oauth` → redirect to `authorizationUrl`. If passport login and token owner login differ → redirect to OAuth URL.
4. `authorizationUrl`:

```text
https://passport.yandex.ru/auth?
  noreturn=1
  &origin=music_desktop
  &language=<lang>
  &retpath=<URL-encoded oauthUrl>
```

5. `oauthUrl`:

```text
https://oauth.yandex.ru/authorize?
  response_type=token
  &display=popup
  &scope=music:content
  &scope=music:read
  &scope=music:write
  &client_id=97fe03033fa34407ac9bcf91d5afed5b
  &redirect_uri=${window.origin}/oauth?redirectUri=<current-route>&language=<lang>
  &state=<random hex from Math.round(1e11*Math.random()).toString(16)>
  &origin=music_desktop
  &language=<lang>
```

On the desktop app, `window.origin` is the custom app scheme (`music-application://desktop`), so `redirect_uri` is `music-application://desktop/oauth?...`; the OAuth callback page then redirects to `${location.origin}/${redirectUri}`. On web it is `https://music.yandex.<tld>/oauth?...`.

6. OAuth callback page (`app/(technical)/oauth/page-7460846dcf9fe758.js`):
   - removes local `ymUid` and `ServiceWorkerCacheEnabled` / `isServiceWorkerCacheEnabled`;
   - parses URL hash params `access_token`, `expires_in`, `state`, optional `error`;
   - clears `window.location.hash`;
   - calls `authorization.setToken({ expiresIn: parseInt(expires_in,10), token: access_token, state })`;
   - redirects to `redirectUri` query param;
   - error code `E_OAUTH_PAGE_NO_TOKEN` if token missing.
7. `setToken` (`3025` `eL.setToken`):
   - requires non-empty state and `state === stored oauthState`; otherwise reports `state-missing` / `state-mismatch` and does not store;
   - stores token in storage key `oauth` with cookie/storage expiry `Math.floor(expiresIn / 86400)` days;
   - reads back to verify storage.
8. OAuth state key `oauthState` is stored with 1-day expiry; `updateOauthState` writes random hex.

Storage keys (`15253` enum, `index.js`/`preload`):
`oauth`, `oauthState`, `yandex_login`, `yandexuid`, `ymUid`, `Session_id`/`SessionId`, `YmPlayerQuality`, `YmPlayerVolume`, `YmPlayerPrevVolume`, `YmPlayerRepeatMode`, `YmPlayerShuffle`, `EqualizerConfig`, `CrossFadeMode`, `contentRestrictionEnabled`, `offlineMode`, `desktopPaywall`, `isServiceWorkerCacheEnabled`, `YnisonDeviceId`, `SavedUserLanguage`, `Theme`, `CustomPlayerThumbConfig`, etc.

### 3.2 Logout

- The account menu's `LOGOUT` / `LOGOUT_MASTER` handlers (`7006` module `22383`/`F`) remove `ymUid` and `ServiceWorkerCacheEnabled`/`isServiceWorkerCacheEnabled` from local storage.
- The official app does not call a Music API logout endpoint; Passport/user widget controls Passport cookie logout. The OAuth page also clears local `ymUid`/service-worker cache keys.
- Blood/Rust `clear_token` (`blood/app/net.blood:565-577`) only removes local files; this is acceptable for a standalone client, but it is not Passport logout.

### 3.3 Difference from Blood/Rust

- Blood `net.blood:5-8` and Rust `src/api.rs:271-272`, `3461-3520` implement OAuth device flow:
  - `POST https://oauth.yandex.ru/device/code` with `client_id=23cabbbdc6cd418abb4b39c32c41195d`, `device_id`, `device_name`;
  - `POST https://oauth.yandex.ru/token` with `grant_type=device_code`, `code`, `client_id`, `client_secret=53bc75238f0c4d08a118e51fe9203300`.
- This flow is **not** used by official desktop 5.133.2. It may still work as an alternate login mechanism, but parity requires implementing the Passport + implicit OAuth callback flow (or at least supporting the official token/client id and cookie semantics). The official client id is `97fe03033fa34407ac9bcf91d5afed5b` and there is no client secret in the desktop flow.
- Official auth diagnostics use Electron IPC channels `desktop:authorization:get-passport-login`, `desktop:authorization:get-yandex-uid`, `desktop:authorization:diagnostic` (`preload.js:10-12`, `183-184`).

---

## 4. Response conventions and key payload shapes

The official API is inconsistent between legacy endpoints (`result` wrapper) and newer endpoints (top-level). The following table records what the official 5.133.2 app actually consumes.

### 4.1 Envelope table

| Endpoint | Method | Response root / key shape |
|---|---|---|
| `/account/about` | GET | **Top-level** `{uid, login, avatarId, hasPlus, publicId, publicName, isChild, userSessionRegionIso, geoRegionIso, serviceAvailable, options[]}` (no `result`, no `account` wrapper) |
| `/account/settings` | POST | **Top-level** settings object `{wizardIsPassed?, userCollectionHue?, childModEnabled?, userMusicVisibility?, aiContentReductionEnabled?}`; request has query params only, no body |
| `/account/experiments` | GET | Top-level experiment map/object |
| `/account/experiments/details` | GET | Top-level experiment details map; app filters to allowed experiment names |
| `/search/instant/mixed` | GET | **Top-level** `{results:[{type, album/artist/playlist/track/wave/podcast/podcast_episode/clip/concert}], misspellResult?, bestResults?, q2vResults?, filters?, perPage, lastPage, searchRequestId}` |
| `/search/feedback` | POST | JSON body; no result wrapper used |
| `/search/suggestions/q2v/feedback` | POST | JSON `{events}`; no result wrapper used |
| `/users/{uid}/search-history` | GET | **Top-level array** of history entries; app maps directly |
| `/users/{uid}/search-history/clear` | GET | JSON response; app ignores body |
| `/tracks` | POST | **Top-level array** of track objects (app does `[r] = await getTracksMeta(...)` and `i.map`) |
| `/tracks/v2/tracks/{id}` | GET | Track object directly |
| `/tracks/v2/tracks/get-batch` | PUT | **Top-level array** of tracks (`Array.isArray(l)` check in album action) |
| `/tracks/{id}[:albumId]/full-info` | GET | Top-level `{track, similarTracks:[...]}` |
| `/tracks/{id}/supplement` | GET | Top-level `{description,...}` |
| `/tracks/{id}/lyrics` | GET | **Top-level** `{downloadUrl, major:{id,name,prettyName}, externalLyricId, lyricId, writers:[...]}` (no `result`) |
| `/get-file-info` | GET | **Top-level** `{downloadInfo:{urls[], codec, bitrate, quality, transport, key?, ...}, responseTime?, url?}` (old endpoint; JS spreads JSON then reads `l.downloadInfo`) |
| `/resources/v2/file-info` | GET | **Raw download-info object** (JS returns `{fileInfo: await r.json(), ...}` and caller uses `e.fileInfo` directly) |
| `/get-file-info/batch` | GET | `{downloadInfos:[{trackId, ...downloadInfo}]}` |
| `/resources/v2/file-info/batch` | GET | `{fileInfos:[{trackId, ...downloadInfo}]}` |
| `/tracks/{id}/download-info` | GET | Top-level download info (used by storage/download flow; not primary playback path) |
| `/albums/{id}/with-tracks` | GET | **Top-level album object** with `volumes: [[track,...], ...]`; app uses `b.volumes`, `b.labels`, `b.deprecation` directly |
| `/albums` | GET | Top-level array of albums (`album-ids` query) |
| `/artists/{id}/info` | GET | **Top-level** `{artist:{...}, deprecation?, donation?, stats?, brandedButton?, covers?, artistType?}` (app destructures `{artist, deprecation}`) |
| `/artists/{id}/tracks` | GET | Resource returns `.json()` directly (no `result` unwrap); callers consume the track list. Blood/Rust currently parse `result.tracks`. |
| `/artists/{id}/track-ids` | GET | **Top-level array** of track IDs (app calls `t.map`) |
| `/artists/{id}/discography-albums` etc. | GET | **Top-level** `{albums:[...], pager:{...}}` (app uses `o.albums`, `o.pager.total`) |
| `/users/{uid}/playlists/list` | GET | **Top-level array** of playlist objects (app calls `t.map(td.j)`) |
| `/users/{uid}/playlists` | POST | **Top-level array** of playlist objects with `tracks`, `revision` (app uses `d.map(lE)` and `a.tracks`, `a.revision`) |
| `/users/{uid}/playlists/{kind}` | GET | **Top-level playlist object** with `playlistUuid`, `tracks`, `revision`, `modified`, `uid`, `kind`, etc. (app uses `a.playlistUuid`, `l.tracks`, `l.revision`) |
| `/playlist/{uuid}` | GET | **Top-level playlist object** with `tracks`, `revision`, `modified` (app uses `l.tracks`, `l.revision`) |
| `/playlists` | GET | Top-level `{playlists:[...]}` (app uses `s.playlists`) |
| `/users/{uid}/likes/albums/page` | GET | **Top-level** `{albums:[{album, artists?, trailer?}], pager:{total, ...}}` |
| `/users/{uid}/likes/artists/page` | GET | **Top-level** `{artists:[...], pager:{total}}` |
| `/users/{uid}/likes/playlists` | GET | **Top-level** `{result:[{playlist,...}], pager:{...}}`; resource returns `{likedPlaylists: s.result, pager: s.pager}` |
| `/users/{uid}/dislikes/artists` | GET | **Top-level array** of artists (app does `(a or []).map` in JS) |
| `/users/{uid}/dislikes/tracks` | GET | **Top-level** `{library:{tracks:[{id, albumId, ...}]}}` (app destructures `{library:{tracks}}`) |
| `/users/{uid}/presaves` | GET | Top-level `{upcomingAlbums:[...]}` (app uses `t.upcomingAlbums`) |
| `/collection/sync` | POST | Top-level `{values:{likedAlbums:{info:{revision}, values:{liked:[{albumId}], disliked:[]}}, likedArtists:{...artistId...}, likedTracks:{...trackId...}, likedClips:{...clipId...}, likedPlaylists:{values:{liked:[{compositeData:{uid,kind}}]}}, likedWaves:{...seeds,timestamp...}}}` |
| `/collection/v1/waves` | GET | Top-level collection wave response (`getWaves` returns `.json()` directly) |
| `/rotor/session/new` | POST | **Top-level** `{radioSessionId, batchId, sequence:[{track, ...}], wave:{seeds, ...}, terminated}` (no `result`; `requestSession` reads fields directly) |
| `/rotor/session/{id}/tracks` | POST | Same top-level session response shape |
| `/rotor/session/{id}/feedback/` | POST | JSON response; no wrapper assumed |
| `/rotor/wave/settings` | GET | **Top-level** `{settingRestrictions:{diversity?, moodEnergy?, language?}, blocks:[{type:"contexts", items:[...]}]}` (no `result`) |
| `/landing/skeleton/{id}` | GET | **Top-level** `{id, title, blocks:[...]}`; one block is tabs with `data:{selectedTabIndex, source, tabs:[{id,title,blocks}]}`; other blocks are upper blocks |
| `/landing/block/{blockId}/entities` | GET | Block JSON (top-level, no `result` required; Rust already unwraps optionally) |
| `/landing3/chart` | GET | **Top-level** `{chart:{title, playlistUuid, uid, kind, tracks:[{track:...}]}}` |
| `/landing3/metatags` | GET | Top-level response; no `result` unwrap in resource |
| `/tracks/{id}/lyrics` | GET | Top-level (see above) |
| `/pins` | GET | Top-level pins response |
| `/pin/*` | PUT/DELETE | JSON body; response `.json()` directly |
| `/promo/block/banners` | GET | JSON response; app reads fields directly |
| `/promo/feedback` | POST | JSON body; response `.json()` directly |
| `/ads/save-ads` | POST | Query params; response `.json()` directly |
| `/after-track` | GET | JSON response; app reads `ad`, etc. directly |
| `/streams/progress/*` | POST | JSON response; no wrapper assumed |
| `/plays` | POST | JSON response; no wrapper assumed |
| `/lyric-views` | POST | JSON body; no response used |

> Important: `payload()` in current `blood/app/model.blood` unwraps `result` if present and otherwise returns root. That fixes many top-level responses for Blood, but does **not** fix shapes where the official response has a different internal structure (`/account/about` has no `account` key; `/search/instant/mixed` has `results` rather than `tracks/albums/...`; `/tracks/{id}/lyrics` has no `result`; `/rotor/wave/settings` has no `result`). Rust still explicitly expects `result` in most methods.

### 4.2 Representative exact payload shapes

[REA `ev_240b2ec22d4fbf1188e71dcd1de6d24d0edf9d707baeaffb487289f8160fb06b` for resource definitions; `ev_1555be1191151d80444549f1d9085f4d613d08de4628ec10a58a6bbe74ddede0` for models/actions.]

#### Account `/account/about`

```json
{
  "uid": 123456789,
  "login": "user",
  "avatarId": "abc123",
  "hasPlus": true,
  "publicId": "public-id",
  "publicName": "Name",
  "isChild": false,
  "userSessionRegionIso": "RU",
  "geoRegionIso": "RU",
  "serviceAvailable": true,
  "options": ["ALICE_PRO"]
}
```

The official model (`540` account model) parses exactly these fields; `options` is filtered to strings. `uid` is stored in local storage `ymUid`.

#### Account settings `/account/settings`

Request (`3594` module `38470` `settings`): `POST /account/settings?childModEnabled=...&userMusicVisibility=...&aiContentReductionEnabled=...`, no body. Response model fields (`540`):
`wizardIsPassed`, `userCollectionHue`, `isChildModeEnabled`/`childModEnabled`, `userMusicVisibility`, `aiContentReductionEnabled`. The response is a settings object directly (`s.settings(a)` returns JSON; `setSettings` checks `n.childModEnabled` and `n.aiContentReductionEnabled` against requested values).

#### Search `/search/instant/mixed`

Request example (`540` search action):

```text
GET /search/instant/mixed?
  text=<query>
  &type=album,artist,playlist,track,wave,podcast,podcast_episode,clip,concert
  &page=0
  &pageSize=36
  &withLikesCount=true
  &withBestResults=true      // only for TOP filter
  &filter=...                // optional; omitted for TOP
  &locations=...             // optional concerts location
```

Type enum (`4533` module `39151`): `all, track, album, artist, playlist, wave, genre, user, ugc_track, podcast, podcast_episode, video, lyrics, clip, book, concert`.
The official search action starts with `s9 = [album, artist, playlist, track, ugc_track, wave, podcast, podcast_episode, clip, concert]`; for TOP it removes `ugc_track`; it removes `clip` on mobile/no-clips, `concert` unless experiment enabled, `wave` when recommendation experiment disables waves. The resource maps `nocorrect: t.nocorrent` (sic), and the action does not pass it, so official default search does not send `nocorrect`.

Response consumed:

```json
{
  "results": [
    { "type": "track", "track": { "id": 123, "title": "...", "artists": [], "albums": [], "durationMs": 180000, "coverUri": "avatars.yandex.net/.../%%", "available": true } },
    { "type": "album", "album": { "id": 456, "title": "...", "coverUri": "..." } },
    { "type": "artist", "artist": { "id": 789, "name": "..." } },
    { "type": "playlist", "playlist": { "uid": 1, "kind": 2, "title": "..." } },
    { "type": "wave", "wave": { "title": "...", "subTitle": "...", "seeds": ["..."], "color": "#...", "image": "...", "id": {"type": "genre", "tag": "..."}, "agent": {} } },
    { "type": "podcast", "podcast": { "...album-like..." } },
    { "type": "podcast_episode", "podcast_episode": { "...track-like..." } },
    { "type": "clip", "clip": { "clipId": "...", "title": "...", "thumbnail": "...", "duration": 30, "previewUrl": "..." } },
    { "type": "concert", "concert": { "concert": { "...": "..." }, "minPrice": {"value": 1000, "currencySymbol": "₽"} } }
  ],
  "misspellResult": "optional corrected query",
  "searchRequestId": "request-id",
  "bestResults": [
    { "type": "album", "best_result_album": { "album": {}, "artists": [], "trailer": {} } },
    { "type": "playlist", "best_result_playlist": { "playlist": {}, "likesCount": 10, "trackCount": 20, "trailer": {} } },
    { "type": "track", "best_result_track": {} }
  ],
  "q2vResults": [
    { "query_to_vibe": { "wave": {}, "agent": {} } }
  ],
  "filters": [{ "id": "track", "displayName": "Треки" }],
  "perPage": 36,
  "lastPage": false
}
```

Search history (`540` action): `GET /users/{uid}/search-history?supportedTypes=artist,album,track,playlist,wave,podcast,podcast_episode`; response is a top-level array of `{type, track|album|artist|playlist|...}` entries, mapped directly. `GET /users/{uid}/search-history/clear` clears it.

#### Tracks

`POST /tracks` FormData (`3594` module `11138`):

```text
trackIds=<id1>&trackIds=<id2>&...   // repeated FormData entries
removeDuplicates=false
withProgress=true|false
withMixData=true|false
```

Response is a top-level array of track objects. `GET /tracks/v2/tracks/{id}` returns a track. `PUT /tracks/v2/tracks/get-batch` JSON `{trackIds:[...]}` returns a top-level array. `GET /tracks/{id}:{albumId}/full-info` returns `{track, similarTracks:[...]}` (track id can be `trackId:albumId`).

`GET /tracks/{id}/lyrics?sign=<sign>&timeStamp=<ts>&format=TEXT|LRC` response (top-level):

```json
{
  "downloadUrl": "https://.../lyrics.lrc",
  "major": { "id": 1, "name": "Major", "prettyName": "Major" },
  "externalLyricId": "ext-id",
  "lyricId": 123,
  "writers": ["Writer 1", "Writer 2"]
}
```

The app then calls the prefixless resource `getLyricsText(downloadUrl)` (`GET <downloadUrl>` with no API headers, returns text). `POST /lyric-views` JSON:

```json
{
  "lyricViews": [
    {
      "id": "<random UUID>",
      "trackId": "<track id>",
      "majorId": 1,
      "lyricId": 123,
      "externalLyricId": "ext-id",
      "lyricFormat": "TEXT",
      "albumId": "optional album id",
      "playlistId": "optional playlist id"
    }
  ]
}
```

#### Albums and artists

`GET /albums/{id}/with-tracks` query (`3594` module `47856`):

```text
resumeStream=<bool>&page=<n>&pageSize=<n>&sort-order=<order>&richTracks=true|false&withListeningFinished=true
```

Response top-level album object with `volumes` nested arrays of tracks; official album action reads `b.volumes`, `b.labels`, `b.deprecation`, `b.description`, `b.duplicates`, etc. There is also an ETag variant that sends `if-none-match` and treats `304` as `{notModified:true, etag}`.

`GET /artists/{id}/info` response top-level:

```json
{
  "artist": { "id": 123, "name": "...", "cover": {"uri": "...", "color": "..."}, "counts": {"tracks": 10}, "isAvailable": true },
  "deprecation": { "targetArtistId": 456 },
  "donation": { "tipUrl": "..." },
  "stats": { "lastMonthListeners": 1000 },
  "brandedButton": { "title": "...", "action": {"weblink": "..."} },
  "covers": [{ "uri": "..." }],
  "artistType": "COMPOSER"
}
```

#### Playlists and likes

`GET /users/{uid}/playlists/{kind}` / `GET /playlist/{uuid}` response is top-level playlist object; official playlist action reads `playlistUuid`, `tracks`, `revision`, `modified`, `uid`, `kind`, etc. `GET /users/{uid}/playlists/list` is a top-level array of playlist objects. `POST /users/{uid}/playlists` (batch by kinds) returns a top-level array with `tracks` and `revision`.

Playlist mutations (`3594` module `63090`):

- `POST /users/{uid}/playlists/create?visibility=...&title=...&description=...` (query params)
- `POST /users/{uid}/playlists/{kind}/name?value=...`
- `POST /users/{uid}/playlists/{kind}/description?value=...`
- `POST /users/{uid}/playlists/{kind}/visibility?value=...`
- `POST /users/{uid}/playlists/{kind}/delete`
- `POST /users/{uid}/playlists/{kind}/change-position?from=...&to=...`
- `POST /users/{uid}/playlists/{kind}/change-relative` with URL-encoded body `diff=<JSON>&revision=<n>`; response `{revision, available?}`.
- `POST /users/{uid}/playlists/{kind}/cover/upload` multipart form field `image` (Rust uses `image`, matching official? Official resource passes `body: t.formData`; official upload UI uses field `image`; Rust uses `image`).
- `GET /users/{uid}/playlists/{kind}/trailer`

Likes/dislikes official actions (`3594` module `63090`, used by `540` collection actions):

```text
POST /users/{uid}/likes/tracks/add?track-id=<id>          -> response has revision
POST /users/{uid}/likes/tracks/{entityId}/remove          -> response has revision
POST /users/{uid}/dislikes/tracks/add?track-id=<id>       -> response has revision
POST /users/{uid}/dislikes/tracks/{entityId}/remove       -> response has revision
POST /users/{uid}/likes/artists/add?artist-id=<id>
POST /users/{uid}/likes/artists/{id}/remove
POST /users/{uid}/dislikes/artists/add?artist-id=<id>
POST /users/{uid}/dislikes/artists/{id}/remove
POST /users/{uid}/likes/albums/add?album-id=<id>
POST /users/{uid}/likes/albums/{id}/remove
POST /users/{uid}/likes/playlists/add?owner-uid=<uid>&kind=<kind>
POST /users/{uid}/likes/playlists/{ownerUid}-{kind}/remove
POST /users/{uid}/likes/clips/add?clip-id=<id>
POST /users/{uid}/likes/clips/{id}/remove
POST /users/{uid}/presaves/add?albumId=<id>&likeAfterRelease=<bool>
POST /users/{uid}/presaves/remove?albumId=<id>
```

Note `entityId` for a track can be `trackId:albumId` (collection actions pass this when album is known). `likeTrack`/`dislikeTrack` return `OK` only when response JSON has a truthy `revision`; playlist like checks `await r.json() === "ok"` in official code (response is JSON string `"ok"`).

Collection sync (`3594` module `45576`, `540` collection action):

```json
POST /collection/sync
{
  "likedAlbums": { "revision": 123 } | { "allValuesRequired": true },
  "likedArtists": { "revision": 123 } | { "allValuesRequired": true },
  "likedTracks": { "revision": 123 } | { "allValuesRequired": true },
  "likedClips": { "revision": 123 } | { "allValuesRequired": true },
  "likedWaves": { "revision": 123 } | { "allValuesRequired": true },
  "likedPlaylists": {},
  "presavedAlbums": { ... },
  "ownPlaylists": { ... }
}
```

Official default collection load sends `likedAlbums`, `likedArtists`, `likedPlaylists:{}`, `likedTracks`, `likedClips`, `likedWaves`; `likedPlaylists` always asks for all values (`{}`). Response `values` sections each contain `info.revision` and `values.liked` / `values.disliked`; playlist liked entries use `compositeData:{uid,kind}`; wave liked entries use `{seeds, timestamp}`.

#### Rotor / Wave

`POST /rotor/session/new` JSON body (official `540` session action):

```json
{
  "seeds": ["user:onyourwave"],
  "queue": [],
  "includeTracksInResponse": true,
  "includeWaveModel": true,
  "interactive": true,
  "allowExplicit": true,
  "sessions": [ { "sessionId": "...", "seeds": ["..."], "feedbacks": [...] } ],
  "aiContentReductionEnabled": true
}
```

Headers include `X-Yandex-Music-Content-Type: adult|child` (when content restriction mode set) and `X-Yandex-Music-AI-Content-Rate: reduced` when AI reduction is enabled. Response top-level:

```json
{
  "radioSessionId": "session-id",
  "batchId": "batch-id",
  "sequence": [
    { "track": { "id": 123, "realId": 123, "albums": [{"id": 456}], "title": "...", "durationMs": 180000, "liked": false, "trackParameters": {} } }
  ],
  "wave": { "seeds": ["user:onyourwave"], "stationId": "...", "title": "...", "subTitle": "...", "color": "...", "image": "...", "agent": {} },
  "terminated": false
}
```

`POST /rotor/session/{radioSessionId}/tracks` JSON:

```json
{
  "queue": ["trackId:albumId", "..."],
  "aliceExperiments": "...",
  "djData": "...",
  "useIchwill": true,
  "feedbacks": [...],
  "sessions": [...],
  "aiContentReductionEnabled": true
}
```

Feedback event enum (`540` module `41747`): `radioStarted, trackStarted, trackFinished, skip, skipFailed, like, dislike, ad, jingle, unlike, undislike, combinedQueueStarted, playableItemStarted, playableItemFinished, playableItemSkip, playableItemLike, playableItemDislike, playableItemUnlike, playableItemUndislike`.

Feedback request (`POST /rotor/session/{radioSessionId}/feedback/`): `{event, batchId, from}`; `trackId` inside event is `realId:albumId` when album exists. Event shapes:

```json
{"type":"radioStarted","timestamp":"2026-...Z","from":"..."}
{"type":"trackStarted","timestamp":"...","trackId":"123:456"}
{"type":"trackFinished","timestamp":"...","trackId":"123:456","totalPlayedSeconds":180.0,"trackLengthSeconds":180.0}
{"type":"skip","timestamp":"...","trackId":"123:456","totalPlayedSeconds":12.3}
{"type":"like","timestamp":"...","trackId":"123:456"}
```

`POST /rotor/session/{radioSessionId}/feedbacks/` body `{feedbacks:[{event,batchId,from}]}`; `POST /rotor/sessions/feedbacks/` body `{sessions:[{sessionId,seeds,feedbacks}]}`. `GET /rotor/wave/settings?seeds=...` response top-level `{settingRestrictions:{diversity,moodEnergy,language}, blocks:[{type:"contexts", items:[{name, id:{type,tag}, specialContext, specialContextImage}]}]}`. `GET /rotor/wave/last`, `POST /rotor/wave/last/reset`, `GET /rotor/station/{stationId}/info`, `GET /rotor/station/{stationId}/stream`, `POST /rotor/station/{stationId}/feedback?streamId=...` JSON `{type,timestamp}`, `POST /rotor/combined/session/landing|new|{sessionid}/next`, `GET /rotor/stations/dashboard?limit=`.

#### Landing / home

`GET /landing/skeleton/{id}?showWizard=<bool>&locations=<...>` response top-level:

```json
{
  "id": "main",
  "title": "...",
  "blocks": [
    { "type": "TABS", "data": { "selectedTabIndex": 0, "source": { "uri": "/landing/block/...", "count": 10 }, "tabs": [ { "id": "tab-id", "title": "...", "blocks": [ { "type": "...", "source": {...}, "data": {...} } ] } ] } },
    { "type": "...", "source": { "uri": "/landing/block/...", "count": 5, "countWeb": 10 }, "data": {...} }
  ]
}
```

Official skeleton ids (`3881` module `23706`): `web_main`, `main`, `web_collection`, `non_music`, `kids`, `main_nologin`, `Search` (capital S), `artist_web`, `concerts`, `concert_page`. The official app does **not** call `/landing/skeleton/main/tabs`; tabs are inside the skeleton block data.

Block loading (`3881` module `61845` `getBlock`): takes `source` from a block, builds URL `prefixUrl + source.uri`, appends query parameters:
- `countWeb` is appended as `count` normally, but as `limit` when block type is `CHART_TRACKS`;
- any extra `source` fields are appended as query params (e.g. `fullList=true` for mixes);
- request uses `withoutPrefixUrl: true` and returns JSON directly (no `result` unwrap).

`GET /landing/block/{blockId}/entities?page=<n>&pageSize=<n>` returns block JSON. `GET /landing/special-header`; `GET /landing/promo/preview?promoId=<id>`.

`GET /landing3/chart` response top-level:

```json
{
  "chart": {
    "title": "...",
    "playlistUuid": "...",
    "uid": 1,
    "kind": 2,
    "tracks": [
      { "track": { "id": 123, "title": "...", "artists": [], "albums": [] } }
    ]
  }
}
```

`GET /landing3/metatags` is also present; there is no `/landing3/podcasts` resource in 5.133.2. Podcast chart uses `/chart/podcasts` and `/chart/podcasts/category/{categoryId}`.

#### Progress, plays, and lyric views

`POST /streams/progress/sync` JSON (`3594` module `65954`; `layout` progress sync):

```json
{
  "lastSyncTimestamp": "2026-12-31T12:00:00.000Z",
  "trackStreams": [
    {
      "trackId": "123",
      "positionSec": 42,
      "trackLengthSec": 180,
      "finished": false,
      "timestamp": "2026-12-31T12:00:00.000Z"
    }
  ]
}
```

Only tracks with `meta.rememberPosition === true` are synced. The app sends on a 30 s timer while playing, and on finish with `positionSec = trackLengthSec` and `finished: true`. Values are `Math.floor` of position/duration.

`POST /streams/progress/mark-album-finished?albumId=`, `mark-album-unfinished?albumId=`, `mark-finished?trackId=`, `mark-unfinished?trackId=`, `save-current?trackId=&positionSec=&trackLengthSec=&finished=&timestamp=`.

`POST /plays?clientNow=<ISO>` JSON `{plays:[...]}`. A play object built by the player pipeline (`layout` modules `a5`, `aD`, middlewares) includes:

```json
{
  "playId": "entity-play-id",
  "from": "...",
  "timestamp": "2026-12-31T12:00:00.000Z",
  "albumId": "456",
  "context": "playlist|album|artist|radio|search|...",
  "contextItem": "...",
  "trackId": "123",
  "generativeStreamId": "optional instead of trackId",
  "totalPlayedSeconds": 42.5,
  "endPositionSeconds": 42.5,
  "trackLengthSeconds": 180,
  "addTracksToPlayerTime": "<random>-<epochSec>",
  "fromCache": false,
  "isRestored": false,
  "audioAuto": "none",
  "audioOutputName": "Динамик",
  "audioOutputType": "Speaker",
  "changeReason": "in_progress|finish|skip|dislike|back_skip|other_track",
  "seek": false,
  "pause": false,
  "startTimestamp": "...",
  "maxPlayerStage": "prepare|...",
  "isRepeated": false,
  "smartPreview": false,
  "radioSessionId": "...",
  "batchId": "...",
  "isFromAutoflow": false,
  "isFromPumpkin": false,
  "playlistId": "uid:kind",
  "utmSource": "...",
  "utmMedium": "...",
  "utmCampaign": "...",
  "utmTerm": "...",
  "yclid": "...",
  "fadeMode": "...",
  "expectedTrackLengthSeconds": 180
}
```

Report lifecycle: start play at track start; partial progress play when `totalPlayedSeconds >= 30.1` or every 30 s; pause play; end play; interrupted play finalized with `changeReason`/hook reason; plays are persisted locally and retried. `changeReason` enum (`9673` module `1035`): `finish, skip, dislike, back_skip, other_track, in_progress`.

---

## 5. Signing, file-info, and media URLs

### 5.1 `get-file-info` / `resources/v2/file-info`

[REA `ev_d964edabe395014029a72a22f064001848c87e9ba1c0291dcb7542546a62b0a6` for base resource/signing helper; `ev_69e1fdb2fce92f2ae9c504a326e83a17358e7eca104d97ba0049f723501932bf` for download/encraw and file-info wrappers; `ev_f7d648ea1e87fc1ab01fe946cd1b5f4aef29bbf9df3b3aa72cf3d6a86ad511fb` for keys/codecs.]

Request (both endpoints same query keys):

```text
GET /get-file-info?ts=<unixSec>&trackId=<id>&quality=<lossless|hq|nq|lq|preview|smart_preview>
  &codecs=<comma-joined>&transports=<comma-joined>&sign=<base64url-safe? no: standard unpadded>&fromPromoLanding=<optional bool>
GET /resources/v2/file-info?...same...
GET /get-file-info/batch?ts=...&trackIds=<comma-joined>&quality=...&codecs=...&transports=...&sign=...
GET /resources/v2/file-info/batch?...same...
```

Signing (`3881` module `91577` + `app/(product)/layout` `iJ`):

```text
ts = Math.floor(Date.now() / 1000)
data = ts + trackId + quality + codecs.join("") + transports.join("")
sign = base64_standard(HMAC_SHA256(platformSecretKey, data)) with trailing "=" removed
```

- Batch signature: `data = ts + trackIds.join(",") + quality + codecs.join("") + transports.join("")`.
- Official code trims trailing `=` (`.slice(0, -1)` in `91577.m` / `createSign`; note this actually strips exactly one `=`; base64 of SHA-256 is 44 chars ending with `=`, so result is 43 chars). Blood `file_info_endpoint` strips all trailing `=`; Rust `trim_end_matches('=')` strips all; for SHA-256 standard base64 there is normally exactly one `=`, so equivalent in practice, but exact behavior should be one trailing char or all padding only for the standard SHA-256 output.
- Platform secret is selected by `Ef(config, platform)` from `player.secretKey`; on macOS use `uz0zSpaYCLmgk6C7YLdo5F`.

Official response handling:

- Old `/get-file-info`: response `{downloadInfo: {...}, responseTime?, url?}`; caller reads `downloadInfo`.
- New `/resources/v2/file-info`: resource wraps raw body as `{fileInfo: await r.json(), responseTime, url}`; caller uses `fileInfo` directly as downloadInfo.
- Batch old: `{downloadInfos:[...]}`; new: `{fileInfos:[...]}`; each item includes `trackId`.
- Download info fields consumed: `urls[]` (first URL used), `codec`, `bitrate`, `quality`, `transport`, `key` (for `encraw`), optional `error` object. Official `createMediaSource` throws if `"error" in downloadInfo` or `urls[0]` missing.

Playback fallback: if `downloadInfo` has no error, returned codec is **not** in `["flac-mp4","aac-mp4","he-aac-mp4"]`, and `transport === "encraw"`, official retries the same request with `transports=["raw"]`. On retry failure it throws `Error in get-file-info retry enclaw request` (sic).

Download/offline encryption (`6820` module `es`):

```js
key = hex decode(downloadInfo.key)             // AES-CTR key
counter = bigEndian128(loadedBytes / 16)        // 16-byte counter; initially zeros
decrypt = crypto.subtle.decrypt({name:"AES-CTR", counter, length:128}, key, chunk)
```

Downloader uses byte-range requests `GET <srcUrl>` with `Range: bytes=<start>-<end>` and excludes `x-request-id`/`x-retry-count` headers; chunk size 1,048,576 bytes; cover size 1000. Official downloads do not use a separate cover download header; image fetch uses `fetch(url, {cache:"no-store", headers:{Accept:"image/webp, */*"}})`.

### 5.2 Lyrics signing

`540` `ov` + `op.createHmac`:

```text
ts = Math.floor(Date.now() / 1000)
data = trackId + ts
sign = HMAC_SHA256(platformSecretKey, data).digest("base64")   // standard base64 WITH padding
GET /tracks/{trackId}/lyrics?sign=<urlencoded>&timeStamp=<ts>&format=TEXT|LRC
```

Response top-level `{downloadUrl, major:{id,name,prettyName}, externalLyricId, lyricId, writers}`. The lyrics text is fetched from `downloadUrl` using the prefixless resource with no API headers and `.text()`. Official does not call LRCLIB; Rust's `lrclib_lyricsfile` (`src/api.rs:3010-3058`) is a Blood/Rust-specific fallback, not official parity.

### 5.3 Image and avatar URLs

Cover/image builder (`3881`/`23672` `lU` and `4786`/`33580` `w`):

```js
const sizes = [30, 50, 80, 100, 200, 300, 400, 600, 800, 1000];
if (size === "orig") replacement = "orig";
else {
  const n = size ? nearest(sizes, Number(size)) : 100;
  replacement = retina ? `m${n}x${n}` : `${n}x${n}`;
}
url = "https://" + uri.replace("%%", replacement).replace(/^(https*:\/\/)/, "");
```

- `retina` is used for 2x `srcSet`; `size` defaults to 100 when omitted.
- Avatar builder (`69658` module): prod env `https://avatars.mds.yandex.net/get-yapic/${avatarId}/${retina ? "islands-retina-middle" : "islands-middle"}`; test env uses `avatars.mdst.yandex.net`. There is no `login.yandex.ru/info` call in official desktop.

---

## 6. Endpoint catalog (curated)

The complete extracted method inventory is in Appendix A. The tables below summarize the domains and note request/response details needed for parity.

### 6.1 Account and auth

| Method | Path | Query / body | Notes |
|---|---|---|---|
| GET | `/account/about` | — | top-level account object; official account load; response fields above |
| GET | `/account/experiments` | — | experiment map |
| GET | `/account/experiments/details` | — | experiment details map; app filters allowed keys |
| POST | `/account/settings` | query `childModEnabled`, `userMusicVisibility`, `aiContentReductionEnabled`; no body | returns settings object |
| POST | `/oauth.yandex.ru/device/code` | official **not used** | Blood/Rust device flow only |
| POST | `/oauth.yandex.ru/token` | official **not used** | Blood/Rust device flow only |
| — | Passport `/auth` | `noreturn=1&origin=music_desktop&language=&retpath=` | browser auth |
| — | OAuth `/authorize` | `response_type=token&display=popup&scope=music:content&scope=music:read&scope=music:write&client_id=97fe...&redirect_uri=...&state=...&origin=music_desktop&language=...` | implicit token returned in URL hash |
| GET | `/account/family/invite-info/{inviteId}/` | — | family invite info |
| POST | `/account/family/accept-invite/{inviteId}` | — | accept invite |

### 6.2 Search and history

| Method | Path | Query / body | Notes |
|---|---|---|---|
| GET | `/search/instant/mixed` | `text, type, page, filter, pageSize, nocorrect, onlyCounters, withLikesCount, from, inputType, vocalTypes, releaseYears, epochs, moods, activities, genres, lyricsLanguages, moodScoresFrom, moodScoresTo, activityScoresFrom, activityScoresTo, withBestResults, locations` | type comma-separated; pageSize 36; response top-level `results[]` |
| POST | `/search/feedback` | JSON `{blockType,entityId,timestamp,blockPosition,position,searchRequestId,query,page,clickType,clientNow,absolutePosition,clientSearchContext,searchType}` | `absolutePosition` maps from `absoluteBlockPosition` |
| POST | `/search/suggestions/q2v/feedback` | JSON `{events}` | q2v feedback |
| GET | `/users/{uid}/search-history` | `clientSearchContext,contentType,supportedTypes` | supported types = artist,album,track,playlist,wave,podcast,podcast_episode; top-level array |
| GET | `/users/{uid}/search-history/clear` | — | clear history |
| GET | `/search-playlist/{uid}/{kind}` | `part` | playlist track IDs search |

### 6.3 Tracks, lyrics, availability, filters, credits

| Method | Path | Query / body | Notes |
|---|---|---|---|
| POST | `/tracks` | FormData repeated `trackIds`, `removeDuplicates`, `withProgress`, `withMixData` | returns top-level array |
| GET | `/tracks/v2/tracks/{trackId}` | — | single track |
| PUT | `/tracks/v2/tracks/get-batch` | JSON `{trackIds}` | returns top-level array |
| GET | `/tracks/{trackId}[:{albumId}]/full-info` | optional `if-none-match` header | `{track, similarTracks}`; supports ETag |
| GET | `/tracks/{trackId}/supplement` | — | full description `{description}` |
| GET | `/tracks/{trackId}/credits` | — | credits |
| GET | `/tracks/{trackId}/disclaimer` | — | disclaimer |
| GET | `/tracks/{trackId}/trailer` | — | trailer |
| GET | `/tracks/{trackId}/lyrics` | `sign,timeStamp,format` | top-level lyrics metadata + downloadUrl |
| GET | `/tracks/{trackId}/download-info` | `formatFlags,debug,preview,direct,isAliceRequester,requireMp3Link,canUseStreaming,ts,sign` | storage/download info |
| POST | `/lyric-views` | JSON `{lyricViews:[{id,trackId,majorId,lyricId,externalLyricId,lyricFormat,albumId?,playlistId?}]}` | lyric view analytics |
| POST | `/availability/tracks` | query `trackIds=<comma-list>`; no body | track availability |
| POST | `/filters/tracks` | JSON `{trackIds}` | track filters |
| GET | `/filters/{filterId}` | — | filter name |
| GET | `/disclaimers` | — | disclaimer dictionary |
| GET | `/tags/{id}/playlist-ids` | — | tag playlist ids |
| POST | `/ugc/tracks/{trackId}/change` | JSON `{artist,title}` | edit UGC track |

### 6.4 Albums, artists, clips, concerts, labels

| Method | Path | Query / body | Notes |
|---|---|---|---|
| GET | `/albums/{id}/with-tracks` | `resumeStream,page,pageSize,sort-order,richTracks,withListeningFinished` | top-level album with `volumes`; ETag variant |
| GET | `/albums/{id}/disclaimer` / `/trailer` / `/related-content` / `/similar-entities` / `/external-streaming-links` | — | album extras |
| GET | `/albums` | `album-ids=<comma>` | batch albums |
| GET | `/artists/{id}/info` | — | top-level `{artist, deprecation, donation, stats, brandedButton, covers}` |
| GET | `/artists/{id}/tracks` | `sort-by,sort-order,page,pageSize` | artist tracks |
| GET | `/artists/{id}/track-ids` | `page,pageSize` | top-level array of IDs |
| GET | `/artists/{id}/safe-direct-albums` | `sort-by,sort-order,limit` | `{albums,...}` |
| GET | `/artists/{id}/brief-info` | `popularTracksCount,useClipDataFormat,discographyBlockEnabled,fetchPlaylistLikesCounts` | brief artist |
| GET | `/artists/{id}/about-artist` | — | about artist |
| GET | `/artists/{id}/similar` | — | similar artists |
| GET | `/artists/{id}/discography-albums` | `page,pageSize,sort-by,sort-order` | `{albums,pager}` |
| GET | `/artists/{id}/direct-albums` | same | `{albums,pager}` |
| GET | `/artists/{id}/also-albums` | same | `{albums,pager}` |
| GET | `/artists/{id}/concerts` | `locations` | Resource explicitly unwraps `(await r.json()).result`; request sets `withoutInvocationInfo:false` |
| GET | `/artists/{id}/familiar-you/info` | `withWaveInfo,withCollectionInfo` | familiar info |
| GET | `/artists/{id}/familiar-you` | `waveTracksLimit,collectionTracksLimit,collectionAlbumsLimit,withIds` | familiar tracks |
| GET | `/artists/{id}/disclaimer` / `/trailer` | — | artist extras |
| GET | `/artists/{id}/skeletons/{skeletonId}` | — | artist landing skeleton |
| GET | `/artists/{id}/blocks/artist-clips` | `page,pageSize` | artist clips |
| GET | `/artists/{id}/blocks/artist-donation` | — | artist donation |
| GET | `/artists/{id}/artist-links` | — | artist links |
| GET | `/clips` | `clipIds=<comma>` | clips batch |
| GET | `/clips/{clipId}/credits` / `/disclaimer` | — | clip extras |
| GET | `/concerts/tab-config` | — | concerts tab config |
| GET | `/concerts/feed` | `locations` | concerts feed |
| GET | `/concerts/{id}/info` | — | concert info |
| GET | `/concerts/{id}/skeletons/{skeletonId}` | — | concert skeleton |
| GET | `/concerts/details/{type}/{id}` | `locations` | concert details |
| GET | `/concerts/locations` | — | locations |
| GET | `/labels/{id}` | — | label data |
| GET | `/labels/{id}/albums` | `page,pageSize,sortBy,sortOrder` | label albums |
| GET | `/labels/{id}/artists` | `page,pageSize` | label artists |

### 6.5 Users, playlists, likes, collection

| Method | Path | Query / body | Notes |
|---|---|---|---|
| GET | `/users/{uid}/likes/albums/page` | `rich=true,page,pageSize,sort-by,sort-order,metaType` | top-level `{albums,pager}` |
| GET | `/users/{uid}/likes/artists/page` | `page,pageSize,sort-by,sort-order,withTimestamps` | top-level `{artists,pager}` |
| GET | `/users/{uid}/dislikes/artists` | `sort-by,sort-order` | top-level array |
| GET | `/users/{uid}/dislikes/tracks` | — | top-level `{library:{tracks}}` |
| GET | `/users/{uid}/likes/playlists` | `page,pageSize,sort-by,sort-order,playlistMetaType,withTracks` | resource returns `{likedPlaylists: result, pager}`; request sets `withoutInvocationInfo:false` |
| GET | `/users/{uid}/likes/clips` | `page,pageSize` | liked clips |
| GET | `/users/{uid}/playlists/list/kinds` | `addPlaylistWithLikes` | top-level array of kinds |
| POST | `/users/{uid}/playlists/create` | query `visibility,title,description` | create playlist |
| POST | `/users/{uid}/playlists` | query `kinds,withLikesCount,withTracks` | batch playlists; top-level array |
| GET | `/users/{uid}/playlists/list` | `page,pageSize,sort-by,sort-order,withLikesCount` | top-level array of created playlists |
| GET | `/users/{uid}/playlists/{kind}` | `resumeStream,trackMetaType,page,pageSize,trackPlayCounts,withSimilarsLikesCount,richTracks` | top-level playlist |
| POST | `/users/{uid}/playlists/{kind}/name` | query `value` | rename |
| POST | `/users/{uid}/playlists/{kind}/change-position` | query `from,to` | reorder playlists |
| POST | `/users/{uid}/playlists/{kind}/delete` | — | delete |
| POST | `/users/{uid}/playlists/{kind}/description` | query `value` | description |
| POST | `/users/{uid}/playlists/{kind}/visibility` | query `value` | visibility |
| POST | `/users/{uid}/playlists/{kind}/change-relative` | form `diff,revision` | add/remove/move tracks |
| POST | `/users/{uid}/playlists/{kind}/cover/upload` | multipart form | upload cover |
| GET | `/users/{uid}/playlists/{kind}/trailer` | — | playlist trailer |
| POST | `/users/{uid}/likes/tracks/add` | query `track-id` | response needs `revision` for OK |
| POST | `/users/{uid}/likes/tracks/{entityId}/remove` | — | response needs `revision` |
| POST | `/users/{uid}/dislikes/tracks/add` | query `track-id` | response needs `revision` |
| POST | `/users/{uid}/dislikes/tracks/{entityId}/remove` | — | response needs `revision` |
| POST | `/users/{uid}/likes/artists/add` | query `artist-id` | |
| POST | `/users/{uid}/likes/artists/{id}/remove` | — | |
| POST | `/users/{uid}/dislikes/artists/add` | query `artist-id` | |
| POST | `/users/{uid}/dislikes/artists/{id}/remove` | — | |
| POST | `/users/{uid}/likes/albums/add` | query `album-id` | |
| POST | `/users/{uid}/likes/albums/{id}/remove` | — | |
| POST | `/users/{uid}/likes/playlists/add` | query `owner-uid,kind` | response JSON string `"ok"` |
| POST | `/users/{uid}/likes/playlists/{ownerUid}-{kind}/remove` | — | |
| POST | `/users/{uid}/likes/clips/add` | query `clip-id` | |
| POST | `/users/{uid}/likes/clips/{id}/remove` | — | |
| POST | `/users/{uid}/presaves/add` | query `albumId,likeAfterRelease` | |
| POST | `/users/{uid}/presaves/remove` | query `albumId` | |
| GET | `/users/{uid}/presaves` | `includeReleased,includeUpcoming` | top-level `{upcomingAlbums}` |
| POST | `/collection/sync` | JSON sections `{revision}`/`{allValuesRequired}` | collection sync |
| POST | `/collection/v1/waves/like` | JSON `{waves:[{seeds}]}` | |
| POST | `/collection/v1/waves/unlike` | JSON `{waves:[{seeds}]}` | |
| GET | `/collection/v1/waves` | `filter,size,pageToken` | collection waves |

### 6.6 Home, landing, chart, non-music, kids, metatags

| Method | Path | Query / body | Notes |
|---|---|---|---|
| GET | `/landing/skeleton/{id}` | `showWizard,locations` | top-level `{id,title,blocks}`; ids enum above |
| GET | block source URI (e.g. `/landing/block/...`) | block `source` query (`count`/`countWeb`/`limit`/`fullList`) | no prefix; direct JSON |
| GET | `/landing/block/{blockId}/entities` | `page,pageSize` | block entities |
| GET | `/landing/special-header` | — | special header |
| GET | `/landing/promo/preview` | `promoId` | promo preview |
| GET | `/landing3/chart` | — | top-level `{chart}` |
| GET | `/landing3/metatags` | — | metatags |
| GET | `/chart/podcasts` | — | podcast chart |
| GET | `/chart/podcasts/category/{categoryId}` | — | podcast chart category |
| GET | `/non-music/bookshelf/recently-played` | `page,pageSize` | |
| GET | `/non-music/bookshelf/liked` | `page,pageSize` | |
| GET | `/non-music/editorial/playlist/{categoryId}/` | — | |
| GET | `/non-music/new-episodes` | `page,pageSize` | |
| GET | `/non-music/editorial/album/{id}` | — | |
| GET | `/non-music/category/{categoryId}` | — | |
| GET | `/non-music/category/{id}/albums` | `page,pageSize` | |
| GET | `/landing-blocks/collection/kids/tracks-liked` | `page,pageSize` | |
| GET | `/landing-blocks/collection/kids/playlists-liked` | `page,pageSize` | |
| GET | `/landing-blocks/collection/kids/albums-liked` | `page,pageSize` | |
| GET | `/children-landing/category/{categoryId}` | — | kids skeleton |
| GET | `/children-landing/editorial/playlist/{id}` | — | kids editorial playlist |
| GET | `/children-landing/editorial/album/{id}` | — | kids editorial album |
| GET | `/recap-slides/user` / `/artist/{id}` / `/podcast/{id}` / `/special/{campaignId}` / `/kids` | — | recap slides |
| GET | `/metatags/{id}` | `tracksCount,artistsCount,composersCount,albumsCount,promotionsCount,featuresCount,playlistsCount,concertsCount,tracksSortBy,albumsSortBy,withLikesCount` | |
| GET | `/metatags/{id}/albums` | `period,sortBy,offset,limit` | |
| GET | `/metatags/{id}/artists` | `period,sortBy,offset,limit,tracksPerArtist` | |
| GET | `/metatags/{id}/playlists` | `sortBy,offset,limit,withLikesCount` | |

### 6.7 Rotor, wave, pins, personal/top

| Method | Path | Query / body | Notes |
|---|---|---|---|
| GET | `/rotor/station/{stationId}/info` | — | station info |
| POST | `/rotor/session/new` | JSON `{seeds,queue,includeTracksInResponse,trackToStartFrom,clientRemoteType,incognito,child,allowExplicit,aliceExperiments,djData,useIchwill,includeWaveModel,interactive,sessions}` | top-level session response |
| POST | `/rotor/session/{radioSessionId}/clone` | JSON same fields minus seeds | clone session |
| POST | `/rotor/session/{radioSessionId}/tracks` | JSON `{queue,aliceExperiments,djData,useIchwill,feedbacks,sessions}` | next tracks |
| POST | `/rotor/session/{radioSessionId}/feedback/` | JSON `{event,batchId,from}` | single feedback |
| POST | `/rotor/session/{radioSessionId}/feedbacks/` | JSON `{feedbacks:[{event,batchId,from}]}` | batch feedback |
| POST | `/rotor/sessions/feedbacks/` | JSON `{sessions:[{sessionId,seeds,feedbacks}]}` | multi-session feedback |
| GET | `/rotor/wave/last` | — | last wave |
| GET | `/rotor/wave/settings` | `seeds` | top-level settings |
| POST | `/rotor/wave/last/reset` | — | reset last wave |
| GET | `/rotor/station/{stationId}/stream` | — | generative stream info |
| POST | `/rotor/station/{stationId}/feedback` | query `streamId`; JSON `{type,timestamp}` | station feedback |
| POST | `/rotor/combined/session/landing` | JSON `{supportedTypes,child,allowExplicit}` | combined landing |
| POST | `/rotor/combined/session/new` | JSON `{supportedTypes,child,allowExplicit,queue}` | combined session |
| POST | `/rotor/combined/session/{sessionid}/next` | JSON `{queue}` | combined next |
| GET | `/rotor/stations/dashboard` | `limit` | dashboard (official uses this, not `/rotor/stations/list`) |
| GET | `/pins` | — | pins collection |
| PUT/DELETE | `/pin/album` | JSON `{id}` | DELETE sends JSON body too |
| PUT/DELETE | `/pin/playlist` | JSON `{uid,kind}` | |
| PUT/DELETE | `/pin/artist` | JSON `{id}` | |
| PUT/DELETE | `/pin/wave` | JSON `{seeds}` | |
| GET | `/personal/top/artists/month` | — | top artists |
| GET | `/top/{category}` | `genre,period,page,pageSize,popularTracksPerArtist,chartRegion` | top by genre |

### 6.8 Wave rooms and shares

| Method | Path | Query / body | Notes |
|---|---|---|---|
| POST | `/wave/rooms` | — | create room |
| GET | `/wave/rooms` | — | list rooms |
| GET | `/wave/rooms/{roomId}` | — | room |
| PUT | `/wave/rooms/resolve` | JSON `{seeds}` | resolve room |
| PUT | `/wave/rooms/{roomId}` | JSON `{name}` | edit room |
| PUT | `/wave/rooms/{roomId}/enter` | — | enter |
| PUT | `/wave/rooms/{roomId}/exit` | — | exit |
| PUT | `/wave/v1/waves/get-batch` | JSON `{waves}` | waves batch |
| PUT | `/wave/v1/shares` | JSON `{seeds}` | create share |
| GET | `/wave/v1/shares/{shareId}` | path encoded | share |

### 6.9 Progress, plays, telemetry, ads, promo, misc

| Method | Path | Query / body | Notes |
|---|---|---|---|
| POST | `/streams/progress/sync` | JSON `{lastSyncTimestamp,trackStreams}` | progress sync |
| POST | `/streams/progress/mark-album-finished` | query `albumId` | |
| POST | `/streams/progress/mark-album-unfinished` | query `albumId` | |
| POST | `/streams/progress/mark-finished` | query `trackId` | |
| POST | `/streams/progress/mark-unfinished` | query `trackId` | |
| POST | `/streams/progress/save-current` | query `trackId,positionSec,trackLengthSec,finished,timestamp` | |
| POST | `/plays` | query `clientNow`; JSON `{plays}` | play reports |
| POST | `/lyric-views` | JSON `{lyricViews}` | lyric views |
| POST | `/log` | body raw payload; `urlParams` query; no API headers | player telemetry |
| POST | `/perf` | JSON payload; `urlParams` query; no API headers | player perf |
| POST | `/ads/save-ads` | query `from,trackId,type` | ad feedback |
| GET | `/after-track` | `from,types,nextTrackId,prevTrackId,contextItem` | after-track ads/next |
| GET | `/promo/block/banners` | `deduplicateNewReleases,impId` | promo banners |
| GET | `/promo/albums/{albumId}` | `campaignId` | promo album |
| GET | `/promo/albums/{albumId}/cpa-id` | — | promo CPA id |
| POST | `/promo/feedback` | JSON `{reaction,yclid,campaignId,trackId}` | promo feedback |
| GET | `/disclaimers` | — | disclaimers |
| GET | `/lumen` | `hash` | lumen |
| GET | `/proxy/plus-red-alert/v1/alerts` | `service,client,platform,countryId,language` | red alert |
| GET | `/music-history` | `fullModelsCount` | music history |
| POST | `/music-history/items` | JSON `{items}` | music history items |
| GET | `/feed/promotions/{promoId}` | `checkContent` | feed promo |
| GET | `/feed/wizard2-new/get-genres` | — | wizard feed genres |
| POST | `/feed/wizard2-new/get-artists-by-genre` | JSON body | wizard artists |
| POST | `/feed/wizard2-new/finish` | JSON body | wizard finish |
| GET | `/infinite-feed` | `batchNumber,landingType,supportedBlocks=generic` | infinite feed |
| POST | `/wizard3/initial-artists` | JSON `{genre,matrixHeight,matrixWidth,wizardType}` | wizard3 |
| POST | `/wizard3/similar-artists` | JSON `{genre,currentArtists,wizardType}` | |
| POST | `/wizard3/similar-artists-by-tap` | JSON `{genre,selectedArtist,currentArtists,wizardType}` | |
| POST | `/wizard3/like` | JSON `{selectedArtist}` | |
| POST | `/wizard3/unlike` | JSON `{selectedArtist}` | |
| GET | `/wizard3/is-need-to-pass` | — | |
| GET | `/wizard3/finish` | — | |
| PUT | `/wizard3/close` | — | |
| POST | `/wheel/new` | JSON `{context,feedbacks}` | wheel |
| POST | `/wheel/feedbacks` | JSON `{feedbacks}` | wheel feedback |
| GET | `/dynamic-pages/main-page-communication` | — | dynamic pages |
| POST | `/dynamic-pages/trigger/polling` | JSON `{anchorIds}` | |
| GET | `/dynamic-pages/trigger/polling/{anchorId}` | — | |
| POST | `/dynamic-pages/trigger/shown` | JSON `{anchorIds,screenId}` | |
| POST | `/dynamic-pages/trigger/action` | JSON `{anchorIds,screenId,actionId}` | |
| POST | `/dynamic-pages/v2/trigger/polling` | JSON `{anchorIds}` | |
| POST | `/dynamic-pages/v2/trigger/shown` | JSON `{anchorIds,feedbackToken}` | |
| POST | `/dynamic-pages/v2/trigger/action` | JSON `{anchorIds,actionId,feedbackToken}` | |
| POST | `/loader/upload-url` | query `uid,playlist-id,visibility,path` | upload URL |
| GET | `/donation/albums/{albumId}` | — | album donation info |
| POST | `/words/cards` | query `locations` | words cards |
| POST | `/words/big-cards` | — | words |
| PUT | `/words/cards/feedback` | — | words feedback |

---

## 7. Ynison WebSocket protocol

[REA `ev_64f900e80727a5eefe353519af0cd534130a3427f05dd0a7542ce5269c1436dd` for `9622`/`761`; `ev_476949ca850828c7909b10d0a897368f786626e87e954f101be47b3632085a0c` for `3025` shadow connector; `ev_f7d648ea1e87fc1ab01fe946cd1b5f4aef29bbf9df3b3aa72cf3d6a86ad511fb` for Ynison config.]

Official desktop uses Ynison for playback state/device sync (`9622` module `52735`, `2499`, `3025` shadow connector).

### 7.1 Connection

- Redirector: `wss://ynison.music.yandex.ru/redirector.YnisonRedirectService/GetRedirectToYnison` (config `ynisonConnectionConfig`; protocol `wss://`, path from config).
- Redirector subprotocols: `["Bearer", "v2", encodeURIComponent(JSON.stringify(headers))]`.
- Redirector headers object (`9622` modules `27092`, `30706`, `5226`):
  - `Ynison-Device-Id`: device id from Ynison device config (`YnisonDeviceId` storage key; generated if absent)
  - `Ynison-Device-Info`: `JSON.stringify({app_name:"Desktop", app_version: runtimeVersion, type: 1})` (`WEB_DESKTOP` maps to type `1`)
  - `Ynison-Session-Id`: random session id (module `37761` generates 19-digit-ish id; also `getSessionId`)
  - `authorization`: `OAuth <token>` when token present
  - `X-Yandex-Music-Multi-Auth-User-Id`: passport UID when present
- Redirector responds with `{host, session_id, redirect_ticket, ...}` or `{error:{...}}`. On success the app closes redirector socket and connects hub:
  - Main connector URL: `wss://{host}/ynison_state.YnisonStateService/PutYnisonState` (`hubConnectioPath`); shadow connector (created in `3025` with `isShadow:true`) overrides this with `hubV2ConnectionPath`: `wss://{host}/ynison_state.v2.YnisonStateService/PutYnisonState`.
  - Hub headers: `Ynison-Device-Id`, `Ynison-Redirect-Ticket` (from redirector `redirect_ticket`), `Ynison-Session-Id` (from redirector `session_id`), `Ynison-Device-Info`, optional `authorization`, optional `X-Yandex-Music-Multi-Auth-User-Id`.
  - Hub subprotocols: `["Bearer", "v2", encodeURIComponent(JSON.stringify(headers))]`.
- Reconnect config: `reconnectTimeout: 2000` ms, `reconnectAttempts: 2`, `historyLimit: 100`; redirector errors `grpc_code:16` + `http_code:401` stop reconnect; `extra_headers.ynisonGoAwayForSeconds` can override timeout. Close reason `[CLIENT-REASON] ` is used for client-initiated closes.

### 7.2 Messages

- Messages are JSON with `request` and `rid` (random id from module `54020.A` / `37761`); `request` includes `player_action_timestamp_ms` and `activity_interception_type` (`DO_NOT_INTERCEPT_BY_DEFAULT`, etc.).
- Commands/messages (`9622` module `b` / state controller):
  - `update_full_state`
  - `update_active_device`
  - `update_playing_status`
  - `update_player_state`
  - `update_player_queue_inject`
  - `update_session_params`
  - `update_volume_info`
  - `connect_command`
  - `player_state_command`
  - `session_params_command`
  - `active_device_command`
  - plus server state: `full_state`, `device_states_update`, `active_device_update`, `player_state_update`, `volume_info_update`, etc.
- Device config includes `{info:{app_name:"Desktop", app_version, title:"Music Desktop App", device_id, type:WEB_DESKTOP}, volumeGranularity:20, defaultVolume}`.
- State includes `player_state` (`state.playing_status {duration_ms, paused, playback_speed, progress_ms}`, `queue`, `options.repeat_mode`, `fallback_meta`), `devices`, `active_device_id`, version `{action_timestamp_ms, revision}`; shadow connector uses `hubV2ConnectionPath` and `isShadow:true`.
- Ynison device id is persisted in local/session storage under `YnisonDeviceId` (`15253` key; `3025` uses `storage.get/set`).

---

## 8. Telemetry, logging, ads, and auxiliary network behavior

### 8.1 Telemetry and logging

[REA `ev_f7d648ea1e87fc1ab01fe946cd1b5f4aef29bbf9df3b3aa72cf3d6a86ad511fb` for telemetry config; `ev_2f756b3094095e3d10fb3e430ee9f4ce07de833f4858cb7c044b870e7d6a5ae0` for Electron error booster; `ev_ffcc03a64e68fea10b714f93da49210cdad34758caed4c3e2c5664e3cdfca371` for plays/progress resources.]

- **OTLP** (`3760` `techMetrics`; `3025` module `90692`): `https://telemetry.music.yandex.net/telemetry/frontend`, timeout 10 s, default export interval 60 s; header `X-Yandex-Music-Client` from `85230._` (client string). Uses OpenTelemetry SDK (OTLP JSON/HTTP).
- **Player telemetry** (`3594` module `57574`; `3760` `player.telemetry`):
  - base URL `https://log.strm.yandex.ru` (test `https://log-test.strm.yandex.net`);
  - `POST /log` with raw payload body (`t.payload`) and `urlParams` query, `withoutHeaders:true` (no API headers; excludes `x-request-id`, `x-retry-count`, `x-retpath-y`);
  - `POST /perf` with JSON payload and `urlParams` query, same no-headers behavior;
  - config: `service:"WebMusic"`, `from:"ya-music"`, `playerTypeForVsid:"MWE"`, `rumUrl:"https://yandex.ru/clck/click"`, `perfLogUrl:"https://strm.yandex.ru/perf"`.
- **RUM / ErrorBooster**:
  - RUM settings in `30282`: `rumId:"ru.music.frontend.desktop"`, `project:"music.frontend.desktop"`, `service:"frontend-desktop"`, `platform:"desktop"`, `page: window.location.pathname`, `heroElement:"body"`, `version: APP_VERSION`, `environment:"production"`.
  - ErrorBooster config in `30282` and `index.js:30`: `project:"music.frontend.desktop"`, `clickUrl:"https://yandex.ru/clck/click"`, `clickErrorCounter:"690.2354"`; `index.js:201-205` sets `Content-Type: text/plain;charset=UTF-8` and `Accept-Encoding: deflate, gzip, br`; `index.js:250-260` `SERVICE_CONFIG` `{project, version, platform:"desktop"}`.
  - ErrorBooster URL format (`index.js:210-248`): `/path=<counter>/vars=<comma key=value...>/cts=<ms>/*`; `vars` include `-region`, `-yandexid`, `-loggedin`, `-project`, `-env`, `-platform`, `-version`, `-page`, `-msg`, `-level`, `-stack`, `-sourceMethod`, `-source`, `-additional`.
- **Metrika**: `3760` CSP includes `mc.yandex.<tld>`, plus hosts; module `12862` initializes `{counterId: 0x65cd571}` (plus Google/Facebook/TikTok pixels with other ids).
- **Captcha**: JSON response `{type:"captcha", captcha:{"captcha-page": "..."}}` redirects window; see `22` module `eK`.

### 8.2 Ads, promo, after-track

- `POST /ads/save-ads?from=&trackId=&type=` (`3594` module `34378`); `type:"ad"` in after-track ad flow.
- `GET /after-track?from=&types=&nextTrackId=&prevTrackId=&contextItem=` (`3594` afterTrackResource); response includes `ad` with `afterPlay`/`afterSkip` decisions and ad payload.
- `GET /promo/block/banners?deduplicateNewReleases=&impId=`, `GET /promo/albums/{albumId}?campaignId=`, `GET /promo/albums/{albumId}/cpa-id`, `POST /promo/feedback` JSON `{reaction,yclid,campaignId,trackId}` (`3594` module `86076`/promo resource).
- `GET /proxy/plus-red-alert/v1/alerts?service=&client=&platform=&countryId=&language=` (`3594` module `59233`); red alert UI.
- `GET /lumen?hash=` (`3594` lumen resource); `GET /runtime-config.music.yandex.net/v1/apps/music/properties/outage-notice` (`3025` `getOutageNotice`, `withoutHeaders:true`, `credentials:"omit"`).
- Reachability probe: `GET https://api.browser.yandex.ru/generate_204` (`3760` `networkReachability`).

### 8.3 Paywall / acquisition / payment

- `5452` module contains Plus acquisition toolkit with base URL templates:
  - Yandex: `https://api.acquisition-gwe.plus{env}.{sld}.{tld}/api/{version}/offers{composite}` with `sld:"yandex", tld:"net"`;
  - Yango: `https://egw.acquisition.play{env}.{sld}.{tld}/api/{version}/offers{composite}` with `sld:"yangosaft", tld:"net"`.
- Payment widget script host: `payment-widget.plus{env}.{eTLD}/payment-manager.js` (or `payment-widget-smarttv...` for smarttv) from `5452`.
- `5452` also contains Plus offer/payment analytics (`plus_payment_analytic` scheme) and payment sessions (`plusPaymentSession`, `plusGiftPaymentSession`).

---

## 9. Comparison with Blood and Rust, with concrete fixes

### 9.1 Current client identity/header status

| Item | Official 5.133.2 | Blood current | Rust current |
|---|---|---|---|
| Desktop client value | `YandexMusicDesktopAppMacOS/5.133.2` on macOS | `net.blood:9` = macOS/5.133.2 (already updated) | `src/api.rs:270` = `YandexMusicDesktopAppWindows/5.95.0` (stale) |
| Signing key | darwin `uz0zSpaYCLmgk6C7YLdo5F` | `net.blood:10` = darwin key (already updated) | `src/api.rs:269` = win32 key (stale) |
| Client header | `x-yandex-music-client` | `net.blood` sends `x-yandex-music-client` (updated) | `Yandex-Music-Client` |
| User-Agent | not set to client string | removed `-A` (updated) | `.user_agent(DESKTOP_CLIENT)` (`api.rs:1248`) |
| Device header | `x-yandex-music-device` | missing | missing |
| `x-yandex-music-without-invocation-info` | `1` by default | added in `curl_run`/`curl_json` | missing |
| `x-request-id` / `x-retry-count` | UUID / retry count | missing | missing |
| `accept-language` | current UI language | hardcoded `ru` | optional language header (only if set) |
| `x-yandex-music-multi-auth-user-id` | passport UID when present | missing | missing |
| Rotor `X-Yandex-Music-Content-Type` / `AI-Content-Rate` | `adult/child` / `reduced` | missing | missing |

Concrete fixes:

1. Rust: make client identity and signing key platform-aware; default macOS `YandexMusicDesktopAppMacOS/5.133.2` + `uz0zSpaYCLmgk6C7YLdo5F`; Windows `...Windows/5.133.2` + win32 key; Linux `...Linux/5.133.2` + linux key. Remove `.user_agent(DESKTOP_CLIENT)` or use a normal Electron-like UA; keep `x-yandex-music-client`.
2. Add device header generator matching `index.js` `deviceInfo` serialization (`manufacturer=; model=; uuid=...; os=...; os_version=; device_id=...; clid=0`).
3. Add `x-yandex-music-without-invocation-info: 1` by default, `x-request-id` UUID, `x-retry-count` on retry, optional multi-auth UID, and rotor content/AI headers.
4. Update Blood `curl_run`/`curl_json` similarly (already partially patched): add device, request id, retry count, language from settings, and rotor headers; do not use `-A DESKTOP_CLIENT`.

### 9.2 File-info and playback fixes

Current problems:

- `blood/app/net.blood:71-93`:
  - codecs: `mp3,aac-mp4,aac` / `flac,flac-mp4,mp3` (missing `he-aac`, `aac`, `he-aac-mp4`, `flac-mp4` etc.);
  - transport hardcoded `raw`; official desktop playback uses `encraw`;
  - quality modes only nq/lossless/lq, no `hq`, `preview`, `smart_preview`;
  - endpoint old `/get-file-info`; official may use `/resources/v2/file-info` behind `WebNextResourcesFileInfo`;
  - no batch, no `fromPromoLanding`, no raw fallback based on returned codec, no `downloadInfo.key`/transport handling.
- `src/api.rs:710-731`, `2890-2925`:
  - same old codec/quality/transport choices and old `/get-file-info`;
  - reads `result.downloadInfo` (wrong);
  - no batch/new endpoint, no encraw key/decryption, no raw fallback.
- `blood/app/model.blood:624-627`: after `payload()`, reads `downloadInfo`; works for old top-level `{downloadInfo}`, fails for new raw download-info object; does not expose `key`/`transport`; `StreamInfo` has only `url/quality/codec/bitrate`.
- Official response/fields: old `/get-file-info` top-level `downloadInfo`; new `/resources/v2/file-info` raw download-info; batch `{downloadInfos}` / `{fileInfos}` with `trackId`; fields `urls[]`, `codec`, `bitrate`, `quality`, `transport`, `key`.

Concrete fixes:

- Implement `get_file_info` with:
  - `ts = floor(now_sec)`;
  - `quality` mapping from product quality (`HIGH_QUALITY→lossless`, `BALANCED→nq`, `EFFICIENT→lq`, `PREVIEW→preview`, smart preview special);
  - playback codecs full list `flac,aac,he-aac,mp3,flac-mp4,aac-mp4,he-aac-mp4` (and download codecs `flac,aac,he-aac,mp3` if implementing offline);
  - transport `encraw` by default; `raw` for generative/Safari fallback;
  - message `ts + trackId + quality + codecs.join("") + transports.join("")`;
  - HMAC-SHA256 with platform secret; standard base64 with trailing `=` stripped (exactly official `.slice(0,-1)` semantics; all-padding trim is acceptable for SHA-256);
  - query `ts`, `trackId`, `quality`, `codecs`, `transports`, `sign`, optional `fromPromoLanding`.
- Parse both envelopes: if root has `downloadInfo`, use it; if root has `fileInfo` (new resource wrapper) use it; if root itself has `urls`/`codec`/`quality` (new raw object) use root; if `downloadInfos`/`fileInfos` batch use those arrays.
- Extend `StreamInfo` with `transport`, `key`, `urls`, maybe `trackId`; handle `"error" in downloadInfo`; pick `urls[0]`.
- Implement fallback: if returned `transport == "encraw"` and `codec` not in `["flac-mp4","aac-mp4","he-aac-mp4"]`, retry with `transports=["raw"]`.
- Implement encraw decryption for offline playback/download: AES-CTR key = hex decode `key`, counter = big-endian 128-bit `loadedBytes / 16`, length 128 bits; fetch ranges `Range: bytes=<start>-<end>`; chunk 1 MiB; cover size 1000; max concurrent 5.
- Update Blood `parse_stream_info` to accept raw new object and expose `key`/`transport`; Rust `stream_info` to parse top-level `downloadInfo` (or raw new object), not `result.downloadInfo`.

### 9.3 Account and auth fixes

Current problems:

- Blood `net.blood:257` calls `/account/status`; official uses `/account/about`.
- Blood `model.blood:306-327` still requires an `account` key (after `payload()`); official `/account/about` returns fields at top level (no `account`).
- Rust `src/api.rs:1449-1518` calls `/account/status`, expects `result.account`, plus `result.plus.hasPlus`/`result.permissions.values`; calls `login.yandex.ru/info` for avatar (`src/api.rs:1432-1447`), official uses `avatarId` + `avatars.mds.yandex.net/get-yapic/{id}/islands-middle`.
- No `/account/settings`, `/account/experiments`, `/account/experiments/details` in Blood/Rust.
- Both use device OAuth flow instead of official Passport + implicit OAuth.

Concrete fixes:

- Switch account load to `GET /account/about`; parse top-level `{uid, login, avatarId, hasPlus, publicId, publicName, isChild, userSessionRegionIso, geoRegionIso, serviceAvailable, options[]}`. Store `uid` as `ymUid`.
- Build avatar URL from `avatarId`: `https://avatars.mds.yandex.net/get-yapic/${avatarId}/islands-middle` (1x), `islands-retina-middle` (2x); remove `login.yandex.ru/info` call from parity path (can remain optional fallback).
- Add `GET /account/settings` load and `POST /account/settings` update with query params `childModEnabled`, `userMusicVisibility`, `aiContentReductionEnabled`; parse `wizardIsPassed`, `userCollectionHue`, `isChildModeEnabled`/`childModEnabled`, `userMusicVisibility`, `aiContentReductionEnabled`.
- Add experiments endpoints; filter experiment map to app-supported names as official does.
- For parity, implement official OAuth+Passport flow: Passport authorization URL + implicit OAuth `client_id=97fe03033fa34407ac9bcf91d5afed5b`, scopes `music:content music:read music:write`, `state` validation, token stored under `oauth` with expiry; require Passport `yandex_login` cookie (or equivalent browser login state) before using token. Device flow can remain as a fallback but is not the official desktop behavior.

### 9.4 Search fixes

Current problems:

- Blood `net.blood:269` uses `/search?text=...&nocorrect=False&type=all&page=0&playlist-in-best=True`; `model.blood:337-370` expects legacy `result.tracks.results` etc.
- Rust `src/api.rs:1535-1605` uses `/search`; `search_suggestions` calls `/search/suggest` (`src/api.rs:1590-1605`), which official does not use.

Concrete fixes:

- Implement `GET /search/instant/mixed` with params:
  `text`, `type` (comma-joined), `page`, `pageSize=36`, `withLikesCount=true`, optional `filter`, `withBestResults=true` for TOP, `locations`, `onlyCounters`, `from`, `inputType`, `vocalTypes`, `releaseYears`, `epochs`, `moods`, `activities`, `genres`, `lyricsLanguages`, `moodScoresFrom/To`, `activityScoresFrom/To`.
- Type list default: `album,artist,playlist,track,ugc_track,wave,podcast,podcast_episode,clip,concert`; remove `ugc_track` for TOP, remove `clip`/`concert`/`wave` per UI/experiment as official.
- Parse top-level `results[]` with `type` discriminator and `album|artist|playlist|track|wave|podcast|podcast_episode|clip|concert` payloads; parse `misspellResult`, `bestResults`, `q2vResults`, `filters`, `perPage`, `lastPage`, `searchRequestId`.
- Add search history `GET /users/{uid}/search-history?supportedTypes=artist,album,track,playlist,wave,podcast,podcast_episode` and clear endpoint; parse top-level array.
- Add `POST /search/feedback` and `POST /search/suggestions/q2v/feedback`; remove reliance on `/search/suggest`.

### 9.5 Tracks/albums/artists fixes

Current problems:

- Blood `net.blood:281-282` sends `track-ids=<query>&with-positions=True` URL-encoded; official `POST /tracks` uses multipart FormData with repeated `trackIds`, `removeDuplicates`, `withProgress`, `withMixData`.
- Blood `net.blood:289-290` calls `/artists/{id}` bare and `/artists/{id}/tracks?page=0&page-size=50`; official uses `/artists/{id}/info` and `/artists/{id}/tracks` with `sort-by`, `sort-order`, `page`, `pageSize` (camelCase `pageSize`, not `page-size`).
- Blood `JOB_ALBUM` calls `/albums/{id}/with-tracks` without official query params; official sends `resumeStream`, `page`, `pageSize`, `sort-order`, `richTracks`, `withListeningFinished`.
- Rust `src/api.rs:1526`, `1607-1640` uses `/tracks/{id}` and form `/tracks` with `track-ids`/`with-positions`; `1647-1662` reads `result` for album; `1664-1700` calls `/artists/{id}` and reads `result.artist`; `1710-1720` calls `/tracks/{id}/similar` (not in official chunks).
- Rust `1959-1975` calls `/concerts/{id}/blocks/place` and `/artists/{id}/blocks/artist-concerts`, neither present in official 5.133.2 resources.

Concrete fixes:

- Implement tracks v2/FormData:
  - `POST /tracks` multipart FormData with repeated `trackIds` and boolean/string fields `removeDuplicates`, `withProgress`, `withMixData`; parse top-level array.
  - `GET /tracks/v2/tracks/{id}`; `PUT /tracks/v2/tracks/get-batch` JSON `{trackIds}`; parse top-level array.
  - `GET /tracks/{id}[:albumId]/full-info` with optional `if-none-match`; parse `{track, similarTracks}`.
  - Add `supplement`, `credits`, `disclaimer`, `trailer`, `download-info` endpoints.
- Albums: call `/albums/{id}/with-tracks` with official query params; parse top-level album (`volumes`, `labels`, `description`, `duplicates`, `deprecation`), not `result` wrapper.
- Artists: call `/artists/{id}/info`; parse top-level `{artist, deprecation, donation, stats, brandedButton, covers}`; call `/artists/{id}/tracks` with `sort-by`, `sort-order`, `page`, `pageSize`; add `/track-ids`, `/safe-direct-albums`, `/brief-info`, `/about-artist`, `/similar`, `/discography-albums`, `/direct-albums`, `/also-albums`, `/concerts?locations=`, `/familiar-you/info`, `/familiar-you`, `/disclaimer`, `/trailer`, `/skeletons/{id}`, `/blocks/artist-clips`, `/blocks/artist-donation`, `/artist-links`.
- Remove/replace nonexistent endpoints: `/artists/{id}` bare, `/artists/{id}/blocks/artist-concerts`, `/concerts/{id}/blocks/place`, `/tracks/{id}/similar`, `/landing/skeleton/main/tabs`, `/landing3` root, `/landing3/podcasts`, `/rotor/stations/list`, `/change` playlist move. Use official replacements (`/artists/{id}/info`, `/artists/{id}/concerts?locations=`, `/concerts/{id}/info`/skeletons/details, `/search/instant/mixed`, `/landing/skeleton/{id}` + block sources, `/chart/podcasts`, `/rotor/stations/dashboard`, `/change-relative`).

### 9.6 Playlists, likes, collection fixes

Current problems:

- Blood `net.blood:271-286` reads likes via `/users/{uid}/likes/tracks?if-modified-since-revision=0`, then `/tracks` form; likes albums/artists via legacy `/likes/albums?rich=True` and `/likes/artists?rich=True`; playlist via `/users/{uid}/playlists/{kind}` (missing query); no collection sync.
- Blood `net.blood:304-330`:
  - like: `/users/{uid}/likes/tracks/add-multiple` form `track-ids`;
  - unlike: `/users/{uid}/likes/tracks/remove` form `track-ids`;
  - dislike: `/dislikes/tracks/add?track-id=` (matches);
  - undislike: `/dislikes/tracks/remove` form `track-ids` (official uses `/{entityId}/remove`).
- Rust `src/api.rs:2448-2510`, `2610-2890` uses legacy list endpoints and form mutations; playlist like uses `add-multiple`/`remove` with `playlist-ids`; move uses `/change`; no collection sync.
- Response envelopes: official `/users/{uid}/playlists/list` is top-level array; `/users/{uid}/playlists/{kind}` and `/playlist/{uuid}` top-level playlist; `/users/{uid}/likes/albums/page` and `/likes/artists/page` top-level `{albums|artists,pager}`; `/users/{uid}/likes/playlists` top-level `{result,pager}`; `/users/{uid}/dislikes/tracks` top-level `{library:{tracks}}`; `/users/{uid}/dislikes/artists` top-level array; `/users/{uid}/presaves` top-level `{upcomingAlbums}`.

Concrete fixes:

- Add `POST /collection/sync` with sections `{revision}` / `{allValuesRequired:true}`; parse `values` sections and `info.revision`; use for liked tracks/albums/artists/clips/waves/playlists; keep `likedPlaylists:{}` all-values behavior.
- Replace mutation endpoints with query-param/`/{entityId}/remove` official forms:
  - like/unlike track `POST /users/{uid}/likes/tracks/add?track-id=<id>` and `POST /users/{uid}/likes/tracks/{entityId}/remove`;
  - dislike/undislike `POST /users/{uid}/dislikes/tracks/add?track-id=<id>` and `POST /users/{uid}/dislikes/tracks/{entityId}/remove`;
  - same pattern for artists/albums/clips; playlists `add?owner-uid=&kind=` and `/{ownerUid}-{kind}/remove`;
  - presaves `add?albumId=&likeAfterRelease=` and `remove?albumId=`.
- Update parsers for top-level arrays/objects; for `getLikedPlaylists`, raw response has `result` + `pager`, so resource returns `{likedPlaylists: result, pager}`.
- Playlist CRUD:
  - create/rename/description/visibility use query params (`title`, `description`, `visibility`, `value`);
  - delete is `POST /delete`;
  - reorder playlists `POST /change-position?from=&to=`;
  - add/remove/move tracks `POST /change-relative` with URL-encoded `diff` + `revision`; parse `{revision, available}` and handle HTTP 412 (`PRECONDITION_FAILED`) as reload;
  - cover upload multipart form field `image`;
  - playlist trailer endpoint.
- Search history endpoints and `/users/{uid}/presaves` included.

### 9.7 Home/landing fixes

Current problems:

- Blood `net.blood:258-268` calls legacy `/landing3?blocks=personalplaylists,new-releases,new-playlists&eitherUserId=...` and `/landing3/chart`.
- Blood `model.blood:383-432` parses legacy `result.blocks` and `result.chart`; current `payload()` helps top-level but home still expects old block types (`personalplaylists`, `new-releases`, `new-playlists`) and `entities` fields.
- Rust `src/api.rs:1983-2158` tries `/landing/skeleton/main`, then `/landing/skeleton/main/tabs` (not official), and falls back to `/landing3`; `2152` chart expects `result.chart`; `2169` `/landing3/podcasts` not official; `2210` mixes uses `/landing/block/mixes?fullList=true` (official via block source `fullList`), `2320` non_music skeleton.
- Official skeleton response is top-level `{id,title,blocks}`; tabs are inside a skeleton block (`data.selectedTabIndex`, `data.source`, `data.tabs[]`); blocks have `source` URIs and `type`.

Concrete fixes:

- Implement `GET /landing/skeleton/{id}?showWizard=&locations=`; parse top-level `{id,title,blocks}`; identify tabs block (`tabs` with `data.tabs`, `selectedTabIndex`, `source`) and upper blocks; parse block types and source fields.
- Remove `/landing/skeleton/main/tabs` and `/landing3` root; use skeleton ids `main` / `main_nologin` / `web_main` etc. as appropriate.
- Load each block via `GET prefixUrl + source.uri` with source extra params and `countWeb` appended as `count` (or `limit` for `CHART_TRACKS`); `withoutPrefixUrl: true`, no result unwrap. Support `fullList` for mixes.
- Parse `/landing3/chart` top-level `{chart}`; use `/chart/podcasts` + `/chart/podcasts/category/{id}` instead of `/landing3/podcasts`.
- Add non-music/kids/landing3 metatags/landing block entities/special header/promo preview endpoints as in Appendix A.
- Keep `non_music` skeleton and block source handling; Rust's `.get("result").unwrap_or(&payload)` pattern is harmless but should accept top-level canonical shape.

### 9.8 Rotor/Wave fixes

Current problems:

- Blood `net.blood:383-399`:
  - `session/new` body only `{seeds,queue,includeTracksInResponse}`; official adds `includeWaveModel:true`, `interactive:true`, `allowExplicit`, `sessions`, optional `aiContentReductionEnabled`, and session headers;
  - `session/{id}/tracks` body only `{queue}`; official adds `feedbacks`, `sessions`, `aliceExperiments`, `djData`, `useIchwill`, `aiContentReductionEnabled`;
  - no session feedback endpoints, wave settings, wave last/reset, station info/stream/feedback, combined sessions, wave rooms, pins.
- Blood `model.blood:570-585` now supports top-level session via `payload()`, but `JOB_WAVE_START`/`MORE` request bodies are incomplete and no feedback; `parse_rotor_tracks` expects `sequence` with `track` wrapper (good).
- Rust `src/api.rs:3160-3370`:
  - `wave_settings` reads `json.result` (official top-level);
  - `rotor_stations` calls `/rotor/stations/list` (official uses `/rotor/stations/dashboard`);
  - `wave_session_new` body only `{seeds,queue,includeTracksInResponse}`;
  - `wave_session_tracks` body only `{queue}`;
  - `parse_wave_batch` expects `result` wrapper (`json.get("result")`), official response top-level;
  - feedback wrapper shape: Rust sends `{event,batchId}`; official `sessionFeedback` resource sends `{event,batchId,from}` (and event may include `from` for radioStarted); missing `from` field.

Concrete fixes:

- Implement full official rotor session request bodies and headers; parse top-level `{radioSessionId,batchId,sequence,wave,terminated}`; `sequence` entries have `track` object.
- Add `session/clone`, `session/feedbacks`, `sessions/feedbacks`, `wave/last`, `wave/settings`, `wave/last/reset`, `station/{id}/info`, `station/{id}/stream`, `station/{id}/feedback?streamId=`, combined session endpoints, `stations/dashboard?limit=`.
- `wave/settings`: parse top-level `settingRestrictions` (`diversity`, `moodEnergy`, `language` with `name`/`possibleValues[{value,name,serializedSeed,imageUrl,unspecified}]`) and `blocks` type `contexts` items (`name`, `id:{type,tag}`, `specialContextImage`, etc.).
- Feedback: send `{event,batchId,from}`; event fields per type (timestamp ISO; trackId `realId:albumId` if album; `totalPlayedSeconds`, `trackLengthSeconds`; `from` for radioStarted); batch endpoints accept arrays.
- Remove `/rotor/stations/list`; use `/rotor/stations/dashboard`.
- Add pins/wave rooms endpoints (see Appendix A).

### 9.9 Missing progress/plays/lyric views/telemetry

Blood has no jobs/parsers for `/streams/progress/*`, `/plays`, `/lyric-views`, `/search/feedback`, `/search/suggestions/q2v/feedback`, `/log`, `/perf`, `/ads/save-ads`, `/after-track`, `/promo/*`, `/pins`, `/account/settings`, `/account/experiments*`, Ynison. Rust has partial progress sync and wave feedback but no `/plays`, lyric views, search feedback, pins, Ynison, etc.

Concrete additions:

- Progress: `POST /streams/progress/sync` JSON as above; mark/save-current endpoints; only for `rememberPosition` tracks; 30 s timer + finish; `Math.floor` positions/durations.
- Plays: `POST /plays?clientNow=<ISO>` JSON `{plays:[...]}`; implement play lifecycle and fields (playId, timestamp, albumId, context, contextItem, trackId/generativeStreamId, totalPlayedSeconds, endPositionSeconds, trackLengthSeconds, addTracksToPlayerTime, fromCache, isRestored, audioAuto, audioOutputName, audioOutputType, changeReason, seek, pause, startTimestamp, maxPlayerStage, isRepeated, smartPreview, radioSessionId, batchId, isFromAutoflow, isFromPumpkin, playlistId, utm fields, fade fields); partial at >= 30.1 s / every 30 s; persist and retry.
- Lyric views: `POST /lyric-views` JSON `{lyricViews:[...]}` after lyrics load; fields as above; `lyricFormat` `TEXT`/`LRC`.
- Player telemetry: prefixless `POST /log` raw body + query, `POST /perf` JSON + query; no API headers; base `https://log.strm.yandex.ru` / `https://strm.yandex.ru/perf`.
- OTLP: `https://telemetry.music.yandex.net/telemetry/frontend` with `X-Yandex-Music-Client` header; RUM/ErrorBooster as above.
- Ynison: implement WebSocket redirector/hub with subprotocols, headers, session/device info, reconnect policy, state/commands.
- Ads/promo/after-track/outage/reachability/pins/wave rooms as listed in Appendix A.

### 9.10 Image/cover URL fixes

Current problems:

- Blood `model.blood:704-708`: only replaces `%%` with raw `size` string; no nearest bucket, no `orig`, no retina `m{n}x{n}`.
- Rust `src/api.rs:821-827`: same simple `replace("%%", size)`, no nearest bucket/retina/orig; avatar uses `login.yandex.ru/info` + `avatars.yandex.net/.../islands-200`.
- Official `lU` uses sizes `[30,50,80,100,200,300,400,600,800,1000]`, default 100, nearest numeric size; `orig` stays `orig`; retina prefixes `m`; prepends `https://` and strips duplicate scheme.

Concrete fix: implement exact `image_url(uri, size, retina)` and avatar URL builder; use `islands-middle`/`islands-retina-middle` with `avatars.mds.yandex.net`; remove `login.yandex.ru/info` dependency from parity path.

---

## 10. Evidence notes and caveats

- The official desktop app is a web app in Electron; some endpoints are behind experiments (`WebNextResourcesFileInfo`, `WebNextNewTrackModelInPlayer`, `WebNextNewTrackModelOnAlbumPage`, `WebNextSearchConcerts`, `WebNextChildContentRestrictions`, etc.). The report records the code paths present in 5.133.2; feature flags can change which path is taken.
- Several endpoint response envelopes are inferred directly from official resource methods and their callers: resources call `.json()` and callers access top-level fields (`s.blocks`, `b.volumes`, `a.playlistUuid`, `e.fileInfo`, `r.values`, etc.). This is stronger evidence than old API documentation, but runtime experiments may still return legacy wrappers for some legacy endpoints. The parsers should therefore accept both top-level and `result` wrappers where practical.
- REA analysis bundles were generated with `detail: summary`; the evidence IDs above identify the retained analysis records. The chunks are minified; module IDs are the stable references inside each bundle.
- No Blood/Rust source files were edited by this report. Current working tree already contains partial Blood updates (macOS client/key/header, `payload()` unwrapping helper); the gap table reflects the state at report time and should be rechecked if Blood is further edited.

---

## Appendix A — Complete extracted resource method inventory (248 methods)

The following table is generated from the minified chunks. `Path` shows the literal/template used in the resource; `Query` and `JSON body` are extracted request keys; `Raw body/headers` shows special body/header expressions. Where a method uses a variable body (`json:r`) the literal body is described in the curated sections above or in `selected_methods.txt`/`methods_full.json` in the analysis workspace.

| File | Method | HTTP | Path | Query | JSON body | Raw body/headers |
|---|---|---|---|---|---|---|
| 3594.50d160ad0c40e957 | getTopArtists | GET | `"personal/top/artists/month"` |  |  |  |
| 3594.50d160ad0c40e957 | uploadFile | POST | `t.url` |  |  | body:t.formData,excludeHeaders:["x-request-id","x-retry-count"] |
| 3594.50d160ad0c40e957 | reportForPromo | GET | `t` |  |  |  |
| 3594.50d160ad0c40e957 | getLyricsText | GET | `t` |  |  |  |
| 3594.50d160ad0c40e957 | sendViews | POST | `"lyric-views"` |  | (var) r |  |
| 3594.50d160ad0c40e957 | getStorageData | GET | ``tracks/${t.trackId}/download-info`` | formatFlags, debug, preview, direct, isAliceRequester, requireMp3Link, canUseStreaming, ts, sign |  |  |
| 3594.50d160ad0c40e957 | getTracksMeta | POST | `"tracks"` |  |  | body:function(t){let e=new FormData;return Object.getOwnPropertyNames(t).forEach(r=>{let s=t[r];("number"==typeof s\|\|"string"==typeof s\|\|"boolean"==typeof s)&&e.append(r,String(s)),Array.isArray(s)&&s.forEach(t=>{("number"==typeof t\|\|"string"==typeof t)&&e.app |
| 3594.50d160ad0c40e957 | getTrack | GET | ``tracks/v2/tracks/${t.trackId}`` |  |  |  |
| 3594.50d160ad0c40e957 | getTracksBatch | PUT | `"tracks/v2/tracks/get-batch"` |  | trackIds |  |
| 3594.50d160ad0c40e957 | getFullInfoTrack | GET | ``tracks/${r}/full-info`` |  |  |  |
| 3594.50d160ad0c40e957 | getFullInfoTrackWithEtag | GET | ``tracks/${r}/full-info`` |  |  |  |
| 3594.50d160ad0c40e957 | getFullDescriptionTrack | GET | ``tracks/${t.trackId}/supplement`` |  |  |  |
| 3594.50d160ad0c40e957 | getCredits | GET | ``tracks/${t.trackId}/credits`` |  |  |  |
| 3594.50d160ad0c40e957 | getDisclaimer | GET | ``tracks/${t.trackId}/disclaimer`` |  |  |  |
| 3594.50d160ad0c40e957 | getTrailer | GET | ``tracks/${t.trackId}/trailer`` |  |  |  |
| 3594.50d160ad0c40e957 | getLyrics | GET | ``tracks/${t.trackId}/lyrics`` | sign, timeStamp, format |  |  |
| 3594.50d160ad0c40e957 | pinAlbum | PUT | `"pin/album"` |  | (var) r |  |
| 3594.50d160ad0c40e957 | unpinAlbum | DELETE | `"pin/album"` |  | (var) r |  |
| 3594.50d160ad0c40e957 | pinPlaylist | PUT | `"pin/playlist"` |  | (var) r |  |
| 3594.50d160ad0c40e957 | unpinPlaylist | DELETE | `"pin/playlist"` |  | (var) r |  |
| 3594.50d160ad0c40e957 | pinArtist | PUT | `"pin/artist"` |  | (var) r |  |
| 3594.50d160ad0c40e957 | unpinArtist | DELETE | `"pin/artist"` |  | (var) r |  |
| 3594.50d160ad0c40e957 | pinWave | PUT | `"pin/wave"` |  | (var) r |  |
| 3594.50d160ad0c40e957 | unpinWave | DELETE | `"pin/wave"` |  | (var) r |  |
| 3594.50d160ad0c40e957 | getDisclaimers | GET | `"disclaimers"` |  |  |  |
| 3594.50d160ad0c40e957 | getShelfRecentlyPlayed | GET | `"non-music/bookshelf/recently-played"` | page, pageSize |  |  |
| 3594.50d160ad0c40e957 | getShelfLiked | GET | `"non-music/bookshelf/liked"` | page, pageSize |  |  |
| 3594.50d160ad0c40e957 | getPlaylists | GET | ``non-music/editorial/playlist/${t.categoryId}/`` |  |  |  |
| 3594.50d160ad0c40e957 | getNewEpisodes | GET | `"non-music/new-episodes"` |  |  |  |
| 3594.50d160ad0c40e957 | getEditorialAlbums | GET | ``non-music/editorial/album/${t.id}`` |  |  |  |
| 3594.50d160ad0c40e957 | getCategory | GET | ``non-music/category/${t.categoryId}`` |  |  |  |
| 3594.50d160ad0c40e957 | getCategoryAlbums | GET | ``non-music/category/${t.id}/albums`` |  |  |  |
| 3594.50d160ad0c40e957 | getClip | GET | `"clips"` | clipIds |  |  |
| 3594.50d160ad0c40e957 | getCredits | GET | ``clips/${t.clipId}/credits`` |  |  |  |
| 3594.50d160ad0c40e957 | getDisclaimer | GET | ``clips/${t.clipId}/disclaimer`` |  |  |  |
| 3594.50d160ad0c40e957 | getAllIds | GET | `"library/all-ids"` |  |  |  |
| 3594.50d160ad0c40e957 | getBlockBanners | GET | `"promo/block/banners"` | deduplicateNewReleases, impId |  |  |
| 3594.50d160ad0c40e957 | getPromoAlbumInfo | GET | ``promo/albums/${t.albumId}`` | campaignId |  |  |
| 3594.50d160ad0c40e957 | getAlbumCpaId | GET | ``promo/albums/${t.albumId}/cpa-id`` |  |  |  |
| 3594.50d160ad0c40e957 | sendFeedback | POST | `"promo/feedback"` |  | reaction, yclid, campaignId, trackId |  |
| 3594.50d160ad0c40e957 | changeTrack | POST | ``ugc/tracks/${t.trackId}/change`` |  | artist, title |  |
| 3594.50d160ad0c40e957 | getAfterTrack | GET | `"after-track"` | from, types, nextTrackId, prevTrackId |  |  |
| 3594.50d160ad0c40e957 | getMetatags | GET | `"landing3/metatags"` |  |  |  |
| 3594.50d160ad0c40e957 | getChart | GET | `"landing3/chart"` |  |  |  |
| 3594.50d160ad0c40e957 | getPins | GET | `"pins"` |  |  |  |
| 3594.50d160ad0c40e957 | saveAds | POST | `"ads/save-ads"` | from, trackId, type |  |  |
| 3594.50d160ad0c40e957 | getStationInfo | GET | ``rotor/station/${t.stationId}/info`` |  |  |  |
| 3594.50d160ad0c40e957 | sessionNew | POST | `"rotor/session/new"` |  | (var) i | createSessionRequestHeaders(t) |
| 3594.50d160ad0c40e957 | sessionClone | POST | ``rotor/session/${t.radioSessionId}/clone`` |  | (var) i | createSessionRequestHeaders(t) |
| 3594.50d160ad0c40e957 | sessionTracks | POST | ``rotor/session/${t.radioSessionId}/tracks`` |  | (var) r | createSessionRequestHeaders(t) |
| 3594.50d160ad0c40e957 | sessionFeedback | POST | ``rotor/session/${t.radioSessionId}/feedback/`` |  | (var) r |  |
| 3594.50d160ad0c40e957 | sessionFeedbacks | POST | ``rotor/session/${t.radioSessionId}/feedbacks/`` |  | (var) r |  |
| 3594.50d160ad0c40e957 | sessionsFeedbacks | POST | `"rotor/sessions/feedbacks/"` |  | sessions |  |
| 3594.50d160ad0c40e957 | waveLast | GET | `"rotor/wave/last"` |  |  |  |
| 3594.50d160ad0c40e957 | waveSettings | GET | `"rotor/wave/settings"` | seeds |  |  |
| 3594.50d160ad0c40e957 | waveLastReset | POST | `"rotor/wave/last/reset"` |  |  |  |
| 3594.50d160ad0c40e957 | getGenerativeInfo | GET | ``rotor/station/${t.stationId}/stream`` |  |  |  |
| 3594.50d160ad0c40e957 | stationFeedback | POST | ``rotor/station/${t.stationId}/feedback`` | streamId | type, timestamp |  |
| 3594.50d160ad0c40e957 | combinedLanding | POST | `"rotor/combined/session/landing"` |  | supportedTypes, child, allowExplicit |  |
| 3594.50d160ad0c40e957 | combinedSessionNew | POST | `"rotor/combined/session/new"` |  | supportedTypes, child, allowExplicit, queue |  |
| 3594.50d160ad0c40e957 | combinedSessionNext | POST | ``rotor/combined/session/${t.sessionid}/next`` |  | queue |  |
| 3594.50d160ad0c40e957 | stationsDashboard | GET | `"rotor/stations/dashboard"` | limit |  |  |
| 3594.50d160ad0c40e957 | getAvailabilityTracks | POST | `"availability/tracks"` | trackIds |  |  |
| 3594.50d160ad0c40e957 | getPlaylistIds | GET | ``tags/${t.id}/playlist-ids`` |  |  |  |
| 3594.50d160ad0c40e957 | getArtistTracks | GET | ``artists/${t.artistId}/tracks`` | sort-by, sort-order, page, pageSize |  |  |
| 3594.50d160ad0c40e957 | getArtistTrackIds | GET | ``artists/${t.artistId}/track-ids`` | page, pageSize |  |  |
| 3594.50d160ad0c40e957 | getSafeDirectAlbums | GET | ``artists/${t.artistId}/safe-direct-albums`` | sort-by, sort-order, limit |  |  |
| 3594.50d160ad0c40e957 | getBriefInfo | GET | ``artists/${t.artistId}/brief-info`` | popularTracksCount, useClipDataFormat, discographyBlockEnabled, fetchPlaylistLikesCounts |  |  |
| 3594.50d160ad0c40e957 | getAboutArtist | GET | ``artists/${t.artistId}/about-artist`` |  |  |  |
| 3594.50d160ad0c40e957 | getSimilarArtists | GET | ``artists/${t.artistId}/similar`` |  |  |  |
| 3594.50d160ad0c40e957 | getDiscographyAlbums | GET | ``artists/${t.artistId}/discography-albums`` | page, pageSize, sort-by, sort-order |  |  |
| 3594.50d160ad0c40e957 | getDirectAlbums | GET | ``artists/${t.artistId}/direct-albums`` | page, pageSize, sort-by, sort-order |  |  |
| 3594.50d160ad0c40e957 | getAlsoAlbums | GET | ``artists/${t.artistId}/also-albums`` | page, pageSize, sort-by, sort-order |  |  |
| 3594.50d160ad0c40e957 | getConcerts | GET | ``artists/${t.artistId}/concerts`` | locations |  |  |
| 3594.50d160ad0c40e957 | getFamiliarYouInfo | GET | ``artists/${t.artistId}/familiar-you/info`` | withWaveInfo, withCollectionInfo |  |  |
| 3594.50d160ad0c40e957 | getFamiliarYou | GET | ``artists/${t.artistId}/familiar-you`` | waveTracksLimit, collectionTracksLimit, collectionAlbumsLimit, withIds |  |  |
| 3594.50d160ad0c40e957 | getDisclaimer | GET | ``artists/${t.artistId}/disclaimer`` |  |  |  |
| 3594.50d160ad0c40e957 | getTrailer | GET | ``artists/${t.artistId}/trailer`` |  |  |  |
| 3594.50d160ad0c40e957 | getInfo | GET | ``artists/${t.artistId}/info`` |  |  |  |
| 3594.50d160ad0c40e957 | getSkeleton | GET | ``artists/${t.artistId}/skeletons/${t.skeletonId}`` |  |  |  |
| 3594.50d160ad0c40e957 | getClips | GET | ``artists/${t.artistId}/blocks/artist-clips`` | page, pageSize |  |  |
| 3594.50d160ad0c40e957 | getDonation | GET | ``artists/${t.artistId}/blocks/artist-donation`` |  |  |  |
| 3594.50d160ad0c40e957 | getArtistLinks | GET | ``artists/${t.artistId}/artist-links`` |  |  |  |
| 3594.50d160ad0c40e957 | sync | POST | `"collection/sync"` |  | likedAlbums, likedArtists, likedClips, likedTracks, likedWaves, presavedAlbums, ownPlaylists, likedPlaylists |  |
| 3594.50d160ad0c40e957 | likeWaves | POST | `"collection/v1/waves/like"` |  | waves |  |
| 3594.50d160ad0c40e957 | unlikeWaves | POST | `"collection/v1/waves/unlike"` |  | waves |  |
| 3594.50d160ad0c40e957 | getWaves | GET | `"collection/v1/waves"` | filter, size, pageToken |  |  |
| 3594.50d160ad0c40e957 | wheelNew | POST | `"wheel/new"` |  | (var) r |  |
| 3594.50d160ad0c40e957 | feedbacks | POST | `"wheel/feedbacks"` |  | (var) r |  |
| 3594.50d160ad0c40e957 | getAlbumWithRichTracks | GET | ``albums/${t.albumId}/with-tracks`` | resumeStream, page, pageSize, sort-order, richTracks, withListeningFinished |  |  |
| 3594.50d160ad0c40e957 | getAlbumWithTracksIds | GET | ``albums/${t.albumId}/with-tracks`` | resumeStream, page, pageSize, sort-order, richTracks, withListeningFinished |  |  |
| 3594.50d160ad0c40e957 | getAlbumWithTracksIdsWithEtag | GET | ``albums/${t.albumId}/with-tracks`` | resumeStream, page, pageSize, sort-order, richTracks, withListeningFinished |  |  |
| 3594.50d160ad0c40e957 | getDisclaimer | GET | ``albums/${t.albumId}/disclaimer`` |  |  |  |
| 3594.50d160ad0c40e957 | getTrailer | GET | ``albums/${t.albumId}/trailer`` |  |  |  |
| 3594.50d160ad0c40e957 | getRelatedContent | GET | ``albums/${t.albumId}/related-content`` |  |  |  |
| 3594.50d160ad0c40e957 | getAlbums | GET | `"albums"` | albumIds |  |  |
| 3594.50d160ad0c40e957 | getSimilarEntities | GET | ``albums/${t.albumId}/similar-entities`` |  |  |  |
| 3594.50d160ad0c40e957 | getExternalStreamingLinks | GET | ``albums/${t.albumId}/external-streaming-links`` |  |  |  |
| 3594.50d160ad0c40e957 | cards | POST | `"words/cards"` | locations | locations |  |
| 3594.50d160ad0c40e957 | bigCards | POST | `"words/big-cards"` |  | (var) r |  |
| 3594.50d160ad0c40e957 | cardsFeedback | PUT | `"words/cards/feedback"` |  | (var) r |  |
| 3594.50d160ad0c40e957 | getCollectionKidsTracksLiked | GET | `"landing-blocks/collection/kids/tracks-liked"` | page, pageSize |  |  |
| 3594.50d160ad0c40e957 | getCollectionKidsPlaylistsLiked | GET | `"landing-blocks/collection/kids/playlists-liked"` | page, pageSize |  |  |
| 3594.50d160ad0c40e957 | getCollectionKidsAlbumsLiked | GET | `"landing-blocks/collection/kids/albums-liked"` | page, pageSize |  |  |
| 3594.50d160ad0c40e957 | getTracksFilters | POST | `"filters/tracks"` |  | (var) r |  |
| 3594.50d160ad0c40e957 | getFilterName | GET | ``filters/${t.filterId}`` |  |  |  |
| 3594.50d160ad0c40e957 | getInstantMixedSearch | GET | `"search/instant/mixed"` | text, type, page, filter, pageSize, nocorrect, onlyCounters, withLikesCount, from, inputType, vocalTypes, releaseYears, epochs, moods, activities, genres, lyricsLanguages, moodScoresFrom, moodScoresTo, activityScoresFrom, activityScoresTo, withBestResults, locations |  |  |
| 3594.50d160ad0c40e957 | sendFeedback | POST | `"search/feedback"` |  | (var) r |  |
| 3594.50d160ad0c40e957 | sendQ2vSuggestionsFeedback | POST | `"search/suggestions/q2v/feedback"` |  | (var) r |  |
| 3594.50d160ad0c40e957 | log | POST | `"log"` | withoutHeaders |  | body:t.payload,excludeHeaders:["x-request-id","x-retry-count","x-retpath-y"],searchParams:(0,i.P)(t.urlParams)},{withoutHeaders:!0}))} |
| 3594.50d160ad0c40e957 | perfLog | POST | `"perf"` | withoutHeaders | (var) t |  |
| 3594.50d160ad0c40e957 | getAlbumDonations | GET | ``donation/albums/${t.albumId}`` |  |  |  |
| 3594.50d160ad0c40e957 | sendMetrics | POST | `""` |  |  | body:a,retry:this.config.retryPolicyConfig?{config:this.config.retryPolicyConfig}:void 0})} |
| 3594.50d160ad0c40e957 | getRedAlerts | GET | `"proxy/plus-red-alert/v1/alerts"` | service, client, platform, countryId, language |  |  |
| 3594.50d160ad0c40e957 | getTopByGenre | GET | ``top/${t.category}`` | genre, period, page, pageSize, popularTracksPerArtist, chartRegion |  |  |
| 3594.50d160ad0c40e957 | getLikedAlbums | GET | ``users/${t.userId}/likes/albums/page`` | rich, page, pageSize, sort-by, sort-order, metaType |  |  |
| 3594.50d160ad0c40e957 | getLikedArtists | GET | ``users/${t.userId}/likes/artists/page`` | page, pageSize, sort-by, sort-order, withTimestamps |  |  |
| 3594.50d160ad0c40e957 | getDislikedArtists | GET | ``users/${t.userId}/dislikes/artists`` | sort-by, sort-order |  |  |
| 3594.50d160ad0c40e957 | getLikedPlaylists | GET | ``users/${t.userId}/likes/playlists`` | page, pageSize, sort-by, sort-order, playlistMetaType, withTracks |  |  |
| 3594.50d160ad0c40e957 | getPlaylistsKinds | GET | ``users/${t.userId}/playlists/list/kinds`` | addPlaylistWithLikes |  |  |
| 3594.50d160ad0c40e957 | createPlaylist | POST | ``users/${t.userId}/playlists/create`` | visibility, title, description |  |  |
| 3594.50d160ad0c40e957 | getPlaylistsByKinds | POST | ``users/${t.userId}/playlists`` | kinds, withLikesCount, withTracks |  |  |
| 3594.50d160ad0c40e957 | getCreatedPlaylists | GET | ``users/${t.userId}/playlists/list`` | page, pageSize, sort-by, sort-order, withLikesCount |  |  |
| 3594.50d160ad0c40e957 | getPlaylistWithRichTracks | GET | ``users/${t.userId}/playlists/${t.playlistKind}`` | resumeStream, trackMetaType, page, pageSize, trackPlayCounts, withSimilarsLikesCount, richTracks |  |  |
| 3594.50d160ad0c40e957 | changePlaylistTitle | POST | ``users/${t.userId}/playlists/${t.playlistKind}/name`` | value |  |  |
| 3594.50d160ad0c40e957 | changePlaylistPosition | POST | ``users/${t.userId}/playlists/${t.playlistKind}/change-position`` | from, to |  |  |
| 3594.50d160ad0c40e957 | deletePlaylist | POST | ``users/${t.userId}/playlists/${t.playlistKind}/delete`` |  |  |  |
| 3594.50d160ad0c40e957 | changePlaylistDescription | POST | ``users/${t.userId}/playlists/${t.playlistKind}/description`` | value |  |  |
| 3594.50d160ad0c40e957 | getPlaylistWithTracksIds | GET | ``users/${t.userId}/playlists/${t.playlistKind}`` | resumeStream, trackMetaType, page, pageSize, trackPlayCounts, withSimilarsLikesCount, richTracks |  |  |
| 3594.50d160ad0c40e957 | likeTrack | POST | ``users/${t.userId}/likes/tracks/add`` | track-id |  |  |
| 3594.50d160ad0c40e957 | unlikeTrack | POST | ``users/${t.userId}/likes/tracks/${t.entityId}/remove`` |  |  |  |
| 3594.50d160ad0c40e957 | getDislikedTracks | GET | ``users/${t.userId}/dislikes/tracks`` |  |  |  |
| 3594.50d160ad0c40e957 | dislikeTrack | POST | ``users/${t.userId}/dislikes/tracks/add`` | track-id |  |  |
| 3594.50d160ad0c40e957 | undislikeTrack | POST | ``users/${t.userId}/dislikes/tracks/${t.entityId}/remove`` |  |  |  |
| 3594.50d160ad0c40e957 | likeArtist | POST | ``users/${t.userId}/likes/artists/add`` | artist-id |  |  |
| 3594.50d160ad0c40e957 | unlikeArtist | POST | ``users/${t.userId}/likes/artists/${t.entityId}/remove`` |  |  |  |
| 3594.50d160ad0c40e957 | dislikeArtist | POST | ``users/${t.userId}/dislikes/artists/add`` | artist-id |  |  |
| 3594.50d160ad0c40e957 | undislikeArtist | POST | ``users/${t.userId}/dislikes/artists/${t.entityId}/remove`` |  |  |  |
| 3594.50d160ad0c40e957 | likeAlbum | POST | ``users/${t.userId}/likes/albums/add`` | album-id |  |  |
| 3594.50d160ad0c40e957 | unlikeAlbum | POST | ``users/${t.userId}/likes/albums/${t.entityId}/remove`` |  |  |  |
| 3594.50d160ad0c40e957 | likePlaylist | POST | ``users/${t.userId}/likes/playlists/add`` | owner-uid, kind |  |  |
| 3594.50d160ad0c40e957 | unlikePlaylist | POST | ``users/${t.userId}/likes/playlists/${t.ownerId}-${t.kindId}/remove`` |  |  |  |
| 3594.50d160ad0c40e957 | getLikedClips | GET | ``users/${t.userId}/likes/clips`` | page, pageSize |  |  |
| 3594.50d160ad0c40e957 | likeClip | POST | ``users/${t.userId}/likes/clips/add`` | clip-id |  |  |
| 3594.50d160ad0c40e957 | unlikeClip | POST | ``users/${t.userId}/likes/clips/${t.entityId}/remove`` |  |  |  |
| 3594.50d160ad0c40e957 | presaveAlbum | POST | ``users/${t.userId}/presaves/add`` | albumId, likeAfterRelease |  |  |
| 3594.50d160ad0c40e957 | removePresaveAlbum | POST | ``users/${t.userId}/presaves/remove`` | albumId |  |  |
| 3594.50d160ad0c40e957 | getPresaves | GET | ``users/${t.userId}/presaves`` | includeReleased, includeUpcoming |  |  |
| 3594.50d160ad0c40e957 | getSearchHistory | GET | ``users/${t.userId}/search-history`` | clientSearchContext, contentType, supportedTypes |  |  |
| 3594.50d160ad0c40e957 | clearSearchHistory | GET | ``users/${t.userId}/search-history/clear`` |  |  |  |
| 3594.50d160ad0c40e957 | changePlaylistRelative | POST | ``users/${t.userId}/playlists/${t.playlistKind}/change-relative`` |  |  | body:(0,n.P)({diff:t.diff,revision:t.revision}) |
| 3594.50d160ad0c40e957 | uploadPlaylistCover | POST | ``users/${t.userId}/playlists/${t.playlistKind}/cover/upload`` |  |  | body:t.formData |
| 3594.50d160ad0c40e957 | getPlaylistTrailer | GET | ``users/${t.userId}/playlists/${t.playlistKind}/trailer`` |  |  |  |
| 3594.50d160ad0c40e957 | togglePlaylistVisibility | POST | ``users/${t.userId}/playlists/${t.playlistKind}/visibility`` | value |  |  |
| 3594.50d160ad0c40e957 | progressSync | POST | `"streams/progress/sync"` |  | lastSyncTimestamp, trackStreams |  |
| 3594.50d160ad0c40e957 | markAlbumFinished | POST | `"streams/progress/mark-album-finished"` | albumId |  |  |
| 3594.50d160ad0c40e957 | markAlbumUnfinished | POST | `"streams/progress/mark-album-unfinished"` | albumId |  |  |
| 3594.50d160ad0c40e957 | markFinished | POST | `"streams/progress/mark-finished"` | trackId |  |  |
| 3594.50d160ad0c40e957 | markUnfinished | POST | `"streams/progress/mark-unfinished"` | trackId |  |  |
| 3594.50d160ad0c40e957 | progressSaveCurrent | POST | `"streams/progress/save-current"` | trackId, positionSec, trackLengthSec, finished, timestamp |  |  |
| 3594.50d160ad0c40e957 | getPlaylist | GET | ``playlist/${t.playlistUuid}`` | resumeStream, richTracks, trackPlayCounts, withSimilarsLikesCount, page, pageSize |  |  |
| 3594.50d160ad0c40e957 | getSimilarEntities | GET | ``playlist/${t.playlistUuid}/similar-entities`` |  |  |  |
| 3594.50d160ad0c40e957 | getUserSlides | GET | `"recap-slides/user"` |  |  |  |
| 3594.50d160ad0c40e957 | getArtistSlides | GET | ``recap-slides/artist/${t.artistId}`` |  |  |  |
| 3594.50d160ad0c40e957 | getPodcastSlides | GET | ``recap-slides/podcast/${t.podcastId}`` |  |  |  |
| 3594.50d160ad0c40e957 | getSpecialSlides | GET | ``recap-slides/special/${t.campaignId}`` |  |  |  |
| 3594.50d160ad0c40e957 | getKidsSlides | GET | `"recap-slides/kids"` |  |  |  |
| 3594.50d160ad0c40e957 | getTabConfig | GET | `"concerts/tab-config"` |  |  |  |
| 3594.50d160ad0c40e957 | getFeed | GET | `"concerts/feed"` | locations |  |  |
| 3594.50d160ad0c40e957 | getInfo | GET | ``concerts/${t.concertId}/info`` |  |  |  |
| 3594.50d160ad0c40e957 | getSkeleton | GET | ``concerts/${t.concertId}/skeletons/${t.skeletonId}`` |  |  |  |
| 3594.50d160ad0c40e957 | getConcertsDetails | GET | ``concerts/details/${t.type}/${t.id}`` | locations |  |  |
| 3594.50d160ad0c40e957 | getLocations | GET | `"concerts/locations"` |  |  |  |
| 3594.50d160ad0c40e957 | getLumen | GET | `"lumen"` | hash |  |  |
| 3594.50d160ad0c40e957 | createRoom | POST | `"wave/rooms"` |  |  |  |
| 3594.50d160ad0c40e957 | getRooms | GET | `"wave/rooms"` |  |  |  |
| 3594.50d160ad0c40e957 | getRoomById | GET | ``wave/rooms/${t.roomId}`` |  |  |  |
| 3594.50d160ad0c40e957 | resolveRoomBySeeds | PUT | `"wave/rooms/resolve"` |  | seeds |  |
| 3594.50d160ad0c40e957 | editRoom | PUT | ``wave/rooms/${t.roomId}`` |  | (var) r |  |
| 3594.50d160ad0c40e957 | enterRoom | PUT | ``wave/rooms/${t.roomId}/enter`` |  |  |  |
| 3594.50d160ad0c40e957 | exitRoom | PUT | ``wave/rooms/${t.roomId}/exit`` |  |  |  |
| 3594.50d160ad0c40e957 | getWavesBatch | PUT | `"wave/v1/waves/get-batch"` |  | waves |  |
| 3594.50d160ad0c40e957 | createShare | PUT | `"wave/v1/shares"` |  | seeds |  |
| 3594.50d160ad0c40e957 | getShare | GET | ``wave/v1/shares/${encodeURIComponent(t.shareId)}`` |  |  |  |
| 3594.50d160ad0c40e957 | getPlaylists | GET | `"playlists"` | resumeStream, page, pageSize, playlistIds |  |  |
| 3594.50d160ad0c40e957 | getPlaylistPersonal | GET | ``playlists/personal/${t.playlistId}`` |  |  |  |
| 3594.50d160ad0c40e957 | getChartPodcasts | GET | `"chart/podcasts"` |  |  |  |
| 3594.50d160ad0c40e957 | getChartPodcastsCategory | GET | ``chart/podcasts/category/${t.categoryId}`` |  |  |  |
| 3594.50d160ad0c40e957 | getPromotionsById | GET | ``feed/promotions/${t.promoId}`` | checkContent |  |  |
| 3594.50d160ad0c40e957 | getWizardGenres | GET | `"feed/wizard2-new/get-genres"` |  |  |  |
| 3594.50d160ad0c40e957 | getWizardArtistsByGenre | POST | `"feed/wizard2-new/get-artists-by-genre"` |  | (var) r |  |
| 3594.50d160ad0c40e957 | finishWizard | POST | `"feed/wizard2-new/finish"` |  | (var) r |  |
| 3594.50d160ad0c40e957 | infiniteFeed | GET | `"infinite-feed"` | batchNumber, landingType, supportedBlocks |  |  |
| 3594.50d160ad0c40e957 | getMetatagById | GET | ``metatags/${t.id}`` | tracksCount, artistsCount, composersCount, albumsCount, promotionsCount, featuresCount, playlistsCount, concertsCount, tracksSortBy, albumsSortBy, withLikesCount |  |  |
| 3594.50d160ad0c40e957 | getMetatagAlbums | GET | ``metatags/${t.id}/albums`` | period, sortBy, offset, limit |  |  |
| 3594.50d160ad0c40e957 | getMetatagArtists | GET | ``metatags/${t.id}/artists`` | period, sortBy, offset, limit, tracksPerArtist |  |  |
| 3594.50d160ad0c40e957 | getMetatagPlaylists | GET | ``metatags/${t.id}/playlists`` | sortBy, offset, limit, withLikesCount |  |  |
| 3594.50d160ad0c40e957 | ping | ? | `String(e)` |  |  |  |
| 3594.50d160ad0c40e957 | getMainPageCommunication | GET | `"dynamic-pages/main-page-communication"` |  |  |  |
| 3594.50d160ad0c40e957 | getTriggers | POST | `"dynamic-pages/trigger/polling"` |  | anchorIds |  |
| 3594.50d160ad0c40e957 | getTrigger | GET | ``dynamic-pages/trigger/polling/${t.anchorId}`` |  |  |  |
| 3594.50d160ad0c40e957 | shown | POST | `"dynamic-pages/trigger/shown"` |  | anchorIds, screenId |  |
| 3594.50d160ad0c40e957 | action | POST | `"dynamic-pages/trigger/action"` |  | anchorIds, screenId, actionId |  |
| 3594.50d160ad0c40e957 | getTriggersV2 | POST | `"dynamic-pages/v2/trigger/polling"` |  | anchorIds |  |
| 3594.50d160ad0c40e957 | shownV2 | POST | `"dynamic-pages/v2/trigger/shown"` |  | anchorIds, feedbackToken |  |
| 3594.50d160ad0c40e957 | actionV2 | POST | `"dynamic-pages/v2/trigger/action"` |  | anchorIds, actionId, feedbackToken |  |
| 3594.50d160ad0c40e957 | getUploadUrl | POST | `"loader/upload-url"` | uid, playlist-id, visibility, path |  |  |
| 3594.50d160ad0c40e957 | getData | GET | ``labels/${t.labelId}`` |  |  |  |
| 3594.50d160ad0c40e957 | getAlbums | GET | ``labels/${t.labelId}/albums`` | page, pageSize, sortBy, sortOrder |  |  |
| 3594.50d160ad0c40e957 | getArtists | GET | ``labels/${t.labelId}/artists`` | page, pageSize |  |  |
| 3594.50d160ad0c40e957 | getMusicHistory | GET | `"music-history"` | fullModelsCount |  |  |
| 3594.50d160ad0c40e957 | getMusicHistoryItems | POST | `"music-history/items"` |  | items |  |
| 3594.50d160ad0c40e957 | getInitialArtists | POST | `"wizard3/initial-artists"` |  | (var) r |  |
| 3594.50d160ad0c40e957 | getSimilarArtists | POST | `"wizard3/similar-artists"` |  | (var) r |  |
| 3594.50d160ad0c40e957 | getSimilarArtistsByTap | POST | `"wizard3/similar-artists-by-tap"` |  | (var) r |  |
| 3594.50d160ad0c40e957 | likeArtist | POST | `"wizard3/like"` |  | (var) r |  |
| 3594.50d160ad0c40e957 | unlikeArtist | POST | `"wizard3/unlike"` |  | (var) r |  |
| 3594.50d160ad0c40e957 | isNeedToPass | GET | `"wizard3/is-need-to-pass"` |  |  |  |
| 3594.50d160ad0c40e957 | finish | GET | `"wizard3/finish"` |  |  |  |
| 3594.50d160ad0c40e957 | close | PUT | `"wizard3/close"` |  |  |  |
| 3594.50d160ad0c40e957 | getInviteInfo | GET | ``account/family/invite-info/${t.inviteId}/`` |  |  |  |
| 3594.50d160ad0c40e957 | acceptInvite | POST | ``account/family/accept-invite/${t.inviteId}`` |  |  |  |
| 3594.50d160ad0c40e957 | getSkeleton | GET | ``children-landing/category/${t.categoryId}`` |  |  |  |
| 3594.50d160ad0c40e957 | getEditorialPlaylist | GET | ``children-landing/editorial/playlist/${t.id}`` |  |  |  |
| 3594.50d160ad0c40e957 | getEditorialAlbum | GET | ``children-landing/editorial/album/${t.id}`` |  |  |  |
| 3594.50d160ad0c40e957 | getTrackIds | GET | ``search-playlist/${t.uid}/${t.kind}`` | part |  |  |
| 3881 | experiments | GET | `"account/experiments"` |  |  |  |
| 3881 | experimentsDetails | GET | `"account/experiments/details"` |  |  |  |
| 3881 | settings | POST | `"account/settings"` | childModEnabled, userMusicVisibility, aiContentReductionEnabled |  |  |
| 3881 | about | GET | `"account/about"` |  |  |  |
| 3881 | getSkeleton | GET | ``landing/skeleton/${t.id}`` | showWizard, locations |  |  |
| 3881 | getBlock | GET | `o` |  |  |  |
| 3881 | getBlockEntities | GET | ``landing/block/${t.blockId}/entities`` | page, pageSize |  |  |
| 3881 | getSpecialHeader | GET | `"landing/special-header"` |  |  |  |
| 3881 | getPromoPreview | GET | `"landing/promo/preview"` | promoId |  |  |
| 3881 | getFileInfo | GET | `"resources/v2/file-info"` | ts, trackId, quality, codecs, transports, sign, fromPromoLanding |  |  |
| 3881 | getFileInfoBatch | GET | `"resources/v2/file-info/batch"` | ts, trackIds, quality, codecs, transports, sign, fromPromoLanding |  |  |
| 3881 | getFileInfo | GET | `"get-file-info"` | ts, trackId, quality, codecs, transports, sign, fromPromoLanding |  |  |
| 3881 | getFileInfoBatch | GET | `"get-file-info/batch"` | ts, trackIds, quality, codecs, transports, sign, fromPromoLanding |  |  |
| 3881 | getByteRange | GET | `t.srcUrl` |  |  |  |
| 9673 | progressSync | POST | `"streams/progress/sync"` |  | lastSyncTimestamp, trackStreams |  |
| 9673 | markAlbumFinished | POST | `"streams/progress/mark-album-finished"` | albumId |  |  |
| 9673 | markAlbumUnfinished | POST | `"streams/progress/mark-album-unfinished"` | albumId |  |  |
| 9673 | markFinished | POST | `"streams/progress/mark-finished"` | trackId |  |  |
| 9673 | markUnfinished | POST | `"streams/progress/mark-unfinished"` | trackId |  |  |
| 9673 | progressSaveCurrent | POST | `"streams/progress/save-current"` | trackId, positionSec, trackLengthSec, finished, timestamp |  |  |
| 9673 | sendPlays | POST | `"plays"` | clientNow | plays |  |
| 3025.0ae1eb16db7f30a5 | getOutageNotice | GET | `"v1/apps/music/properties/outage-notice"` |  |  |  |
