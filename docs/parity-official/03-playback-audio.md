# Official Yandex Music Desktop 5.133.2 — Audio playback, player state, quality, lyrics, media integration, Wave/Vibe

Scope: everything audio/player-related in the official 5.133.2 desktop app: main process (`index.js`, `preload.js`) and the renderer player (Sonata engine in the Next.js chunks, audio core adapters, media-source provider, queue/player state machine, equalizer/crossfade, lyrics, Media Session, Wave/Vibe rotor playback). Compared against the Blood client in `blood/app/` (`audio.blood`, `app.blood`, `net.blood`, `model.blood`, `screens.blood`).

Artifact: `/private/var/folders/6q/sq7s6vv508v1cf1wrg2n7bpr0000gn/T/opencode/ym-official/extracted-5.133.2` (not modified).

## 0. Method, REA evidence and reference convention

REA runs (CLI `/opt/homebrew/bin/rea analyze-javascript-application <dir> --source-path … --detail summary --evidence_output …`):

| Bundle | Sources | Evidence ID | Size |
|---|---|---|---|
| `rea-work/playback/core.json` | `app/_next/static/chunks/app/(product)/layout-96e01d0e5659cf99.js`, `app/_next/static/chunks/9200.d50ca12d7211eb98.js` | `ev_e7de130bc0c23181d6f50a93932fadb7559dbfacc689fdd92a57f127dcb85ce6` | 81,674,548 B |
| summary view of `core.json` (`inspect-analysis-view`) | same | `ev_be0f1acc8f01828a1e2a6fb992f33ed8083d0522a1cdd8b698713f5fe8ae4c0b` | — |
| `rea-work/playback/audio-modules.json` | `9200`, `1424`, `3594`, `9622`, `3881`, `2978`, `2551`, `7006`, `540`, `6076`, `app/(product)/(app)/settings/page-…`, `index.js`, `preload.js` | `ev_2a2d3112d5d089d85f065133fef8ddacafaa8cd531340cf6c4c3df931a45c795` | 242,959,618 B |

All bundles live under `/private/var/folders/6q/sq7s6vv508v1cf1wrg2n7bpr0000gn/T/opencode/ym-official/rea-work/playback/`.

REA caveats observed in the evidence: `semantic_graph.coverage.status = partial`, semantic node/unknown ceilings reached (`max_semantic_nodes=100000`, `max_semantic_unknowns=100000` in the second run), and "Webpack/Rspack factories were recovered from AST literals; REA did not invoke push handlers or bundle bootstrap code". REA also warns that static coverage is not proof of runtime behaviour. Therefore every algorithm below was verified by reading the extracted minified source. Minified files are single-line, so references are given as **file + byte offset** in the extracted file (searchable with `grep -bo`) and, where useful, as **fmt L<n>** = line in the Prettier-formatted copies in `rea-work/playback/fmt/<same-basename>.js` (derived, 120-col, babel parser).

Source files referenced below:

- `layout-96e01d0e5659cf99.js` — 420,601 B, `/app/_next/static/chunks/app/(product)/layout-96e01d0e5659cf99.js`; contains the whole Sonata player engine, AudioFeaturesPlugin (EQ/analyser/fade/crossfade), MediaSession plugin, PlaysPlugin + progress sync, Wave/Vibe contexts and rotor session controller, equalizer presets, settings wiring (`fmt` = 18,512 lines).
- `9200.d50ca12d7211eb98.js` — 22,989 B, `/app/_next/static/chunks/9200.d50ca12d7211eb98.js`; `YaspLoader`, `YaspCoreAdapter`, `HlsCoreAdapter`, `HtmlAudioCoreAdapter`, `getRemainingBufferedTime`, `checkBuffering` (webpack module `29200`, `fmt` = 914 lines).
- `1424-2135b0e6e15db8fa.js` — 97,308 B, `/app/_next/static/chunks/1424-2135b0e6e15db8fa.js`; Sonata playback core: Playback, queue controller, entity loader, media controller/player, CrossMediaPlayer, event/error codes (`fmt` = 3,801 lines).
- `3881-ce533225094f1725.js` — HTTP resource classes (`get-file-info`, `get-file-info/batch`), codec→codec-string map, `createSign`, quality/transport enums.
- `3594.50d160ad0c40e957.js` — API resources: lyrics, lyric-views, rotor sessions/wave, streams progress sync, tracks meta.
- `9673-8abd0b506e45f6a9.js` — `plays` resource (`module 81110`), `streams/progress/sync` resource, feedback type enum (`module 41747`), codecs enum (`module 87928`), transport enum (`module 60691`), codec query map (`module 49513`), sign helper (`module 91577`).
- `2978.173a48f2b647d868.js` — build-inlined public config: platform secret keys, player config variables, Yasp version, session lifetime, Ynison configs (same config also in `3552`, `3760`, `7906`).
- `2551.0ee3699cf478c20a.js` — Yasp script loader (`https://frontend.vh.yandex.ru/get_player/yasp.js?vpuid=…&version=…`).
- `540-db9e51e54024aad0.js` — MobX models (track, play queue, sync lyrics, text lyrics, fullscreen player), LRC signing/parsing, lyric-views calls.
- `6076.8384fd16d6a819e2.js` — lyrics UI (sync lyrics view, text lyrics modal, scroll/countdown/seek-to-line).
- `7006-f53916ac6dfeec09.js` — QualitySettings UI (3 quality levels, descriptions, equalizer entry), speed options table.
- `app/(product)/(app)/settings/page-d15ba15449cd4ca1.js` — settings page: equalizer UI, crossfade toggle, shortcuts.
- `9622-e86dda9a709cf1fe.js` — Ynison WebSocket connection (redirector + hub), state controller.
- `index.js` (main), `preload.js` — tray, player IPC, powerSaveBlocker, autoplayPolicy.

---

## 1. Executive summary

1. **There is no native audio engine.** The official Electron main process never touches audio: it only shows a tray menu with Play/Pause/Prev/Next, relays those clicks to the renderer via IPC (`desktop:player:action`), and toggles `powerSaveBlocker("prevent-app-suspension")` from `desktop:player:state`. All playback happens in the Chromium renderer (Next.js web client, "Sonata" player), in an `<audio>` element enhanced by Yandex's external **Yasp** script (`window.Ya.YaspAudioElement`, `https://frontend.vh.yandex.ru/get_player/yasp.js?vpuid=…&version=12946`), with **encrypted-raw (`encraw`) MP4 streams** decrypted by a per-track key passed as `audioDecodingKey`, mirror URL failover, and a web worker doing source prefetch (`yaspSourceLimit=3`). A second core path is plain HTMLAudio (`HtmlAudioCoreAdapter`) and hls.js (`HlsCoreAdapter`) for the `HLS` content type / Safari fallback.
2. **Streams are fetched via `GET /get-file-info`** signed with HMAC-SHA256 over `ts + trackId + quality + codecs.join("") + transports.join("")`, base64 (one trailing `=` stripped) using a platform secret key from the public config: `web=7tvSmFbyf5hJnIHhCimDDD`, `win32=kzqU4XhfCaY6B6JTHODeq5`, `darwin=uz0zSpaYCLmgk6C7YLdo5F`, `linux=uVNvVMAvdrvjtwN0VlhEt2`. Desktop codecs order is `flac,aac,he-aac,mp3,flac-mp4,aac-mp4,he-aac-mp4` with transport `encraw`; if the server answers with a non-container codec on `encraw` the app retries with transport `raw`. URLs get `?container=mp4&codec=…&vsid=…&source_index=…` and `#t=<positionSec>`.
3. **Three user quality levels**: «Превосходное» (`high_quality` → request `lossless`), «Оптимальное» (`balanced` → request `nq`), «Экономичное» (`efficient` → request `lq`), plus `preview`/`smart_preview`. Persisted in `localStorage["ymPlayerQuality"]` (expires 365 d), default `balanced`; switching quality reloads the current entity with cache disabled at the same position (`reloadEntity(QUALITY_CHANGE)`).
4. **Extras are all client-side Web Audio** on the main `AUDIO` core: a 10-band equalizer (60…16000 Hz) with 19 presets, preamp, an `AnalyserNode` (fftSize 32) for Vibe animation, a linear fade/crossfade gain ramp, and a dual-`<audio>` CrossMediaPlayer for crossfade (experiment `WebNextCrossMediaPlayer`). **There is no loudness normalization** anywhere. Playback speed `[1, 1.25, 1.5, 1.75, 2]` exists only for non-music/podcast/audiobook/practice tracks.
5. **Queue model**: `entityList + order[] + index + prevIndex/nextIndex + livePlayableIndex + repeat(NONE|CONTEXT|ONE) + shuffle + filterParams`; windowed entity loading (±30 around index, setup window 80); Fisher–Yates shuffle that keeps the current item at order[0]; repeat/shuffle persisted; "prev" restarts the current track if position > 5 s; rapid skips are debounced (burst detector 3 in 1 s, 300 ms delay).
6. **Progress/scrobbling**: `POST /plays?clientNow=<ISO>` with rich play objects at start / every 30 s / on end / on error / context switch; `POST /streams/progress/sync` for `rememberPosition` tracks (audiobooks) on pause/stop/seek/30 s/finish, restoring `positionSec` on entity change. Cross-device sync (Ynison) runs over WebSocket (`wss://ynison.music.yandex.ru/redirector.YnisonRedirectService/GetRedirectToYnison` → hub `/ynison_state.YnisonStateService/PutYnisonState`) with commands `update_playing_status`, `update_options`, `update_queue` and active-device takeover.
7. **Wave/Vibe** is a Sonata "Vibe" context: `POST /rotor/session/new` (seeds, queue of last 2 played tracks, `includeWaveModel:true`, `allowExplicit`, `interactive`, deferred `sessions` feedbacks) → sequence of tracks with `batchId`/`radioSessionId`; `POST /rotor/session/{id}/tracks` refill when the current index is in the last two positions; per-event feedback `POST /rotor/session/{id}/feedback/` (`radioStarted`, `trackStarted`, `trackFinished`, `skip`, `dislike`, `like`, `unlike`, `undislike`), deduped and buffered/deferred (memory + IndexedDB `music_deferred_feedbacks_1.0.0`) and flushed with the next session/tracks request; session resets after 540 min inactivity or `terminated`, default seed `user:onyourwave`; reset button calls `POST /rotor/wave/last/reset`. Animation reacts to audio via three analyser bands (0–250, 500–2000, 2000–4000 Hz) fed to a WebGL/OffscreenCanvas worker shader.
8. **Lyrics**: `GET /tracks/{trackId}/lyrics?sign=…&timeStamp=…&format=TEXT|LRC` (sign = HMAC-SHA256(secretKey, `trackId + timestamp`) base64), then the returned `downloadUrl` is fetched as plain text; line-synced (not word/karaoke) LRC parser; sync lyrics viewer in the fullscreen player with 3 s countdown, active-line lookup, click-to-seek, and lyric-view analytics (`POST /lyric-views`). Text and sync lyrics require Plus and online mode (`isLyricsAvailable`, `isSyncLyricsAvailable`). **No LRCLIB or third-party fallback in the official app.**
9. **Media integration** is browser Media Session only (metadata title/artist/album/artwork 40…400 px, `setActionHandler` for play/pause/stop/seekto/nexttrack/previoustrack, `setPositionState`, `playbackState`), plus the main-process tray menu. There are **no media keys, no MPRIS/Now Playing, no track-change notifications and no window-title track updates** in 5.133.2.
10. **Sleep timer**: no implementation exists in the 5.133.2 desktop chunks. Only analytics enum string constants survive (`start_sleep_timer`, `stop_sleep_timer`, `finish_sleep_timer`, `sleep_timer`, `sleep_timer_screen` in `6389…js`). Blood should treat sleep timer as optional / out of parity scope for this version.

---

## 2. Audio engine (renderer + main)

### 2.1 Process topology

- **Main**: `index.js` creates the BrowserWindow with `webPreferences = { webSecurity:true, sandbox:true, nodeIntegrationInWorker:false, nodeIntegration:false, contextIsolation:true, autoplayPolicy:"no-user-gesture-required", preload }` (`index.js` byte offset 56154; `fmt` not needed). No audio APIs, no native modules for playback.
- **Preload** (`preload.js` @9076): exposes `window.musicDesktop.player = { reportState(state) → ipcRenderer.send("desktop:player:state", state), onAction(listener) → subscribe("desktop:player:action", listener) }`.
- **Renderer**: `window.musicDesktop.player.reportState({isPlaying, canMoveBackward, canMoveForward})` is called from the Sonata provider whenever status / current-context available actions change (`layout` @ `fmt L18210-18251`). Main handles it in `registerPlayerEvents` (`index.js` @101110): updates `state.player`, calls `toggleAppSuspension(isPlaying)` (starts/stops `powerSaveBlocker.start("prevent-app-suspension")`, `index.js` @20888/21369) and rebuilds the tray menu. Tray Play/Pause/Prev/Next items call `sendPlayerAction(window, "PLAY"|"PAUSE"|"MOVE_BACKWARD"|"MOVE_FORWARD")` (`index.js` @46134), which the renderer maps to `sonata.togglePause()/moveBackward()/moveForward()` (`layout` @ `fmt L17878-17899`).

### 2.2 Sonata engine structure (chunk `1424` + `layout`)

`playbackController` (`PlaybackController`) owns playback instances keyed by id: `MAIN`, `TRAILER`, `PROMO_LANDING`, `CLIP`, `ADVERT` (`enum sR.V`; `layout` @ `fmt L16413-16415`, `17071`). `createPlayback(id, {mediaPlayerParams, mediaProvider, entityProvider, factory, playbackConfig, plugins, isBlocking, syncVolumeWithMainPlayback})` creates, per playback, three controllers (`layout`/`1424` `fmt L3301-3356`):

- `contextController` (`m`) — holds `currentContext` observable and entity factory.
- `queueController` (`Q`) — queue setup/navigation (`1424` @ `fmt L841-1454`).
- `mediaController` (`er`) — media players per `contentType` (`AUDIO`, `HLS`, `DOWNLOADED_AUDIO`, `CLIP`) and the state machine (`1424` @ `fmt L1477-2918`).

`playbackState = { playerState, currentMediaPlayer, mediaPlayersStore, queueState, currentContext }`.

**Main playback** (`layout` @ `fmt L17544-17839`) registers plugins (`m[]`) in this order: content-restriction observer `ah`, disclaimer notifications `s2`, AvailableActionsPlugin `am`, ApplyContextPlugin `af`, TotalPlayedTimePlugin `ag`, PlaysPlugin `rt`, MediaSessionPlugin `rl`, LoggerPlugin `ru`, QualityChangePlugin `rd` (reload on quality change), ContinuePlayingPlugin `rv` (progress sync), ErrorAutoSkipPlugin `rm`, MetricsPlugin `ac` (with wave duplicate diagnostics `tH`), MediaSourcePreloadPlugin `r_`, TrailerPlugin `rS`, AdvertPlugin `ea` (`tN`), WebAudioPlugin (`tR`, pushed after the rest when non-Safari, `fmt L17745`), SingleTabPlaybackPlugin `rP`, Ynison plugins (`ir`/`iL`/`iU`, depending on `WebNextYnisonV2`), AutoflowPlugin `iB`, TelemetryPlugin `iK`.

**Media players actually registered** (`layout` @ `fmt L18032-18127`, modules `29200` in `9200`):

| contentType | Core class | Provider | Notes |
|---|---|---|---|
| `HLS` | `Z ? new HlsCoreAdapter({hlsErrorRetryLimit:2}) : new HtmlAudioCoreAdapter()` | main `ei` | contentType `G.e.HLS`; hls.js on desktop, plain audio element on Safari/iOS (`Z = name !== "Safari" && OSFamily !== "iOS"`) |
| `DOWNLOADED_AUDIO` | `new HtmlAudioCoreAdapter()` | main `ei` | offline cache playback |
| `AUDIO` (main) | `new YaspCoreAdapter({yaspAudioElement, yaspTelemetry})` or, when experiment `WebNextCrossMediaPlayer` is on, `CrossMediaPlayer` with two `YaspCoreAdapter`s + `ticker` (Worker ticker if `window.Worker`, else `setInterval`) | main `ei` | this is the real playback engine |
| `ADVERT` | `HtmlAudioCoreAdapter` | `new sd()` (advert URL provider) | created only if advert module exists |
| `TRAILER` / `PROMO_LANDING` | `YaspCoreAdapter` | `ei` / `er` (promo landing provider with `fromPromoLanding:true`) | separate playback ids |
| `CLIP` | `VHPlayerCoreAdapter` (`chunk 5965`, version `12569`, `hideAds:true`) | `ei` | video clips, `videoMediaPlayer`, volume synced with main |

Yasp loading (`9200` @ `L25-112`; `layout` @ `fmt L18065-18125`): `YaspLoader.loadYasp({version, sourceLimit, retryDelayMs, perfLogUrl})` loads `https://frontend.vh.yandex.ru/get_player/yasp.js?vpuid=<vpuid>&version=<version>` (retries 3, `crossOrigin="use-credentials"`, `checkLoad = () => !!window.Ya?.preloadYaspScripts`; `2551` @ 3738-3900) then calls `window.Ya.preloadYaspScripts()`, installs a `yasp-event` messenger listener, `setWorkerConfig({sourceLimit, perfLogUrl})`. `version` is `player.yaspVersionStable = "12946"` or experiment `WebNextYaspVersion15267` → `yaspCandidateVersion = "15267"` when the experiment `WebNextYaspVersion15267` is "on" (`layout` @ `fmt L17344-17351`). `sourceLimit` = `player.yaspSourceLimit = 3` or experiment metadata; `retryDelayMs = 1000`; load failure retries forever with that delay; registration of the `AUDIO` media player happens only after the Yasp load resolves (`layout` @ `fmt L18065-18125`).

### 2.3 Stream source object (`downloadInfoSource`, class `tj`)

`layout` @ `fmt L9219-9280`:

```js
class tj { // type = "downloadInfoSource"
  get src() {
    // throws if "error" in data or !data.urls[0]
    const q = this.getQueryParamsString();           // "?container=mp4&codec=mp4a.40.2&vsid=…&source_index=…"
    return data.urls[0] + (q ? q : "") + "#t=" + (this.positionSec ?? 0);
  }
  get mirrorUrls() { return data.urls.slice(1).map(u => u + (q ? q : "")); }
  get key() { return data.transport === "encraw" ? data.key : undefined; }  // audioDecodingKey
  get canBePreloaded() { return ["flac-mp4","aac-mp4","he-aac-mp4"].includes(data.codec); }
  getQueryParamsString() {
    // codec string map (module 49513): aac-mp4→"mp4a.40.2", he-aac-mp4→"mp4a.40.5", flac-mp4→"flac"
    // if mapped: append container=mp4, codec=<mapped>;
    // append vsid if set, source_index if set
  }
}
```

`data` is the `downloadInfo` object from `get-file-info` (`{urls[], codec, quality, transport, key?, bitrate?, ...}`). Position is carried in the URL fragment `#t=<seconds>` so a reload/seek starts from the same offset. Other media-source types: `ij` (`generativeSource`, `data.url` + `?vsid=…&source_index=…`), `iZ` (`clipSource`, `${vhUrl}${playerId}?service=…&from=…`), `i1` (`radioSource`, `data.streamUrl` + `vsid`, `source_index` query).

### 2.4 Core adapter contract and state machine

Common HTMLAudio behavior (`9200` @ `L115-335`, class `m`): `audioElement` configured with `autoplay=false`, `loop=false`, `preload="auto"`, `crossOrigin="anonymous"`; listeners for `timeupdate`/`durationchange` (emit `update_progress` with `{duration, position, loaded: last buffered end, remainingBufferedTime}`), `pause` (emits `custom_pause_event` unless at end within 0.01 s), `error`, `volumechange`, `ratechange`. Methods: `play({source, positionSec})` assigns `src`, `load()`, `await play()`, then sets `currentTime` if given; `setSrc` same without play; `pause`, `resume`, `setProgress(e)` **clamps `e >= duration` to `duration - 0.01`**, `setVolume`, `setSpeed` (`defaultPlaybackRate` and `playbackRate`), `stop` (`removeAttribute("src"); load()`); event hooks `onEnd/onPaused/onResume/onUpdatingProgress/onSeeked/onSeeking/onStalled/onCanplay/onPlaying/onError/onVolumeChange/onSpeedChange/onWaiting`; `waitForCanplay(src)` resolves on `canplay` when `readyState >= HAVE_FUTURE_DATA` and `audioElement.src === expectedSrc`, cancellable.

Buffering helpers (`9200` @ `L1-25`, `L902-913`):

- `getRemainingBufferedTime(el)`: merges overlapping `el.buffered` ranges, returns `lastRange.end - el.currentTime` rounded to ms.
- `checkBuffering({currentTime, duration, readyState, buffered})`: `true` (buffering) when `readyState < HAVE_FUTURE_DATA` or no buffered range satisfies `!(t < start) && !(t > end) && (duration <= end || t + 0.15 < end)`. (`R = 0.15 s` lookahead.)

`YaspCoreAdapter` (`9200` @ `L337-520`):
- constructor: `audioElement = yaspAudioElement.attach(document.createElement("audio"))`, `setupAudioElement()`, listens `yasp-event` / `yasp-error`.
- `play({source, positionSec})`: aborts pending startup; `source.positionSec = positionSec`; remembers old `audioElement.src`; calls `window.Ya.YaspAudioElement.configureSource(source.src, {audioDecodingKey: source.key, mirrorUrls: source.mirrorUrls})`; sets `audioElement.src = source.src`; if old and new src have same `origin+pathname` it keeps the element, otherwise `audioElement.yaspReleaseSrc(oldSrc)`; waits `waitForCanplay(newSrc)`; then `audioElement.play()`. If `play()` rejects with a retryable AbortError (any string, `AbortError`, or DOMException/Error named `AbortError`) it waits for `playing` / `error` / `yasp-error` / abort before failing.
- `preloadSrc({source, bufferGoal, positionSec})`: only if `source.canBePreloaded`; `audioElement.yaspPreloadSrc(src, {yaspSourceConfig:{preloadBufferGoal: bufferGoal, audioDecodingKey: source.key, mirrorUrls: source.mirrorUrls}})`.
- `releaseSrc({source})`: if current src has same origin+pathname, clear pending canplay, abort startup, `removeAttribute("src")`; then `yaspReleaseSrc(src)`.
- `stop()`: cancel canplay, abort startup, `yaspReleaseSrc(audioElement.src)`, then HTML stop.
- `setProgress` logs telemetry `onSeek(old, new)` then HTML `setProgress`.

`HlsCoreAdapter` (`9200` @ `L522-894`): builds `new Hls({autoStartLoad:false, liveDurationInfinity:true, maxBufferSize:3_000_000})`; `MANIFEST_PARSED` → publish qualities to `manualQualityController` (`{bitrate, audioCodec}` levels), apply manual quality, `hls.startLoad()`; `play` = `stop()` then `load(src)` then `audioElement.play()`; `stop` destroys hls, clears listeners/quality list, removes `src` and `load()`. Error handling: non-fatal handled by hls.js; `BUFFER_APPEND_ERROR` circuit breaker: 5 occurrences within 10 s → log, destroy, emit `MEDIA_ELEMENT_ERROR` ("HLS buffer append error loop"); fatal `NETWORK_ERROR` → `hls.startLoad()` while `retryCounter <= hlsErrorRetryLimit (2)`, else destroy + emit error; fatal `MEDIA_ERROR` → if details in `{BUFFER_APPEND_ERROR, MEDIA_SOURCE_REQUIRES_RESET, BUFFER_APPEND_NO_PROGRESS}` destroy+emit; else `hls.recoverMediaError()`; any other fatal → destroy+emit `MEDIA_ELEMENT_ERROR` with code `MEDIA_ELEMENT_ERROR` and `data = hlsError`. Logs rich HLS error telemetry (buffer breaker count, levels, frag stats, buffered lengths).

`HtmlAudioCoreAdapter` (`9200` @ `L896-900`): just class `T extends m` with `document.createElement("audio")` and `setupAudioElement()`.

**Player-level states** (`1424` @ `L322-331`, `status`): `idle`, `playing`, `paused`, `ended`, `stopped`, `loadingMediaSource`, `buffering`, `mediaElementError`. **Events** (`1424` @ `L404-420`, `playerState.event`): `Resumed`, `Stop`, `ShouldAutomoveForward`, `Ended`, `Paused`, `UpdatingProgress`, `Seeked`, `Seeking`, `VolumeChange`, `RateChange`, `Stalled`, `CanPlay`, `Playing`, `MediaElementError`, `Waiting`. Preloading status: `idle`, `preloadingMediaSourceUrl`, `preloadingMediaSourceContent`.

`MediaController.play()` (`1424` @ `fmt L2623-2657`): requires current entity; generates a new `playId` (uuid v4 via module `54020`), runs `beforeEntityPlayingProcessStart`, sets `entity.data.wasPlayed = true`, picks media player for `entity.contentType`, stops the previous player if its status is not IDLE/STOPPED/ENDED, then calls `currentMediaPlayer.play(...)`.

`MediaPlayer` (`Y`/`H`, `1424` @ `fmt L1509-1915`):
- `play({entity, positionSec})`: `getMediaSource` (status → `loadingMediaSource`) → `beforeMediaStartPlaying` → `corePlay` (status → `buffering`; `core.play({source, positionSec})`; on rejection status = `mediaElementError`, throws `Core play error` code `E_MEDIA_PLAYER_PLAY`) → after core play resolves, `afterMediaStartPlaying`. `activePlayId`, `isActiveSourceReady` reset; progress events get `playId` attached only once the core emitted `playing`.
- Core event handlers: `end` → `afterMediaEndPlaying` then `event=Ended, status=ended, event=ShouldAutomoveForward`; `paused` → status paused/event Paused; `resume` → playing/Resumed; `seeked` → event Seeked; `seeking` → event Seeking; `stalled` → Stalled; `canplay` → CanPlay; `playing` → `isActiveSourceReady=true`, status playing, event Playing; `error` → afterError, status mediaElementError, event MediaElementError; `volumeChange`/`speedChange` → update state + event VolumeChange/RateChange; `updatingProgress` → progress with `{duration, position, loaded}` + event UpdatingProgress; `waiting` → event Waiting + status buffering; `stop({triggerAfterMediaEndPlaying=true})` → status stopped, event Stop, optional afterMediaEndPlaying.
- `reload(e)` (`1424` @ `fmt L1786-1819`): `getMediaSource({entity, disableCache:true})` then `beforeMediaSourceContentReload`; if status was PLAYING or MEDIA_ELEMENT_ERROR → `corePlay({source, positionSec: progress.position})`; if PAUSED → `core.setSrc({source, positionSec})`, keep paused; then `afterMediaSourceContentReload`.

**Error/retry handling**:
- `playerMediaElementErrorHandler` (`1424` @ `fmt L2820-2824`): if `entity.mediaElementErrorReloadCounter < config.mediaElementErrorReloadCount` (config value = **2**) → increment and `reload(MEDIA_ELEMENT_ERROR)` (refetch `get-file-info` with `disableCache:true`, resume at current position); otherwise the error is only reported. `togglePause()` from `MEDIA_ELEMENT_ERROR` also triggers `reload`.
- `ErrorAutoSkipPlugin` (`layout` @ `fmt L12336-12374`, experiment `WebNextErrorAutoSkip`): on `afterErrorProcessed`, if error is a `GetFileInfoMediaProviderException` with HTTP status 4xx excluding `401`/`429`, context is not `Generative`, not already skipping, and `consecutiveSkipCount < 10` → `moveForward(ERROR_MOVE_FORWARD)`; counter reset on `afterMediaStartPlaying` and `afterContextSet`.
- `GetFileInfoMediaProviderException` codes (`layout` @ `fmt L8619-8632`): `E_CREATE_SIGN`, `E_GET_MEDIA_SRC`, `E_NO_PLAYABLE_ENTITY`, etc. Provider throws on `"error" in downloadInfo`, missing `urls[0]`, and encraw→raw retry failure.

### 2.5 `getMediaSource` algorithm (main provider `iJ`, layout `fmt L15367-15635`)

```
getFileInfo({entity, disableCache=false, codecs, quality, transports}):
  if variables.isMediaSourcePreloadEnabled:
      cached = getPreloadedFileInfo({entity, disableCache})   // entity.mediaSourceData when type=="downloadInfoSource",
                                                              // valid TTL (rg) and not cached error/cache-source
      if cached return {downloadInfo: cached}
  return getFileInfoFromResource({trackId: entity.meta.id, quality, codecs, transports})

getMediaSource({entity, disableCache=false}):
  r = iX.i({productQuality: mediaConfigController.quality.value, entity})   // product → request quality
  transport = th.l(entity) ? "raw" : this.transport                          // SmartPreview entities → raw
  entity.expectedQuality = r
  {downloadInfo, responseTime, url} = getFileInfo({entity, disableCache, quality: r, transports:[transport], codecs: [flac,aac,he-aac,mp3,flac-mp4,aac-mp4,he-aac-mp4]})
  if !("error" in downloadInfo) && !DM.includes(downloadInfo.codec) && downloadInfo.transport === "encraw":
      // server picked a non-container codec for encrypted transport → retry plain "raw"
      try { getFileInfo(..., transports:["raw"], codecs) → createMediaSource → entity.mediaSourceData; return }
      catch (e) { entity.mediaSourceData = createMediaSource(old info); throw E_GET_MEDIA_SRC "retry enclaw request" }
  src = createMediaSource({downloadInfo, trackId, quality:r, codecs, getFileInfoResponseTime, getFileInfoUrl})
  entity.mediaSourceData = src; return src
```

`DM = ["flac-mp4","aac-mp4","he-aac-mp4"]`, `iy = ["flac","aac","he-aac","mp3"]` (`layout` module `35723`, @32462; `fmt` not needed). `createMediaSource` throws if `"error" in downloadInfo` or `!downloadInfo.urls[0]`; otherwise `new tj({data: downloadInfo, loadingTime: performance.now(), getFileInfoResponseTime, url})`.

Batch variant for preloading (`fmt L15530-15580`): `getMediaSourceBatch({entities})` signs `ts + trackIds.join(",") + quality + codecs.join("") + transport` and calls `GET /get-file-info/batch?ts&trackIds&quality&codecs&transports&sign`; parses `downloadInfos` (or `fileInfos`) and assigns `mediaSourceData`/`expectedQuality` per entity.

`rg(entity, ttl, mediaConfigController)` freshness predicate (`layout` @ `fmt L12377-12396`): valid when entity is available, `mediaSourceData === null` OR (`type==="downloadInfoSource"` AND no error AND not `fromCache` AND (`now - loadingTime > ttl` → false i.e. stale once older than TTL) AND mapped request quality equals current product quality). TTL = `strmUrlsTtlMs = 3,600,000 ms` (1 h) for main playback (`configVariablesMainPlayback`). Quality map: `lossless|hq → HIGH_QUALITY`, `nq → BALANCED`, `lq|other → EFFICIENT`. Effect: media source URLs are cached per entity for 1 h, invalidated by quality change, and preloaded once.

### 2.6 Prefetching / buffering (MediaSourcePreloadPlugin `r_`, layout `fmt L12411-12543`)

Config (`configVariablesMainPlayback` in `2978…js` @6437): `entitiesToPreloadStrmUrlsCount: 1`, `entitiesToPreloadSourceCount: 1`, `preloadedSourcesMaxCount: 1`, `strmUrlsTtlMs: 3_600_000`, `mediaElementErrorReloadCount: 2`, `windowSize: 30`, `setupQueueWindowSize: 80`, `bufferGoal: 5`. Trailer/promo-landing configs identical except no `bufferGoal`/preload flags and `storePlaysProgressIntervalMs: 5000` for trailer.

Algorithm:
1. Enabled only when experiment `WebNextTracksPreload` is "on". Subscribes `queueState.nextEntity.onChange(debounced 1000 ms trailing)` and `mediaConfigController.quality.onChange`; taps `beforeEntityChange` and `beforeEntityPlayingProcessStart` to abort in-flight preload and **release all preloaded sources**.
2. `getPreloadStrmContext(playback)`: if `nextIndex === null` → nothing. Take entities at `order[nextIndex], order[nextIndex+1], …` for `entitiesToPreloadStrmUrlsCount=1` item → `contextEntityPairs`. Filter those needing fresh strm URLs by `rg(...)` (TTL 1 h, quality mismatch) → call `mediaProvider.getMediaSourceBatch({entities})`.
3. After URLs are fetched (`AbortController` guard), `preloadSources()` takes the first `entitiesToPreloadSourceCount=1` entity and calls `mediaPlayer.preloadSrc({entity, bufferGoal:5, positionSec})` → `MediaPlayer.preloadSrc` → `getMediaSource({entity, disableCache:false})` → `beforeMediaSourceContentPreload` → `core.preloadSrc({source, bufferGoal, positionSec})` → `YaspCoreAdapter.preloadSrc`:
   `YaspAudioElement.yaspPreloadSrc(src, {yaspSourceConfig: {preloadBufferGoal: 5, audioDecodingKey: source.key, mirrorUrls: source.mirrorUrls}})` — only for MP4 container codecs (`canBePreloaded`). `preloadingStatus` goes `preloadingMediaSourceUrl → preloadingMediaSourceContent → idle`.
4. `preloadedSrcArray` holds clones of preloaded `mediaSourceData`; `releaseRedundantPreloadedSrc` keeps at most `preloadedSourcesMaxCount=1`; releasing calls `core.releaseSrc` (`yaspReleaseSrc`). Preload errors are reported as `LI` errors with code `E_MEDIA_PLAYER_PRE_FETCH` (`D.QC.PRE_FETCH`) deduped by track id (`reportedPreFetchTrackIds`).
5. Yasp internal worker (`setWorkerConfig({sourceLimit:3})`) additionally prefetches/decodes up to 3 sources with mirror URLs; this is opaque external code (loaded runtime script), not in the bundle.

Buffering: `hls.maxBufferSize = 3_000_000` bytes for HLS; Yasp preload goal 5 s; HTML core `preload="auto"`, progress `remainingBufferedTime` computed from `buffered` ranges. No custom memory/disk media cache exists in the renderer — normal Chromium HTTP cache + Yasp worker cache. Offline downloads use a separate downloader (`chunk 6820`/`22`, config `chunkSize: 1_048_576`, `maxConcurrentDownloads: 5`, `getQuality` from the same quality setting, `transport: encraw`, `codecs: iy`), storing downloads for playback via `contentType: DOWNLOADED_AUDIO` with the plain `HtmlAudioCoreAdapter`; IDB `music_plays_1.0.0` and `music_deferred_feedbacks_1.0.0` store metadata/feedbacks only, not audio.

### 2.7 Gapless / crossfade (CrossMediaPlayer `ee`, `1424` @ `fmt L2026-2593`; fade effect `t_` in layout `fmt L8455-8595`; CrossfadePlugin `tA` layout `fmt L8628-8702`)

There is **no true gapless** mechanism; track changes go through `play()` with a fresh media source. With experiment `WebNextCrossMediaPlayer` ("on") and the `isCrossfadeEnabled` flag (localStorage `crossFadeMode`, default `true`), the main `AUDIO` player is a `CrossMediaPlayer` with two full `YaspCoreAdapter` instances (`firstMediaPlayer`, `secondMediaPlayer`) and two `<audio>` elements (`audioElementsStore`), sampling `currentTime` on a Worker ticker / `setInterval` every 50 ms (`layout` fmt L8453: `tb = 1000/60` for gain ramp, crossfade timing ticker 50 ms in `startTimeTracking`, `1424` fmt L2323-2361).

- A track's crossfade window comes from the track meta `fade` object `{inStart, inStop, outStart, outStop}` (seconds) via `contextEntityPair.getCrossParams()`, and `getFadeMode()` ∈ `crossfade | mix | none`. `canBeCrossedWith(next)` decides compatibility.
- `play(e)`: if crossing disabled and not `canBePlayedOnlyWithCrossing` → `playWithoutCrossing`. Crossing happens only when `lastChangeMethod === AUTO_MOVE_FORWARD` (natural end, via the ticker setting event `SHOULD_AUTOMOVEFORWARD` early), previous player status is `PLAYING`, not already crossing, and `prev.canBeCrossedWith(cur)`.
- `startTimeTracking(cur, next)` computes `swapTime` (`1424` fmt L2294-2301): with out window `[outStart,outStop]`, in window `[inStart,inStop]`, `n = outStop-outStart`, `o = inStop-inStart`:
  `n > o ? (|n-o| >= inStart ? outStop - inStop : outStart) : (inStart <= 1 ? outStart - inStart : outStart - 1)`.
  `earlyOutStart = outStart - 1`. Ticker every 50 ms: `|earlyOutStart - t| <= 0.05` → set `crossOutMediaPlayer = current`, `crossInMediaPlayer = other`, `isReadyForAudioEffect = true` (does not swap yet); `|inStop - t| <= 0.05` → `stopCrossing()`; `|swapTime - t| <= 0.05` → clear ticker and set event `SHOULD_AUTOMOVEFORWARD`.
- `playWithCrossing(e)`: swaps active player, computes `startOffset` = `inStart` adjusted: `outLen > inLen ? max(0, inStart - (outLen - inLen)) : (inStart <= 1 ? 0 : inStart - 1)`; starts next track at `positionSec = startOffset` in the other `<audio>`; sets `isCrossing = true`.
- Gain ramps (fade effect): `FadeEffect({inStart,inStop,outStart,outStop})` with `maxVolume` (1 for WebAudio gain mode; saved audio element volume for `useVolumeForAudioEffect` mode). Per 60 fps tick: fade-in volume = `min(volume + 1/((inStop-inStart)/tE), maxVolume)`; fade-out = `max(volume - 1/((outStop-outStart)/tE), 0)`; between `inStop` and `outStart` → `maxVolume`; after `outStop` → 0. Applied to `GainNode.gain.setValueAtTime(v, context.currentTime)` (desktop, non-Safari) or `audioElement.volume` (Safari / `useVolumeForAudioEffect = !Z`). A fast fade-in (1/4 length from `inStart`) is used when playback starts inside the `[inStart,inStop)` window (`playWithoutCrossing` sets `isReadyForAudioEffectInStart`).
- Rules/cancellation: `forceStopCrossfade()` when repeat mode becomes `ONE` (`syncCrossfadeWithRepeatMode`), released when leaving ONE; any manual `setProgress`/`pause`/`resume`/`togglePause`/`stop`/`interrupt`/`setVolume`/`setExponentVolume` (volume mode only) calls `stopCrossing()` (stops cross-out player with `triggerAfterMediaEndPlaying:false`); `event END` while crossing → `stopCrossing(false)`; `ERROR_MOVE_FORWARD`/`MOVE_FORWARD`/`MOVE_BACKWARD` go `playWithoutCrossing` (`stopCrossing()` first). `CrossfadePlugin` also initializes/updates fade effects when `isReadyForAudioEffect` toggles and applies `fade` from `smartPreviewParams.fade`/`meta.fade` in `beforeMediaStartPlaying`.
- `repeatMode===ONE` and single-track `repeatMode===CONTEXT` restart the same track without swapping.

### 2.8 Failure handling summary

| Failure | Handling |
|---|---|
| Media element / HLS / Yasp error event | core-level `error` → status `mediaElementError`, event `MediaElementError`, `afterError` hook; `MediaPlayer` reloads up to 2× (`mediaElementErrorReloadCount`) with a fresh `get-file-info` (`disableCache`) at saved position |
| `core.play()` rejects | status `mediaElementError`, error code `E_MEDIA_PLAYER_PLAY`; Yasp startup AbortErrors (autoplay/pause race) retried by waiting for `playing`/`yasp-error`; same-src compare by origin+pathname |
| `get-file-info` HTTP/sign/parse errors | `GetFileInfoMediaProviderException` `E_CREATE_SIGN`/`E_GET_MEDIA_SRC`; if status 4xx except 401/429 and `WebNextErrorAutoSkip` on → auto-skip next (≤10 consecutive) |
| HLS network error | `hls.startLoad()` until `retryCounter > 2`, then destroy + `MEDIA_ELEMENT_ERROR` |
| HLS media error | `recoverMediaError()`; non-recoverable details / buffer-append loop (5 in 10 s) → destroy + error |
| Preload errors | `E_MEDIA_PLAYER_PRE_FETCH`, deduped per track id, never blocks playback |
| Source URL expired (TTL 1 h) | `rg()` marks stale; next `getMediaSource` refetches; quality change invalidates all preloaded sources and reloads current track |

---

## 3. Stream quality, `get-file-info`, equalizer, volume, speed

### 3.1 Quality levels and persistence

User-facing product quality enum (`module 16473`): `high_quality` ("Превосходное" / "Superb"), `balanced` ("Оптимальное" / "Balanced"), `efficient` ("Экономичное"), `preview`. Request quality enum (`module 59359`): `lossless`, `hq`, `nq`, `lq`, `preview`, `smart_preview`.

Mapping `iX.i` (`module 23797`, layout @ `fmt L1252-1268`):
- any SmartPreview entity (`type === SmartPreview`, module 33871) → `smart_preview`
- `high_quality → lossless`; `balanced → nq`; `efficient → lq`; `preview → preview`; default `nq`.

Initial quality selection (`layout` @ `fmt L18402-18426`, raw 400k range): if not authorized, or `isFreeDesktopUser`, or touch-free-desktop conditions, or `limitedFreePlayback` → `PREVIEW`; if `isFreeWebUser` → `EFFICIENT`; else read `localStorage["ymPlayerQuality"]`; if old values (`hqPlus | hq | nq | lq`) migrate once (`hqPlus→HIGH_QUALITY`, `hq→BALANCED`, `nq|lq→EFFICIENT`) and persist to `HIGH_QUALITY`/`BALANCED`/`EFFICIENT`; default `BALANCED`. Set on both `mediaConfigController` (`Q.setQuality`) and `sonataState`. Persisted with `localStorage.set(YmPlayerQuality, value, {expires: 365})`.

Quality UI (`7006…js` @ `fmt L1822-1930`, module 58292 `GQ` and `f8`):
- three rows, in order: `HIGH_QUALITY` ("Превосходное" / "Superb", subtitle "Music in lossless and other high-quality formats…" / rus "Музыка в lossless и других высококачественных форматах для быстрого интернета и хорошей акустики"), `BALANCED` ("Оптимальное" / "Balanced"), `EFFICIENT` ("Экономичное" / "Economical"); check icon on current; for non-Plus users `isPopoverEnabled = !user.hasPlus` and the row's `onClick` is disabled (a Paywall/Plus subscription popover wraps the row instead of selecting). Selecting a row: `AppSettingsProperty.SoundQuality` analytics, `sonataState.setQuality(e)`, `mediaConfigController.setQuality(e)`, `localStorage.set(YmPlayerQuality, e, {expires:365})`, toast "Качество изменено: <label>". The equalizer is embedded in the same popover under the list (`QualitySettings_equalizer`, title "Эквалайзер").
- There is **no bitrate display** and no quality badge in the official player UI; current quality is shown only as the selected row label. (Blood's `stream_quality_label`/`stream_badge_label` are extra.)

Quality switch behavior (`QualityChangePlugin rd`, layout @ `fmt L12182-12195`): `quality.onChange` → if status ≠ IDLE → `playback.reloadEntity("QUALITY_CHANGE")` → `mediaController.reload` → `getMediaSource({disableCache:true})` at current position; playing/error → `corePlay` at position; paused → `setSrc` at position and stay paused. Preload plugin also releases preloaded sources and re-preloads on quality change.

### 3.2 `get-file-info` request (single & batch)

Endpoint resource (`module 98594`, `3881` @ 27151; layout `fmt L15402-15635`):

```
GET {api}/get-file-info?ts=<unix seconds>&trackId=<id>&quality=<quality>&codecs=<comma list>&transports=<comma list>&sign=<base64url? no: standard base64, one '=' removed>[&fromPromoLanding=true]
GET {api}/get-file-info/batch?ts=<sec>&trackIds=<id1,id2,...>&quality=…&codecs=…&transports=…&sign=…
```

Headers (all API calls, module 9666): `authorization: OAuth <token>`, `x-yandex-music-client: <client>`, `accept-language`, `x-yandex-music-device: <device string>`, `x-yandex-music-without-invocation-info: 1`, optional `x-yandex-music-multi-auth-user-id`. `<client>` on desktop = `(0, sl._)()` (`module 85230`) = `CP(platformClient, appVersion)` → **`"YandexMusicDesktopAppMacOS/5.133.2"`** on macOS (platform-client = `"YandexMusicDesktopApp" + <Windows|MacOS|Linux>`, `module 8438`/`55956`/`44702`; version = `window.musicDesktop.runtime.version`); `<device>` = `window.musicDesktop.runtime.deviceInfo` entries joined as `"key=value; …"` (`module 47720`). `ts` via `module 91577 T = Math.floor(Date.now()/1000)`. `fromPromoLanding` is set only by the promo-landing provider (`layout` fmt L17427-17429); main playback omits it.

Signing (`module 91577 m`, `3881` @ 27036):

```js
sign = btoa(String.fromCharCode(...hmacSha256(secretKey, data))).slice(0, -1)   // strips ONE trailing '='
single: data = `${ts}${trackId}${quality}${codecs.join("")}${transports.join("")}`
batch:  data = `${ts}${trackIds.join(",")}${quality}${codecs.join("")}${transport}`
```

Secret keys (public config in `2978…js` @6302 and `3552`/`3760`/`7906`): `web: "7tvSmFbyf5hJnIHhCimDDD"`, `win32: "kzqU4XhfCaY6B6JTHODeq5"`, `darwin: "uz0zSpaYCLmgk6C7YLdo5F"`, `linux: "uVNvVMAvdrvjtwN0VlhEt2"`. Selected by `window.musicDesktop.runtime.platform` (`module 12149`), i.e. on macOS the app uses **`uz0zSpaYCLmgk6C7YLdo5F`**; if the bridge is absent (`web`), `Ef` returns `""` and signing fails. Blood uses the win32 key with a Windows client UA — internally consistent but not the official macOS pair.

Codec / transport selection (`function sk(browserInfo)`, layout @ `fmt L16449-16462`, raw 380433):

| Browser | transport | codecs (in order) |
|---|---|---|
| Desktop Chromium (all except Safari/iOS) | `encraw` | `flac, aac, he-aac, mp3, flac-mp4, aac-mp4, he-aac-mp4` (`iy ++ DM`) |
| Safari < 18 (macOS or mobile) | `encraw` | `mp3, aac-mp4, he-aac-mp4` |
| Safari ≥ 18 / iOS ≥ 18 | `encraw` | `mp3, aac, he-aac, aac-mp4, he-aac-mp4` |
| Mobile iOS non-Safari < 18 / other | `raw` | `mp3` |
| SmartPreview entity (any) | `raw` | same codec list |

Codec string map for URL (`module 49513`: `aac-mp4→mp4a.40.2`, `he-aac-mp4→mp4a.40.5`, `flac-mp4→flac`); mapped codecs add `container=mp4&codec=…` to the stream URL. `vsid` (telemetry virtual session id) and `source_index` are appended when available. `transport` enum (`60691`) = `raw` | `encraw`. `downloadInfo.key` is present only for `encraw`.

Truth table of official desktop behavior: it asks for the full 7-codec list on `encraw`; if server returns a codec outside MP4 containers (`flac, aac, he-aac, mp3`) while transport is `encraw`, it retries `transports=[raw]` with the same codecs (layout `fmt L15457-15498`). That means the fallback path for a player that cannot decrypt `encraw` is exactly this `raw` retry (Safari old uses `raw` + `mp3` by design).

### 3.3 Volume, mute, normalization, speed

- **Volume** is stored/transmitted as an **exponent** value `e ∈ [0,1]`, default `1`, persisted in `localStorage["ymPlayerVolume"]` (expires 365 d; `layout` fmt L17462 `new st({useExponentVolume:true})`, L18280-18284). Conversion (`1424` fmt L1505-1508, L1502):
  `U(e) = 0.01 ** (1 - e)`; if result `< 0.01` → `0` (so e=0 → 0; e=1 → 1; e=0.5 → 0.1). The inverse observable: `exponentVolume = 1 - log(max(volume,0.01)) / log(0.01)`.
  `setExponentVolume(e)` applies `core.setVolume(U(e))` to every registered media player (`MediaController.setExponentVolume`, `1424` fmt L2747-2752). Shortcuts ↑/↓ call `increase/decreaseExponentVolume(0.05)`; keyboard M toggles mute: saves `ymPlayerPrevVolume` and sets exponent volume 0; unmute restores (module 8641 in `7006`). Volume changes are persisted only from the UI state subscription (`withStorage`), not on every engine callback.
- **Normalization / ReplayGain / loudness**: absent. Grep over all chunks finds only URL/array normalization helpers; no gain/loudness fields in the player, no `normalize` flag in get-file-info. Volume is linear gain on the audio element / WebAudio graph; the "preamp" of the equalizer is a separate GainNode (linear, default 1).
- **Speed**: `playerState.speed`, default 1. Applied via `core.setSpeed(e)` → HTML `defaultPlaybackRate = e; playbackRate = e`; CrossMediaPlayer applies to both players. Options table (`module 39185`, `7006` @ fmt L~?; raw 31508): `[1, 1.25, 1.5, 1.75, 2]` with labels "speed_1x"…"speed_2x"; UI cycles to next value. Available only when `currentContext.availableActions.speed` is true, set by `AvailableActionsPlugin` from `ae(entity)`: entity `supportsSpeedControl` = `isNonMusic` (podcast / audiobook / fairy tale) or type `PRACTICE` or main album type `PRACTICE` (`540` @ fmt L11003-11010); when not available, speed is reset to 1 (`layout` fmt L18333-18335). Speed is not persisted.

### 3.4 Equalizer (client-side Web Audio)

All processing is **client-side Web Audio** on the `AUDIO`/`DOWNLOADED_AUDIO` platforms (`tI`), and only when `Z = browser not Safari && OSFamily != iOS` (`useEqualizer: Z`, `useAnalyser: Z`, `useCrossFade: V`, `crossFadeConfig.useVolumeForAudioEffect: !Z`, `useWorker: !!window.Worker`; layout `fmt L17386-17399`).

Graph construction (`AudioGraph` `tT`, layout `fmt L8733-8848`): `new AudioContext()` + `createMediaElementSource(audioElement)` → `preamp` GainNode → BiquadFilter bands (serial) → `gainNode` (for fades) / `analyserNode` (`createAnalyser()`, `fftSize = 32`, `smoothingTimeConstant = 0`) → `context.destination`. `checkAndResumeAudioContext`: if `context.state === "suspended"`, resumes on first `touchend`/`click`/`keydown` (capture). Graphs are created per media player (`rR.createGraphs`): single graph for `H`-type players, one per `<audio>` for `CrossMediaPlayer` (both elements), stored in a WeakMap; `mediaPlayersStore.onChange` re-initializes.

Equalizer (`ty`, layout `fmt L8291-8340`; `el.cJ(null)`), enabled/disabled by `connectEqualizer()` / `disconnectEqualizer()` rewiring the source through the preamp+bands. Bands are created lazily from the preset: `createBiquadFilter()`, `type = i===0 ? "lowshelf" : i===last ? "highshelf" : "peaking"`, `frequency.value = key`, `Q.value = 1`, `gain` set via `setValueAtTime(value, currentTime + 0.3)`; `preamp.gain.linearRampToValueAtTime(e, currentTime + 0.3)`; updating bands uses `setValueAtTime(value, now + 0.3)` (300 ms ramp). Band keys/values are dB (`[-12..+12]` slider range in UI; presets reach +8 dB).

10 bands (Hz): `60, 170, 310, 600, 1000, 3000, 6000, 12000, 14000, 16000`; preamp 1 for all presets. Preset ids (`module 51814`): `CUSTOM, DEFAULT, CLASSICAL, CLUB, DANCE, BASS_BOOST, BASS_AND_TREBLE_BOOST, TREBLE_BOOST, SPEAKERS, LARGE_HALL, CONCERT, PARTY, POP, REGGAE, ROCK, SKA, SOFT, SOFT_ROCK, TECHNO` (19). `CUSTOM` and `DEFAULT` are flat zeros. Non-flat presets (`layout` fmt L16741-17046):

| Preset | 60 | 170 | 310 | 600 | 1k | 3k | 6k | 12k | 14k | 16k |
|---|---|---|---|---|---|---|---|---|---|---|
| CLASSICAL | -0.5 | -0.5 | -0.5 | -0.5 | -0.5 | -0.5 | -3.5 | -3.5 | -3.5 | -4.5 |
| CLUB | -0.5 | -0.5 | 4 | 2.5 | 2.5 | 2.5 | 1.5 | -0.5 | -0.5 | -0.5 |
| DANCE | 4.5 | 3.5 | 1 | -0.5 | -0.5 | -2.5 | -3.5 | -3.5 | -0.5 | -0.5 |
| BASS_BOOST | 4 | 4.5 | 4.5 | 2.5 | 0.5 | -2 | -4 | -5 | -5.5 | -5.5 |
| BASS_AND_TREBLE_BOOST | 3.5 | 2.5 | -0.5 | -3.5 | -2 | 0.5 | 4 | 5.5 | 6 | 6 |
| TREBLE_BOOST | -4.5 | -4.5 | -4.5 | -2 | 1 | 5.5 | 8 | 8 | 8 | 8 |
| SPEAKERS | 2 | 5.5 | 2.5 | -1.5 | -1 | 0.5 | 2 | 4.5 | 6 | 7 |
| LARGE_HALL | 5 | 5 | 2.5 | 2.5 | -0.5 | -2 | -2 | -2 | -0.5 | -0.5 |
| CONCERT | -2 | -0.5 | 2 | 2.5 | 2.5 | 2.5 | 2 | 1 | 1 | 1 |
| PARTY | 3.5 | 3.5 | -0.5 | -0.5 | -0.5 | -0.5 | -0.5 | -0.5 | 3.5 | 3.5 |
| POP | -0.5 | 2 | 3.5 | 4 | 2.5 | -0.5 | -1 | -1 | -0.5 | -0.5 |
| REGGAE | -0.5 | -0.5 | -0.5 | -2.5 | -0.5 | 3 | 3 | -0.5 | -0.5 | -0.5 |
| ROCK | 4 | 2 | -2.5 | -4 | -1.5 | 2 | 4 | 5.5 | 5.5 | 5.5 |
| SKA | -1 | -2 | -2 | -0.5 | 2 | 2.5 | 4 | 4.5 | 5.5 | 4.5 |
| SOFT | 2 | 0.5 | -0.5 | -1 | -0.5 | 2 | 4 | 4.5 | 5.5 | 6 |
| SOFT_ROCK | 2 | 2 | 1 | -0.5 | -2 | -2.5 | -1.5 | -0.5 | 1 | 4 |
| TECHNO | 4 | 2.5 | -0.5 | -2.5 | -2 | -0.5 | 4 | 4.5 | 4.5 | 4 |

Persistence (`Equalizer` MobX model, layout `fmt L17065-17139`, `StorageKeys.EqualizerConfig`): `localStorage["EqualizerConfig"] = { isEnabled, lastPresetId, customPreset: {id, preamp, frequencies:[{key,value}]}, version: "6" }`; version mismatch removes the old value. `loadPresets()` on mount, `changeCurrentPreset`, `changePreamp`, `changeAmp` (any band change copies current preset into `customPreset` with `id: "CUSTOM"`, `lastPresetId: "CUSTOM"`). The availability flag `equalizer.isAvailable` is driven by `playbackController.equalizer.onChange` (the WebAudioPlugin creates `equalizer.value = new ty({graphs, preset})` only when graphs exist for AUDIO/DOWNLOADED_AUDIO; `onChange` fires with `!!e`), so the equalizer is unavailable on Safari/iOS and for HLS-only players. UI settings toggle (`sq` component, layout `fmt L16480-16495`): if enabled → `equalizer.applyPreset(preset); equalizer.enable()`, else `equalizer.disable()`. Settings page toggle text "Эквалайзер" with "Enabled/Disabled" subtitle; presets dropdown lists the 19 localized names.

---

## 4. Player state and queue

### 4.1 Queue data model (`module 28692`, `1424` @ `fmt L3374-3633`)

`PlayerQueue` state: `index` (position in `order`), `prevIndex`, `nextIndex`, `entityList` (`contextEntityPair[]`), `order` (`number[]` of indices into `entityList`), `repeat` ∈ `none | context | one`, `shuffle` bool, `filterParams` `{allowExplicit?}`, computed `prevEntity/currentEntity/nextEntity`, `livePlayableIndex` (index of the last "live" track of a Vibe session; advances when index > livePlayableIndex; shifts on inject/remove).

Functions:
- `setShuffle(true)`: Fisher–Yates shuffle of all indices **excluding the current one**, result = `[order[index], ...shuffled(rest)]`, set order, `index = 0`, `shuffle = true`; `setShuffle(false)`: order = identity `[0..n-1]`, `index = oldOrder[oldIndex]`.
- `createOrder({entityListLength, index, shuffle})`: identity order with `index` if not shuffle; otherwise shuffled-with-current-first order and `index = 0`.
- `createIndex({entityListLength, shuffle})`: `0` if not shuffle, else `Math.floor(random * length)`.
- `inject(pairs, position, silent)`: inserts at `r = order[position]` (or after last / before first for out of range), remaps `order`, shifts `index` if `index >= position`, shifts `livePlayableIndex` if `position <= livePlayableIndex`.
- `remove(positions)`: adjusts index/livePlayableIndex, clamps.
- `hide(positions)`: marks `entity.hidden = true`, shifts livePlayableIndex by hidden items before it (queue UI hides tracks).
- `isOnLastIndex()`, `moveIndexForward/Backward` (bounded), `updateFilterParams` merges.

`setupQueue({entitiesData, queueParams})` (`Q.setupQueue`, `1424` @ `fmt L845-897`):
1. Context must be current (`ensureCurrentContext` else `StaleContextException`), entities from `entitiesData` or context.
2. Start index priority: `queueParams.entityId` match in entityList → `queueParams.index` → `context.resumeFromIndex` (album `resumeFrom` trackId) → `createIndex` (random if shuffle).
3. `createOrder({entityListLength, index, shuffle})`.
4. `loadStartWindowIfNeeded` (±`setupQueueWindowSize=80` around start) via `entityLoader.loadEntitiesInWindow`.
5. `findPlayableIndexInStartWindow` (skips unloaded placeholder pairs only) → if none, throw `NoPlayableEntityException` with `startWindow`.
6. `setupQueueWithBatch`: shuffle, repeat = `resolveQueueModes` (context initial repeat/shuffle; e.g. Vibe context overrides `{repeat: context, shuffle: false}` via `resolveInitialQueueModes`; `canShareQueueModesWith` controls whether modes carry between contexts; `resolveRepeatMode` clamps to `context.availableRepeatModes`), entityList, order, `prevIndex/nextIndex` via `I()` (playable predecessor/successor with repeat CONTEXT wrapping), `livePlayableIndex = index`.

Lazy loading (`O` entity loader, `1424` fmt L553-840): `loadEntitiesInWindow({indexes, order, contextEntityPairs, windowSize})` collects up to `windowSize=30` (config `windowSize:30`) unloaded (`Unloaded` type or `loadEntityMeta`) pairs backwards and forwards (plus wrap-around when repeat=CONTEXT), `entityProvider.loadEntities` fetches metas, replaces placeholders; `hasUnloadedInCloseArea` checks ±12. `entityProvider` (`se` in layout) uses `tracksResource.getTracksMeta({trackIds, withProgress:true, withMixData})` (or clips resource); `loadEntities` chunked (`windowSize` / `requestTrackChunkSize` in downloads).

Navigation (`queueController Q`, `1424` @ `fmt L947-1159`):
- `moveForward(method = MOVE_FORWARD)`: `target = index+1`; `beforeFindPlayableEntityIndex` hook; `entityLoader.findPlayableEntityIndexInQueue({direction: Forward, canBePlayed({index, entityChangeMethod, filterParams})})` skips entities that report `!canBePlayed` (e.g. non-playable/disliked/region-locked) and loads unloaded ones on the way; if found → `beforeEntityChange` hook, `lastChangeMethod = method`, update indexes; if none → `afterContextEnd(method)` (for Vibe this refills via `/tracks`; for normal context playback stops with `{cause: ENTITY_CAN_NOT_BE_PLAYED}`).
- `autoMoveForward()`: on `playerState.event === SHOULD_AUTOMOVEFORWARD`, target `index+1`; **repeat ONE or single-track repeat CONTEXT** → `play()` the same track again (no queue move); repeat CONTEXT and on last index with length > 1 → target 0; if no next playable entity → `afterContextEnd(AUTO_MOVE_FORWARD)`.
- `moveBackward()`: target `index-1`; skips to previous playable; if none returns `ENTITY_CAN_NOT_BE_PLAYED`. At the `Playback.moveBackward()` level (`1424` fmt L3092-3109): if `progress.position > 5` (`ei = 5`) and not `restartCurrentTrack:false` and no pending burst → `setProgress(0)` instead of moving; otherwise move backward.
- `setIndex(e)` (jump in queue): if shuffle → recreate order/current-index mapping; `SET_INDEX` navigation with playable scan from e forward; if none → `afterContextEnd(SET_INDEX)`.
- `toggleShuffle()/setShuffle(bool)`, `setRepeat(mode)` (with mode clamp per context; triggers load if CONTEXT), `updateFilterParams` (e.g. `allowExplicit`), `inject/injectNext/injectLast`, `remove/removeByEntityIds`, `hide/hideByEntityIds`, `findPositionsByEntityIds`.
- **Burst debounce** (skip spam, experiment `WebNextEnableSkipDebounce`): `burstDebounceConfig = {delay:300, burstWindowMs:1000, burstThreshold:3, burstExitIdleMs:1200}` (`1424` fmt L1950). On manual MOVE_FORWARD / DISLIKE_MOVE_FORWARD / MOVE_BACKWARD entity changes, `burstDebounce.invoke()` delays actual `play()` by 300 ms; three skips inside 1 s coalesce; `isPendingBurstDebounce` is checked by pause/togglePause and moveBackward so the burst cancels correctly.
- Persistence (`layout` fmt L18273-18395, 18441-18451): `ymPlayerRepeatMode`, `ymPlayerShuffle`, `ymPlayerVolume`, `ymPlayerPrevVolume`, `ymPlayerQuality`, `crossFadeMode` (all 365 d). On context change, repeat/shuffle are re-applied from storage (`t.setRepeatMode(e); t.setShuffle(r)`). Change listeners persist them back.
- Context `availableActions` (layout `fmt L10429-10575`): `moveBackward` true if a previous non-hidden playable entity exists (or repeat CONTEXT), `moveForward` true if next exists (or repeat CONTEXT) and not loading Vibe and not generative context; `shuffle` false in Vibe/generative and for some entity types; `repeat` false for Vibe when `isVibeRepeatEnabled` is false? (official main passes `isVibeRepeatEnabled: true`), disabled repeat ONE/CONTEXT on Vibe auto-coerced (`repeat CONTEXT → ONE` for Vibe, `shuffle` forced off); `speed` as in §3.3. On a track change, `repeat`/`shuffle` state is coerced with `toggleShuffle()`/`setRepeatMode(NONE)` if the new context does not allow them.

### 4.2 Playback/end-of-track state machine

Per track:
1. `entityChange` (next/prev/jump/auto/restore) → `beforeEntityChange` hooks (Plays sends end-play of previous; Vibe stores deferred SKIP; Autoflow?) → `currentEntityHandler` (`1424` fmt L2825-2849): resets `mediaElementErrorReloadCounter`, assigns `playId`, `listenQueueStateChange` is false during context setup so no duplicate play; otherwise (unless burst debounce pending) `play()`.
2. `play()`: `beforeEntityPlayingProcessStart` (Plays: `sendStartEntityPlay`, clears periodic timer; Telemetry; TotalPlayedTime clears time stages) → `getMediaSource` (status `loadingMediaSource`) → `beforeMediaStartPlaying` (Vibe sends `radioStarted`/`trackStarted`; WebAudio applies fade/smart preview; Play plugin sets start timestamp; Metrics) → `corePlay` (status `buffering`) → core `playing` event → status `playing`, event `Playing` → `afterMediaStartPlaying` (Vibe feedback, TotalPlayedTime stage PLAYING, ErrorAutoSkip reset, etc.).
3. Progress: core `update_progress` every `timeupdate`/`durationchange` → `playerState.progress = {duration, position, loaded, remainingBufferedTime, playId?}` and event `UpdatingProgress`; UI syncs position/duration; `MediaSession.updatePositionState` on each `UpdatingProgress`.
4. Seek: `setProgress` (UI/keyboard/MediaSession "seekto"): if status IDLE → store `entity.positionSec = e`, `lastSeekPosition = e`, progress.position = e; else `currentMediaPlayer.setProgress(e)` (HTML core clamps to `duration - 0.01`; Yasp same + telemetry) → core `seeking` event → `Seeking`, `seeked` → `Seeked`; `lastSeekPosition` updated. Keyboard: ←/J and →/L `slideBackward/Forward(2)` seconds (main player shortcuts; trailer shortcuts use 1 s); `moveBackward` restart threshold 5 s. `Playback.slideForward(s)`: `min(position + s, duration)`; `slideBackward`: `max(position - s, 0)`.
5. Pause/resume: `pause()` only if status PLAYING; `resume()` only if status ≠ PLAYING; `togglePause()`: IDLE/STOPPED/ENDED → `play()`, MEDIA_ELEMENT_ERROR → `reload()`, else pause/resume. Each runs `beforeMediaPause/afterMediaPause` or `beforeMediaResume/afterMediaResume`; player events `Paused`/`Resumed`; `ContinuePlaying` syncs progress; Media Session updates playbackState.
6. End: core `ended` → `afterMediaEndPlaying` (Plays may send end play for repeat ONE/single-track CONTEXT; TotalPlayedTime NOT_PLAYING) → event `Ended`, status `ended`, event `ShouldAutomoveForward` → queue controller `autoMoveForward()` (repeat ONE / single-track CONTEXT → `play()`; repeat CONTEXT last → index 0; else next playable; none → `afterContextEnd(AUTO_MOVE_FORWARD)` → Vibe refill or stop).
7. Stop: `stop({triggerAfterMediaEndPlaying=true})` → core stops (Yasp `yaspReleaseSrc`; HTML removes src) → status `stopped`, event `Stop`, optional afterMediaEndPlaying. `interrupt()` stops without afterMediaEndPlaying and fires `afterMediaInterrupt` (used for lockscreen/OS interruption/adverts).
8. Error: see §2.8.
9. Context switch (`playContext`): if the context differs (type/id/entity list differ, or current index invalid): `stop({triggerAfterMediaEndPlaying:false})` → `setContext` → `setupQueue` → `play()`. If the same context is already playing: `queueParams.index/entityId` → `setEntityByIndex`, otherwise `togglePause()`. Dedupe of concurrent identical `playContext` requests by `getPlayContextRequestKey` (`JSON.stringify({contextType, contextId, loadContextMeta})`). `setContext` loads context meta (if requested), cancels burst debounce, disables `listenQueueState`, assigns context, `afterContextSet`, `setupQueue`, `applyInitialProgress(progress)` if provided (Ynison restore), `afterSetupQueue`; a stale context is rolled back to `lastStableContext` (`StaleContextException`).

### 4.3 Scrobbling, listening progress and history

**Plays** (`PlaysPlugin rt` layout `fmt L11597-11776`, service `a5` `fmt L10979-11408`, gateway `a9` `fmt L11568-11575`, resource `module 81110` in `9673` @23272):

- Endpoint: `POST {api}/plays?clientNow=<ISO8601>` with JSON `{ plays: [PlayData, …] }`; resource params include `client`, `device`, `language`, `oauth`, `multiAuthUserId` (→ headers).
- When plays are sent (`PlaysPlugin` taps): `beforeEntityPlayingProcessStart` → `sendStartEntityPlay` (creates a START play, clears periodic timer); progress heartbeats: every `storePlaysProgressIntervalMs` (default 10,000 ms; trailer 5,000 ms) `createProgressPlay(...)` (playType PLAYING, `changeReason: IN_PROGRESS`) is **stored** in IndexedDB (`music_plays_1.0.0`, max stored `limitOfSendingPlaysData = 25`, `storePlaysData`, removed after successful send) and sent periodically every `periodicSendIntervalSeconds = 30` (`enablePeriodicSendPlays`/`enablePartialPlayReporting`; partial report every 2 s calls `sendPartialPlayReport`); `afterMediaEndPlaying` → `sendEndEntityPlay` only when repeat ONE or single-track repeat CONTEXT (otherwise the ordinary END is detected on next entity/context change); `afterError` (GetFileInfo/player errors) → `sendEndEntityPlay`; `beforeEntityChange` → `sendCurrentEntityEndPlay`; `afterContextEnd` → `sendEndEntityPlay`; `beforeContextSet` → `sendCurrentEntityEndPlay`; `afterMediaInterrupt` → `finalizeInterruptedPlay`; `beforeDestroy` waits for in-flight send; on plugin start, stored plays are resent (`sendStoredPlaysData`).
- On `moveForward`/`moveBackward`/`setIndex` etc. the end reason is derived (`a$`, `fmt L10893-10928`): `finish` (AUTO_MOVE_FORWARD or END), `skip` (MOVE_FORWARD / ERROR_MOVE_FORWARD / DISLIKE_MOVE_FORWARD when not disliked), `dislike` (… when `wasDislikedOnChange`), `back_skip` (MOVE_BACKWARD), `in_progress` (interrupt, progress heartbeat, no end hook), `other_track` (context switch, set_index default).
- Play data fields assembled by middleware pipeline (`fmt L10740-10978`): `playId`, `from`, `trackId` (or `generativeStreamId` for generative contexts), `albumId`, `context` (context type; "radio" for Vibe; "search"/"other" for Various), `contextItem` (context meta id; playlist `uid:kind`; Vibe `seeds.join() || stationId`), `playlistId`, `timestamp` ISO, `totalPlayedSeconds`, `endPositionSeconds`, `trackLengthSeconds`, `changeReason`, `seek`, `pause`, `startTimestamp`, `maxPlayerStage` (`PREPARE`/`PLAY`), `isRepeated`, `isLivePlayableIndex`, `radioSessionId`, `batchId`, `isFromAutoflow`, `isFromPumpkin`, `smartPreview`, `fromCache` (url starts with `blob:`), `isRestored`, `audioAuto:"none"`, `audioOutputName:"Динамик"`, `audioOutputType:"Speaker"`, `utm` link fields, optional `fadeMode` / `expectedTrackLengthSeconds` / `startPositionSeconds` (experiment `WebNextEnableSendFadeFieldsInPlays`), and original Vibe source context (experiment `WebNextEnableSendOriginalContextInVibePlays`). `aL` snaps `totalPlayedSeconds`/`endPositionSeconds` to track length when within 0.5 s; radio context sets `endPositionSeconds = totalPlayedSeconds`.

**Position restore (`rememberPosition`)** (`ContinuePlayingPlugin rv`, layout `fmt L12198-12333`; resource `streams/progress/sync` in `9673` @18759 / `3594` @124078):

- Only for entities with `meta.rememberPosition === true` (audiobooks) and authorized user (`isEnabled`), without being a generic generative context.
- `POST {api}/streams/progress/sync` JSON `{ lastSyncTimestamp: <ISO>, trackStreams: [{ trackId, positionSec, trackLengthSec, finished, timestamp: <ISO> }] }` (duration/position floored to whole seconds, single-element array).
- Triggers: pause, stop, `beforeEntityChange`, seek (immediately updates entity position, sends at next pause/stop/30 s), while playing a 30 s timer (`setTimeout(..., 30000)`), finish (`finished:true`, `position = duration`). `lastFinishedSyncPlayId` prevents duplicates.
- State update: on finished → `meta.streamProgress = {endPositionSec: 0, everFinished: true}`, `entity.everFinished = true`; otherwise `endPositionSec = position` (and `streamProgress.everFinished` preserved).
- On current-entity change: if `rememberPosition` and `isTrackMeta`: `entity.positionSec = entity.everFinished ? streamProgress.endPositionSec : (lastSeekPosition ?? streamProgress.endPositionSec)`. Restored contexts also get initial progress via `applyInitialProgress({position, duration, loaded})` which sets `entity.positionSec/lastSeekPosition` while status IDLE.
- `beforeEntityChange` also checks `checkBeforeProgressSync` (sends current position if playing) so accidental close loses at most one sync.

**History**: there is no local play-history list in the player; user-visible history is server-side (`/music-history` from plays). Queue UI (`PlayQueue` model, `540` fmt L11014-11113) builds a view of max 125 tracks before and up to 125 after the current index (Vibe: only 1 after) from `entityList`/`order`, skipping hidden tracks, plus separators/context blocks — not a separate queue.

### 4.4 Cross-device sync (Ynison)

- Connection (`9622` @4xxx, `layout` fmt L16577-16646): WebSocket connector with `redirectorConnectionConfig {protocol:"wss://", host:"ynison.music.yandex.ru", path:"/redirector.YnisonRedirectService/GetRedirectToYnison"}` then hub `hubConnectionConfig {protocol:"wss://", path:"/ynison_state.YnisonStateService/PutYnisonState"}` (v2: `/ynison_state.v2.YnisonStateService/PutYnisonState`), headers `Ynison-Device-Id`, `Ynison-Redirect-Ticket`, `Ynison-Session-Id`, `Ynison-Device-Info` (@75-78); reconnect timeout 2000 ms, 2 attempts, history 100. Disabled when `WebNextYnisonEnabled` is off, unauthorized, or free user; connect initiated with OAuth + multiAuthUserId, on `visibilitychange` when not hidden, and when active device changes; device title from `ynison.desktop-device-title` with hostname.
- Outgoing commands (layout `fmt L14541-14628`): `sendPlayerStateCommand({data: {update_playing_status: {playback_speed, progress_ms, status, timestamp_ms, …}, version}})` on status/playing/seek events; `update_queue` (entity list, order, index, filters, `wave_queue` for Vibe) on queue/context changes; `update_options {repeat_mode, shuffle, playable_indices}` on repeat/shuffle; initial connect state includes `player_state`/`device`/`version {action_timestamp_ms, revision}`.
- Incoming (`applyYnisonDiff`, layout fmt L12900-13400): applies playable list/entity list/order/index/repeat/shuffle/status/progress/speed, `changeEntityInCurrentContext`; `stopOnActivityLoss` (experiment `WebNextYnisonActivityInterception`) → `setEntityByIndex(index, true)` then stop; `interceptActivity()` / `becomePassive()` take/release active device; passive device does not play; inactive timeout 600 s / check 30 s (or experiment metadata `inactiveTimeoutSec`/`inactiveCheckIntervalSec`) calls `becomePassive()` only when paused; if not active and another device starts playing (`!paused`) → `interceptActivity()`. `WebNextYnisonRestoreMusicAsVibe` restores an empty/non-music queue as a Vibe context with default seed.
- Ynison feedback/metrics plugin `iK`/`iL`/`iu`; `WebNextYnisonV2` selects controller variant.

### 4.5 Autoflow at end of context

`AutoflowPlugin iB` (layout, raw ~349000): when a normal context ends (`afterContextEnd`) and autoflow is enabled (`isAutoflowEnabled = K && !isOfflineModeEnabled`, K = authorized non-free-web), it derives seeds from the finished context (playlist `playlist:<uid>_<kind>`, album/various: if single track `track:<id>` else `overrideAutoflowSeeds`), builds a Vibe context `{type: Vibe, meta:{id: hash(seeds)}, seeds, from: "<platform>-radio-<contextType>-autoflow", includeTracksInResponse:true, parentContext, interactive:false, queue: last-2-played}` and calls `playContext({context, loadContextMeta:true})` — this is the "Волна продолжает" behavior after finishing a queue.

### 4.6 Keyboard shortcuts / other desktop behavior

Shortcuts registry (`module 59399`, layout raw 72865-75305, shown in settings `page…js` @34519): `K` toggle play, `M` toggle mute, `↑`/`↓` ±0.05 exponent volume, `F` like, `D` dislike, `N` next, `P` prev, `→`/`L` slide +2 s, `←`/`J` slide −2 s, `R` repeat, `S` shuffle, `W` fullscreen player, `Escape` close. Repeats allowed for volume/next/prev/slide. `SingleTabPlaybackPlugin rP` (layout fmt L12585-12615): BroadcastChannel `"ya_music_playback"`; another tab receiving START with a different stream id while playing → `pause()` (multiple windows dedupe). `p.window` never renders multiple windows in desktop (single BrowserWindow), but the same channel is used by browser tabs.

No sleep timer (see §1.10). Close behavior: main closes/quits as described in `01-shell-os-auth.md`; playback continues in hidden window while `state.player.isPlaying` on Windows/Linux (hide instead of quit), on macOS close hides window.

---

## 5. Lyrics

### 5.1 Endpoints and availability

Resource `TracksResource.getLyrics` (`3594` @19789):

```
GET {api}/tracks/{trackId}/lyrics?sign=<base64(HMAC-SHA256(secretKey, trackId+timeStamp))>&timeStamp=<unix seconds>&format=TEXT|LRC
```

- `sign` (`540` @ fmt L11119-11130, raw 249k): `i = Math.floor(Date.now()/1000); data = trackId + i; sign = createHmac("sha256", secretKey).update(data).digest("base64")` — **standard base64 with `=` padding, not stripped** (unlike `get-file-info`); `timeStamp = i`, `trackId`, `format` (`enum 35301`: `TEXT`, `LRC`, `RICH_JSON`). Secret key is the same platform key as §3.2 (`(0, s.Ef)(config, platform)`).
- Response (consumed in `540` fmt L11196-11218 & L14017-14046): `{ downloadUrl, major, externalLyricId, lyricId, writers[] }` (also `lyricId` number, `major {id, name, prettyName}`). `downloadUrl` is then fetched by `prefixlessResource.getLyricsText(url)` — plain `GET` of the absolute URL with headers excluded (`3594` @5613), returned as text (no auth/retry headers).
- Availability: track meta has `lyricsAvailability` ∈ `NONE | TEXT | SYNC` (mapped in track model to `lyricsInfo.hasAvailableTextLyrics`, `hasAvailableSyncLyrics`). `isLyricsAvailable = hasLyrics && user.hasPlus && !offlineMode && !content-restricted`; `isSyncLyricsAvailable = isPlusSubscribed && hasSyncLyrics && !offlineMode && !content-restricted` (`219-fb96…js` @18155). The fullscreen "lyrics" button calls `showSyncLyrics()` in split mode; `isSyncLyricsMode = mode===SYNC_LYRICS && entityMeta.isSyncLyricsAvailable`; track page shows text lyrics modal (`trackLyrics` model) when `track.isLyricsAvailable`.
- Analytics: `sendViews` → `POST {api}/lyric-views` JSON `{lyricViews:[{id: uuid, trackId, majorId, lyricId, externalLyricId, lyricFormat: "LRC"|"TEXT", albumId?, playlistId?}]}` (`module 10621`, `3594` @16378; callers `540` fmt L11277-11301, L14047-…). Fired after the first active line is visible twice while `document.visibilityState === "visible"` (sync lyrics, `6076` raw 148799-148900, `hasLyricsViewed` flag) or when the text modal opens (`trackLyrics.sendViews`). No retry; failures logged only.

### 5.2 LRC parsing algorithm (`540` fmt L11225-11275, raw ~250k; exact code reimplemented from `lrc-parser` style helper)

```
input.split("\n")
tsRe     = /\[(\d*:\d*\.?\d*)\]/
lineRe   = tsRe + /(.+)/
1. While lines at the top do NOT match lineRe (and are non-empty): collect them as metadata.
   Remove them from the list. Each metadata line: strip leading/trailing, strip outer brackets "[…]",
   split on ": " → object[key] = value (stored on `scripts` object; not used by lyrics UI).
2. Keep only lines matching (lineRe | tsRe) and non-empty.
3. For each line i with next line i+1:
     m = lineRe.exec(line); n = next ? tsRe.exec(next) : null
     start = toSeconds(m[1]); text = m[2] || ""; end = n ? toSeconds(n[1]) : undefined
     push { start, text, end }
4. toSeconds("mm:ss.xx"): split ":"; minutes = parseInt(part0)||0; sec = parseFloat(part1)||0;
     return minutes > 0 ? parseFloat((minutes*60 + sec).toFixed(2)) : sec
5. Result mapped to SyncLyricsLine { text: text.trim(), fromSec: start, toSec: end }
   (toSec is `maybe(number)` — undefined for the last line; lines that fail parse are dropped entirely)
```

On parse errors → `[]` (loadingState still RESOLVE → `hasInvalidLyrics` when lines empty). `SyncLyrics` model (`540` fmt L11147-11305): `{lines, major, writers, lyricId, externalLyricId, currentTrackId, hasLyricsViewed, isVisible}`, views `startSec = lines[0].fromSec`, `endSec = lines.at(-1).toSec`, `hasWriters`, `hasInvalidLyrics`. `getData(trackId)`: PENDING, guard `currentTrackId` against races, getLyrics(LRC) → `downloadSyncLyrics(downloadUrl)` → RESOLVE or REJECT (clears currentTrackId, logs error). `TextLyrics` model (`fmt L13981-14060`): `getLyrics(trackId)` → getLyrics(TEXT) → `downloadLyrics` sets raw `lyrics` string; `lyricId`, `externalLyricId`, `major`, `writers`.

### 5.3 Sync playback / UI behavior

- Active line (`getActiveLineIndex(progressSec)`, `540` fmt L11189-11195): if `startSec && t < startSec` or `endSec && t > endSec` → null; else first line where `toSec === undefined ? t >= fromSec : (t >= fromSec && t <= toSec)`; if none → null. Line intervals are half-open-ish inclusive on both ends; adjacent lines are contiguous because `toSec = nextFromSec`.
- Viewer state machine (`6076` @147662-151300): `INTRO` (before first line start), `PREPARE` when `startSec >= 3 && startSec - t > 0 && startSec - t <= 3` (countdown `ceil(startSec - position)` shown), `PLAYING`, `OUTRO` after `endSec`. Auto-scroll: `slideTo(0)` in INTRO/PREPARE, `slideTo(activeLineIndex + 1)` when active line non-null, `slideTo(lines.length)` in OUTRO. Clicking a line seeks to `line.fromSec + 0.01` (`setProgress`) when scrolling is enabled. Keyboard `J`/`L`/`←`/`→` toggles scrolled lyrics mode. Word-level/karaoke sync is **not** implemented: the line model has only `{text, fromSec, toSec}`; `RICH_JSON` format exists in the enum but is not requested by the lyrics code.
- Text lyrics UI: track page block (`6076` @34761) with "Текст" title, 4-line clamp + "Читать далее" modal (`trackLyrics` model, `getLyrics` called when modal opens and track has `isLyricsAvailable`); shows writers (authors) and source (`major.prettyName`). Sync lyrics fullscreen view shows footer with `hasWriters` ("Авторы: …") and source. Errors show the standard notification toast ("error-messages.error-during-action").
- Fullscreen player split modes (`FullscreenPlayer` model `540` fmt L11305-11350): `mode` ∈ `syncLyrics | playQueue`; `showSyncLyrics()` sets mode + visible + opens fullscreen player modal; `hideSyncLyrics()` resets; `showFullscreenPlayerModal()` only opens the modal. `isSplitMode` drives the two-pane layout.
- Fallback: **none**. No LRCLIB, Genius or other external lyrics request exists in the 5.133.2 desktop chunks (`grep -rli 'lrclib'` across `extracted-5.133.2` → 0 hits). If a track has no lyrics (or user is not Plus / offline), the lyrics entry is unavailable/hidden.

---

## 6. Media integration

### 6.1 Media Session (renderer, browser API only) — `layout` `rl` class, `fmt L11969-12150`, raw 270811

- Support check: `"mediaSession" in navigator && "MediaMetadata" in window`.
- Metadata (`prepareMetadata`): `{title: meta.title, artist: artists.map(a => a.name).join(", "), album: album/albums[0].title, artwork: [ {sizes: "<s>x<s>", src: "https://" + coverUri.replace("%%", "<s>x<s>"), type: "image/jpg"} for s in [40,50,80,100,200,300,400] ]}`; Safari doubles sizes (`2s x 2s`); `blob:` URLs passed through. `updateMetadata` sets `navigator.mediaSession.metadata = null` first and then assigns `new MediaMetadata(meta)` (forces OS refresh). For tracks `coverUri` is `meta.coverUri`; for other entities `imageUrl`.
- Playback state (`updateMediaSessionPlaybackState`): status `paused | stopped | ended | idle` → `"paused"`; `playing | buffering | loadingMediaSource` → `"playing"`. (No `"none"`.)
- Position (`updatePositionState`): if `at(currentEntity.entity)` is true (the helper used by the app to mark non-progress entities such as radio/generative streams) → `navigator.mediaSession.setPositionState()` (clears position state). Otherwise `duration = finite(progress.duration) ? progress.duration : meta.durationMs/1000`; `position = finite(progress.position) ? min(position, duration) : 0`; calls only if `duration > 0`.
- Events: on current entity change → metadata + position; on status change → playbackState; on crossfade end (`isCrossing` false) → metadata + position; on **every** `UpdatingProgress` event → `updateCurrentEntityMetadata` + `updatePositionState` + (re)register action handlers for `play`, `pause`, `stop`, `seekto`; on current context change → register `previoustrack` and `nexttrack` handlers only when the context's `availableActions.moveBackward/moveForward.value` is true, else `setActionHandler(action, null)`; handlers are updated on those action observables.
- Action mapping (`handleMediaActionEvents`): `play` → `resume()`; `pause`/`stop` → `pause()`; `nexttrack` → `moveForward()`; `previoustrack` → `moveBackward()`; `seekto` → if not a stream, `setProgress(seekTime)` (no clamp by the handler itself; the core clamps).
- Artwork/Now Playing are therefore surfaced through Chromium's Media Session integration (macOS Now Playing panel/Control Center and media keys are handled by Chromium when it sees Media Session). The app itself does not call any native Now Playing API.

### 6.2 Desktop main process (`index.js`, `preload.js`)

- `registerPlayerEvents` (`index.js` @101110): validates `{isPlaying:boolean, canMoveBackward:boolean, canMoveForward:boolean}`; updates `state.player`; on `isPlaying` toggles a `powerSaveBlocker` of type `"prevent-app-suspension"` (so the app is not suspended while music plays); rebuilds the tray context menu.
- Tray (`setupTray` @48437, `trayIcon` @~46k, `createContextMenu$1` @46134): tray icon from `resources/assets/icons` (Linux PNG set, else `.ico`), tooltip = localized product name, single/double click toggles window visibility/minimised state. Tray menu items: Roll-up/Expand window, Check for updates, separator, Play/Pause (label depends on `state.player.isPlaying`, sends `PLAY` or `PAUSE` on `desktop:player:action`), Previous track (enabled `canMoveBackward`), Next track (enabled `canMoveForward`), separator, About submenu (Terms, Recommendation rules, Support chat), separator, Quit. `updateTrayMenu` is called on player state changes, window show/hide/minimize/maximize, toggle visibility.
- No `globalShortcut`, no `MediaPlayPause`/`MediaNextTrack` registration, no MPRIS, no macOS `MPNowPlayingInfoCenter`/`MPRemoteCommandCenter`, no `Notification` on track change, no window title update (title stays the product name; only the document title comes from page metadata/SEO, not now-playing).
- BrowserWindow: single window, `autoplayPolicy: "no-user-gesture-required"` (playback may start without a user gesture), `webSecurity`, `sandbox`, `contextIsolation` on. No custom media protocol; streams load directly over HTTPS from Yandex CDN (the renderer `crossOrigin="anonymous"` audio element). `webRequest.onHeadersReceived` only adjusts CORS/CSP/frames headers for yandex/metrika domains (see `01-shell-os-auth.md`).
- Offline/downloads: downloader runs in the renderer via resources and IndexedDB/files, not in main (apart from offline sync cron jobs).

---

## 7. Wave / Vibe playback

### 7.1 Context model and seeds

Vibe is a Sonata context of type `Vibe` (`es.K.Vibe`), data shape:
`{ type:"vibe", meta:{ id: String([...seeds].sort()), session, sessionTracks, stream?, streamEpisodeId?, allowExplicit, parentContext, ... }, seeds:[…], from, utmLink, includeTracksInResponse, interactive, cloneSessionId?, queue?, timeOfLastInteractionWithVibe? }`. The context id is the **sorted seed list stringified** (`module 80989 f = e => String([...e].sort())`, `2591` @22285). `from` is an analytics string; for autoflow it is `<platform>-radio-<contextType>-autoflow` (layout raw ~349000); for user "Моя волна" it is built from page/block `from` code.

Seed constants (`module 90420`, `2591` @24112): default `user:onyourwave` (`M1`), `N7 = "user"`, `UM = ["activity"]`, `q7 = "multivibe"`, `yx = "diversity:reshuffle"`. Vibe wheel default seeds bundled as fallback (`540` raw 270450-273000): `activity:wake-up`, `activity:road-trip`, `activity:work-background`, `activity:workout`, `activity:fall-asleep`, `mood:energetic`, `mood:happy`, `mood:sad`. My Wave screen calls `playContext({contextData:{type:Vibe, meta:{id: hash(seeds)}, seeds, from, includeTracksInResponse:true, interactive:true, ...}})` (`layout` raw 59117; `collection/vibes/page` raw 31897; `myvibe`). `beforeInject` for Vibe calibrates inserted tracks position (`layout` fmt L7024-7052): when adding tracks from another context (e.g. "play next" while Wave is active) into a Vibe queue with `useWaveQueue`, the position is clamped to `livePlayableIndex + 1 + (#sourceContext items after livePlayableIndex)`; injected non-Vibe entities get `batchId = "user-queue-<trackId>-<Date.now()>"` and `radioSessionId = current session id` (`fmt L7053-7067`).

Vibe reset: `vibeReset` action (`540` raw 260724) → `rotorResource.waveLastReset()` → `POST /rotor/wave/last/reset`; if result == `ok` (`76978 J.OK`) sets meta `{name:"", seeds:["user:onyourwave"]}`. `loadContextMeta` of the Vibe context: if `cloneSessionId` → `addClonedSession`; then `getLoadContextMetaRequest` → `needToReset ? defaultSessionNew : cloneSessionId ? sessionClone : sessionNew`.

### 7.2 Rotor / wave endpoints (`module 34405` in `3594`, raw 56624-60200)

All requests carry the standard headers plus `createSessionRequestHeaders`: `X-Yandex-Music-Content-Type: <contentType>` when set (content restriction mode `adult`/`child`), `X-Yandex-Music-AI-Content-Rate: reduced` when `aiContentReductionEnabled` (user setting).

| Operation | Request | Body |
|---|---|---|
| new session | `POST /rotor/session/new` | `{seeds, queue, includeTracksInResponse, trackToStartFrom, clientRemoteType, incognito, child, allowExplicit, aliceExperiments, djData, useIchwill, includeWaveModel, interactive, sessions:[{sessionId, seeds, feedbacks}]}` (mapped helper `s`) |
| clone session | `POST /rotor/session/{radioSessionId}/clone` (params `radioSessionId`; `sessionClone`) | same shape minus seeds |
| next tracks (refill) | `POST /rotor/session/{radioSessionId}/tracks` | `{queue, aliceExperiments, djData, useIchwill, feedbacks:[{event,batchId,from}] OR sessions:[{sessionId,seeds,feedbacks}]}` |
| single feedback | `POST /rotor/session/{radioSessionId}/feedback/` | `{event, batchId, from}` |
| batch feedback (one session) | `POST /rotor/session/{radioSessionId}/feedbacks/` | `{feedbacks:[{event,batchId,from}]}` |
| batch feedbacks across sessions (deferred flush) | `POST /rotor/sessions/feedbacks/` | `{sessions:[{sessionId, seeds, feedbacks}]}` |
| last wave | `GET /rotor/wave/last`; reset `POST /rotor/wave/last/reset` | — |
| wave settings | `GET /rotor/wave/settings?seeds=…` | — |
| station info/stream/feedback (Radio) | `GET /rotor/station/{id}/info`, `GET /rotor/station/{id}/stream`, `POST /rotor/station/{id}/feedback?streamId=…` `{type, timestamp}` | used by Radio/generative contexts (`e3`/`e1`), not Vibe |
| combined | `POST /rotor/combined/session/landing`, `/new`, `/{sessionid}/next` | other surface |

Feedback event enum (`module 41747` in `9673` @15499/`layout` raw ~119817): `radioStarted`, `trackStarted`, `trackFinished`, `skip`, `skipFailed`, `like`, `dislike`, `ad`, `jingle`, `unlike`, `undislike`, `combinedQueueStarted`, `playableItemStarted`, `playableItemFinished`, `playableItemSkip`, `playableItemLike`, `playableItemDislike`, … Only Vibe types are used here.

Feedback builder `eS` (layout `fmt L5900-5944`; raw ~119700-120100):
- `radioStarted`: `{event:{type, timestamp: e_(), from}, from}` (no batchId/trackId).
- `trackStarted`, `like`, `unlike`, `undislike`: `{batchId, event:{type, timestamp, trackId}, from}`.
- `trackFinished`: `{batchId, event:{type, timestamp, trackId, totalPlayedSeconds, trackLengthSeconds}, from}` where `trackLengthSeconds = meta.durationMs/1000` (rounded to 3 decimals if fractional) for VibeTrack entities.
- `skip`, `dislike`: `{batchId, event:{type, timestamp, trackId, totalPlayedSeconds}, from}`.
- `batchId` = `entity.data.batchId` if present else undefined; `trackId = eE(entity)` (`layout` fmt L5880-5894): `id = Unloaded ? meta.id : (meta.realId ?? meta.id)` (throws `Can not create trackId for entity` if falsy), and if the meta has `albums[0].id` returns `` `${id}:${albums[0].id}` ``; `timestamp = e_()` = `new Date().toISOString()` (ISO 8601 string; `layout` fmt L5895-5897; dedupe keys use it verbatim).
- UGC tracks (`trackSource` UGC/OWN_REPLACED_TO_UGC or UUID track ids) are never sent for start/skip/etc (`ex(entity)` returns early in `sendFeedback` and `storeDeferredSkip`).
- Dedupe (`eL` key, `eA`/`eI`): key = `${radioSessionId}:${batchId??"no-batch"}:${type(skip/trackFinished→"track-ending")}:${trackId or playable type:id or timestamp}[:${timestamp}]` for like/unlike/dislike/undislike; skip and trackFinished are treated as the same "track-ending" category for dedupe. A feedback is skipped if an equivalent one is already in `historyFeedbacks` or pending `feedbacks`.

Session flow (`sessionController eB` layout fmt L6300-6602, `VibeContext` ~ fmt L6900-7340):
- **Create** (`sessionNew`): params `{seeds, includeWaveModel:true, trackToStartFrom, queue, allowExplicit, includeTracksInResponse, interactive, sessions: deferred.sessionsFeedbacks, ...(aiContentReductionEnabled && {aiContentReductionEnabled:true})}`; `queue` = `eG(queueState, sendCorrectRotorQueueParam)`: if correct-param flag → `eK(entityListIds, index, livePlayableIndex)` = `slice(r, r+2)` with `r = livePlayableIndex ?? index`, i.e. **current + next track ids** (UGC filtered); else last up to 100 "history" ids up to first not-played Vibe track (`eM(...).slice(-100)`). On success: `deferredFeedbacksQueue.commit()` (moves pending feedbacks to history, deletes persisted ones) then `applyNewSession(resp)`: stores `meta.session = resp`, `meta.id = hash(resp.wave.seeds)`, `sessionStore.addActiveSession({session: resp})` (active flags, `lastInteractionTime = Date.now()`). `restoreMethod` ∈ `cloned | restoredToDefaultSeed` (set for clone/reset).
- **Reset / default**: `defaultSessionNew({rotorQueueParam})` → `POST /rotor/session/new` with `seeds:["user:onyourwave"]`, `queue: rotorQueueParam ?? meta.queue`, `includeWaveModel:true`, `allowExplicit`, `includeTracksInResponse`, `interactive:true`, `sessions: preparedFeedbacks.sessionsFeedbacks`; `needToReset` = `(useTerminated && session.terminated) || (not exactly the single default seed && Date.now() - lastInteractionTime >= 32400000 ms)` (`sessionLifeTimeMin: 540` min = 9 h in config; `540` fmt 6146).
- **Refill**: `getEntitiesFromInitialSequence()` maps `session.sequence` to `VibeTrack` entities `{type:"VibeTrack", additional:{from, utmLink}, batchId, radioSessionId, meta:{...track, liked, trackParameters}, fromCurrentContext:true, wasPlayed:false}` and clears `session.sequence`. `getEntitiesFromNextSequence(rotorQueueParam)`: if `needToReset` → `getEntitiesFromDefaultSessionNew(param)` else `getEntitiesFromCurrentSession(param)` → `POST /rotor/session/{radioSessionId}/tracks` with `queue: param`, `feedbacks` (single session) or `sessions` (sendFeedbacksWithTracks), `...aiContentReduction`. On success commit deferred, map `sequence` with the same `eV(...)`, update `session.terminated = resp.terminated`, store `meta.sessionTracks = {...resp, sequence: []}`. `VibeTrack` entity fields read later by plays: `meta.batchId`, `data.radioSessionId`, `meta.liked`, `meta.trackParameters {hue, energy, collectionHue, userCollectionHue}`.

**When feedbacks are sent**:
- `afterMediaStartPlaying` (VibeContext, fmt L6978-6993): if not `isVibeStarted` → send `radioStarted` (await) then `trackStarted` and set `isVibeStarted = true`; else send `trackStarted` (saveFeedbackToHistory = true). `isVibeStarted` resets on context change/new session settings.
- `beforeFindPlayableEntityIndex`:
  - AUTO_MOVE_FORWARD or ERROR_MOVE_FORWARD → `onAutoMoveForward`: send `trackFinished` (`sendWithSessionTracks:true`, save history); then if current index is `len-2` or `len-1` (second-to-last or last) → `loadAndAppendNextTracks(queueParam)` = `sendFeedbacksForInactiveSessions()` then `sessionController.getEntitiesFromNextSequence(param)` then if still current and no refresh pending `injectLast({entitiesData})`; only await on last index (fire-and-forget on second-to-last).
  - MOVE_FORWARD (not DISLIKE_MOVE_FORWARD) → send `skip` (`sendWithSessionTracks:true`); then compute `eN` refill predicate: `useWaveQueue ? !targetIsLast && (targetWasPlayed || hasSourceContext || targetIndex <= livePlayableIndex) : !targetIsLast && targetWasPlayed`; if not satisfied → remove not-played vibe tracks (`removeVibeTracksBeforeMoveForward`) and `loadAndAppendNextTracks`; awaits if current was last. DISLIKE_MOVE_FORWARD sends **no skip** (the dislike feedback was sent separately by the UI) and still refills via the same predicate.
  - MOVE_BACKWARD → remove not-played vibe tracks older than TTL (30 min = `18e5`, fmt L7100), send `skip` for current (save history), no refill.
  - SET_INDEX → send `skip` (`sendWithSessionTracks:true`), same refill predicate/loading as MOVE_FORWARD.
  - `DISLIKE` from UI (`chunk 467` raw ~56595): on dislike of a Vibe entity → `context.sendFeedback({type: DISLIKE, entity})` (POST `/feedback/` event `dislike` with batchId, trackId, totalPlayedSeconds) then if that entity is current → `moveForward(undefined, DISLIKE_MOVE_FORWARD)`; unlike/undislike and like send `unlike`/`undislike`/`like` feedbacks; likes also call library like API.
- `beforeContextSet` (fmt L6939-6964): store deferred `skip` for the current Vibe entity; flush pending memory feedbacks (`sendDeferredFeedbacks` unless `sendFeedbacksWithTracks`), clear stored feedbacks.
- `afterSetupQueue`: for restored/cloned sessions, store TRACK_STARTED+TRACK_FINISHED for already-played entities (`wasPlayed`) and inject the initial sequence at the end (`injectLast`).
- `setSettings({seeds, queueState, allowExplicit, interactive, from})` (fmt L7103-7145): with `batchFeedbacksOnVibeSettingsChange` → just store deferred SKIP for current, else send SKIP immediately; then `createSessionWithSettings` → `POST /rotor/session/new` with `seeds, queue: eG(...), allowExplicit, includeWaveModel:true, interactive, from, sessions: deferred`, commit deferred, update `meta.allowExplicit/from`; optional `sendRadioStartedOnVibeSettingsChange` resets `isVibeStarted` so next play sends `radioStarted`.
- `onContentRestrictionsChange` → `refreshFutureTracks` (drops unplayed future Vibe tracks, re-requests `/tracks`).
- **Deferred feedback store** (`eq`, `ej`, `eC` classes fmt L6174-6900): memory sessions map (`radioSessionId → {feedbacks, historyFeedbacks, wave, seeds, active, lastInteractionTime, terminated, batchId, pumpkin}`) + optional IndexedDB store `music_deferred_feedbacks_1.0.0` object store `feedback` (keyPath `id`, indexes `radioSessionId`, `createdAt`; max 500 entries; `enableStoredDeferredFeedbacks`, `shouldDeleteDeferredFeedbacksObjectStore`). Persisted feedback id = `eL(radioSessionId, feedback)`. `sessionsFeedbacks` body maps to `{sessionId, seeds, feedbacks}`. `prepareLock` serializes prepare/commit/rollback; claimed ids prevent double-sending. On failure the queue is rolled back to memory.
- `feedbacksController.storeFeedbacksForWasPlayedTracks(list, from)` on restore creates `TRACK_STARTED` + `TRACK_FINISHED` pairs for `wasPlayed` Vibe entities in history (for analytics continuity).
- `sendFeedbacksForInactiveSessions()` sends `sessionsFeedbacks` for inactive sessions (flush on next refill / context switch).

**What plays when buttons are pressed**:
- Home/My Wave "Слушать"/play button: `playContext` Vibe with `seeds:[user:onyourwave]` (or chosen seeds) → new session or (if same context active) toggle pause; if same context and index passed → switch track.
- Vibe wheel activity/mood card: `seeds:["activity:<x>"]` / `["mood:<x>"]`; starts a new Vibe context (new session); `setSettings`-like change when tuning settings in place (`seeds` change, `queue` of last 2 tracks, `allowExplicit`, `interactive`, `from`) with deferred SKIP + new session.
- Track/album/artist/playlist "Волна по …": seeds derived from that entity, e.g. `album:<id>` variants (see `eW`/`iI`/`eG`), same `playContext` path.
- Reset (× on station pill / `vibeReset`): `POST /rotor/wave/last/reset` → default seed `user:onyourwave` (state meta reset; in VibeContext the reset occurs through `needToReset`/`defaultSessionNew` on next refill/context creation).
- Like/unlike/dislike buttons: library like API + Vibe feedback (`like` / `unlike` / `dislike` / `undislike`), dislike also moves forward with `DISLIKE_MOVE_FORWARD` when current; heart toggles are part of the track meta (`isLiked/isDisliked`).
- Next/Prev: `moveForward`/`moveBackward` as in §7.2; skip feedback is sent before navigation; prev stops nothing but sends SKIP for the track being left.

### 7.3 Audio reactivity for Wave/Vibe animation

- `WebAudioPlugin` creates an `AnalyserNode` (`createAnalyzerNode`: `fftSize = 32`, `smoothingTimeConstant = 0`) per media graph when `useAnalyser` (non-Safari/iOS) and media player content type is `AUDIO` (`tv` class, layout `fmt L8251-8287`). `AnalyserPlugin` exposes `analyser.getAverageFrequencies(bands: [{low,high}])` (raw 177857): `getByteFrequencyData(spectrum)`; bin width = `context.sampleRate / bufferLength`; for each band `start=floor(low/binWidth)`, `end=floor(high/binWidth)`; prefix sums of `spectrum[i]/256`; returns `(prefix[end+1]-prefix[start])/(end-start+1)` (average normalized 0..1 per band).
- Vibe animation (`7404.0974d47a589a3a24.js` and `9171.603444516124fc83.js`, `VibeAnimation` component): when WebGL/Worker available (fallback: `<video>` `/media/vibe_animation_fallback/vibe_animation_fallback_<theme>.<mp4|jpeg>` whose `playbackRate = playing ? max(1.5 * trackParameters.energy, 1) : 0.8`), a `VibeAnimation` transfers the canvas to an OffscreenCanvas worker shader (`VibeAnimation` in `7404`). A 60 fps loop (`y.p4` / `y.Rv` ticker `new y.Rv(y.p4, Q)` or similar) calls `analyser.getAverageFrequencies([{low:0,high:250},{low:500,high:2000},{low:2000,high:4000}])` and calls `updateAudioFrequencies({low, middle, high})` on the renderer object; only when `analyser` exists (non-Safari) and only while `isPlaying && isVibeContext` (`B` flag): playback animation via `playAnimation({hue, energy, collectionHue})` vs `idleAnimation()`; `applySettings({hue: trackParameters.hue, collectionHue, backgroundColor: theme===dark ? 0.0705 : 0.9607})`; `updateLayout(isMobile)`; `likeAnimation()` on like (from `useLikeAnimation` hook `(0,E.e)({handleLike, shouldCheckVibeContext:true})`); shader v3 experiment `WebNextShaderV3`; fallback when Worker/OffscreenCanvas unavailable (`z()` on error). The animation is purely client-side visual; it does not alter audio.
- `sonataState` exposes `isVibeContext`, `isPlaying`, `contextId/contextType`, `entityMeta` (with `trackParameters` hue/energy) to the UI; `window.sonataState` and `window.sonataPlaybackStates` are exposed in the renderer for debugging when enabled (`layout` fmt L18007-18026).

---

## 8. Comparison with Blood and concrete gaps / recommendations

### 8.1 Blood current state (as of this review)

- `audio.blood`: one `AVPlayer` + one `AVPlayerItem` created from the stream URL via `Av.init_url`/`replace_item`; state `Player {url, current_s, duration_s, playing, volume (default 0.80), speed (clamp 0.5–2.0), ready, error, track_id, failed, seeking, seek_wait}`. `open_at` closes the previous player, rejects non-`https://` URLs, sets volume, applies `seek` before `play` if `start_s > 0.5`, `play()` then `set_rate(volume?)`, `pause()` otherwise. `poll()` each frame: `item.status == 2` → failed; `== 1` → ready; duration from `CMTime` clamped `<86400`; current time guarded during seek (`|cur-target|<1.5` or 120 frames). `is_finished = ready && !seeking && duration>0.05 && current >= duration-0.12`. `take_failure()` returns error string once.
- `net.blood` `file_info_endpoint`: codecs `"mp3,aac-mp4,aac"` + quality `nq` (normal), `"flac,flac-mp4,mp3"` + `lossless` (lossless), `quality lq` (efficient), transport `"raw"`; sign = HMAC-SHA256(DESKTOP_SIGN_KEY=`kzqU4XhfCaY6B6JTHODeq5`, `${ts}${trackId}${quality}${sign_codecs}${transport}`) base64 with all `=` stripped; endpoint `/get-file-info?ts&trackId&quality&codecs(comma)&transports&sign`. Headers: `-A YandexMusicDesktopAppWindows/5.95.0`, `Yandex-Music-Client: YandexMusicDesktopAppWindows/5.95.0`, `Accept-Language: ru`, OAuth in curl `-K` config. `JOB_STREAM` tries up to 3 attempts (requested quality twice, then NQ fallback), parses `result.downloadInfo.url`/`urls[0]`, `quality`, `codec`, `bitrate`; label `"quality · codec · bitrate kbps"`; badge FLAC/LQ/HQ. `JOB_WAVE_START` → `POST /rotor/session/new {seeds:[seed], queue:[], includeTracksInResponse:true}`; `JOB_WAVE_MORE` → `POST /rotor/session/{id}/tracks {queue:[<all non-empty ids in queue>]}`; parsing only `result.sequence[].track` and `result.radioSessionId`. `JOB_DISLIKE_TRACK` posts library dislike; `JOB_LIKE_TRACK` posts library like.
- `app.blood`: `start_stream` closes player immediately, sets loading, requests JOB_STREAM; on reply opens at `resume_stream_s`/`resume_stream_play`; quality modes 0/1/2 persisted in settings file; changing quality calls `restart_stream_keep_position`; `toggle_play`, `next_track`, `prev_track` (restart if >3 s), `auto_next` (shuffle order/repeat 0/1/2; queue end: pause+seek(0), or if `wave_active` set `wave_pending_next` and request more); wave prefetch when `queue_index + 2 >= queue.len()`; `dislike_current` local toggle + library dislike; no plays/scrobble/progress-sync/lyrics/equalizer/crossfade/prefetch/now-playing/media keys/tray/sleep timer/position restore; `Player.poll()` drives `is_finished() -> auto_next()`.
- UI (`screens.blood`): 3 quality rows ("Оптимальное", "Превосходное · Lossless", "Экономичное"), current stream label, badge, volume slider, queue, shuffle/repeat icons, Vibe mood buttons/station pill/reset, dislike/like/heart; no lyrics view, no EQ, no speed UI, no crossfade.

### 8.2 Gap table

| Area | Official 5.133.2 | Blood today | Gap / parity note |
|---|---|---|---|
| Engine | Yasp (`<audio>` + external decoder worker, encraw decryption key, mirrorUrls, sourceLimit 3, preload 5 s) + WebAudio graph (EQ/analyser/fade) on desktop; hls.js for HLS; plain HTMLAudio for downloads/Safari | single AVPlayer + AVPlayerItem; no graph, no preload, no HLS, no dual item | Native AVPlayer cannot use Yasp; use raw transport (§8.3). Add buffering/preload/error timeout, dual-item crossfade/gapless, and MTAudioProcessingTap or `AVAudioEngine` alternative for EQ. |
| Stream request | `ts, trackId, quality, codecs, transports, sign` + platform key (`darwin` on macOS), `encraw` main, fallback `raw` when non-container codec, batch endpoint, TTL 1 h cache, `fromPromoLanding` only for promo | raw transport, win32 key + Windows client UA, codecs subsets, NQ fallback in loop, no `/batch`, no fromPromoLanding, no TTL, single attempt logic is fine | Use darwin key (or keep win32 pair consistently), codecs list order per browser-independent `raw` preference (mp4/aac/flac first? see §8.3), send `x-yandex-music-client: YandexMusicDesktopAppMacOS` (not Windows) or at least exact official header set; handle 4xx auto-skip; cache URL for 1 h and refresh on expiry/quality change. |
| Quality levels | 4 product enum values (3 shown + preview), 4 request qualities + smart_preview, persisted `ymPlayerQuality` default balanced, preview for unauthorized/limited, EQ embedded in quality popover, no bitrate/badge | 3 modes (NQ/LOSSLESS/LQ), persisted, label with bitrate/codec + badge, no preview mode, no plus/authorized gating | Add `preview` handling (server can return preview quality anyway; Blood treats preview as error). Bitrate/badge is extra (acceptable). Add `smart_preview` detection (`specialAudioResources`/`type`). |
| Volume | exponent curve `0.01^(1-e)` persisted `ymPlayerVolume`, mute via `ymPlayerPrevVolume`, ±0.05 shortcuts | linear `player.volume` persisted, ±0.05 linear | Match exponent curve for UX parity (store exponent, apply `0.01^(1-e)` to AVPlayer volume). |
| Normalization | none | none | parity. |
| Equalizer | 10-band WebAudio Biquad (`lowshelf/peaking/highshelf`, Q=1, 0.3 s ramps), 19 presets, preamp, persisted `EqualizerConfig` v6, non-Safari only, 19 names | none | Big gap. AVPlayer cannot host WebAudio; implement via `AVAudioMix` + `MTAudioProcessingTap` (10 biquads + preamp) or `AVAudioEngine` if switching to local/file playback. At minimum implement settings UI + persistence. |
| Crossfade/gapless | dual core + 50 ms ticker, `fade` params from API, linear gain ramps, persisted `crossFadeMode`, experiment gated | none (AVPlayer itself has small gapless benefit with AVQueuePlayer, not used) | Medium gap. Use two `AVPlayer`s / `AVQueuePlayer`, `fade` from track meta if API provides it, ramp via `AVPlayer.volume` or audio mix; fallback simple gapless with `AVQueuePlayer`. |
| Speed | `[1,1.25,1.5,1.75,2]`, only podcasts/audiobooks/practice, not persisted, resets to 1 | Player has `speed` field and `set_speed` (clamped 0.5–2.0) but no UI/trigger found | Expose for non-music tracks; options table; reset otherwise. |
| Queue | windowed ±30/80, lazy metas, shuffle current-first Fisher–Yates, repeat none/context/one, skip unplayable + auto-load, prev restart >5 s, burst debounce, Ynison diff/sync, autoflow Vibe at end | full queue in memory, shuffle built at toggle (Fisher-Yates with current first), repeat 0/1/2, prev restart >3 s, no skip-unplayable filtering, no autoflow, no cross-device | Low/medium gaps. Threshold 3 s vs 5 s (official 5 s); shuffle behavior close; add repeat ONE handling for context? Blood repeat_mode mapping: 0 none, 1 queue, 2 track vs official none/context/one (same semantics). Implement burst debounce, skip unplayable/region-locked, position restore, autoflow optional. |
| Scrobble/history | POST `/plays` with full play objects at start / 30 s / end / error / context switch; IDB store; partial reporting; dedupe; `/streams/progress/sync` rememberPosition restore | none | Major gap: history/recommendations/Wave quality depend on plays. Implement `plays` start+end+progress; progress sync for `rememberPosition`; queue restore maybe. |
| Wave/Vibe rotor | full session body (`includeWaveModel`, `allowExplicit`, `interactive`, `sessions`, `queue` = last 2/current+next, `from`, `aiContentReductionEnabled`), headers content-type/AI-reduced, `/tracks` refill at len-2/len-1, feedbacks radioStarted/trackStarted/trackFinished/skip/dislike/like/unlike/undislike with batchId/trackId/totalPlayedSeconds, dedupe, deferred IDB, reset `/rotor/wave/last/reset`, session 9 h reset, terminated, settings change session, `liked`/`trackParameters` from sequence, seed hash id, sorted seeds | `/session/new` with seeds/queue/includeTracksInResponse only; `/tracks` with queue of all ids; no feedbacks, no headers, no wave model, no allowExplicit, no batchId/radioSessionId on tracks, no reset endpoint (local `start_wave(default)`), no session reuse/lifetime, no trackParameters/liked, no deferred, no interactive | Major gap. Blood's Wave is effectively a static playlist fetched once; server cannot personalize (no feedback) or return wave metadata. Implement full request/response and feedback pipeline (highest priority for Wave parity). |
| Lyrics | `GET /tracks/{id}/lyrics` signed (HMAC `trackId+ts`, padding kept), text/lrc, LRC parser, fullscreen sync view (INTRO/PREPARE 3 s/PLAYING/OUTRO, active line, click-to-seek, authors/source), text modal, `POST /lyric-views`, Plus+online gate, no fallback | none | Major gap. Implement endpoint + parser + sync view; official has no LRCLIB fallback, so a Blood-only fallback is optional extra. |
| Media Session / OS | Chromium Media Session (metadata+artwork 40–400, handlers play/pause/stop/seekto/next/prev, position state, playbackState); main tray menu Play/Pause/Prev/Next + powerSaveBlocker; no media keys/MPRIS/notifications/title update | none (no Media Session, no Now Playing, no media keys, no tray/menu; window title fixed "Яндекс Музыка") | Major gap for desktop UX. Implement `MPNowPlayingInfoCenter` + `MPRemoteCommandCenter` (play/pause/toggle/next/prev/changePosition), and optionally `NSStatusItem` menu + `IOPMAssertion` prevent suspension while playing. |
| Prefetch/cache | next entity URL (1 h TTL) + Yasp content preload 5 s, release on change, quality invalidates | none | Medium: pre-fetch next track stream URL (`JOB_STREAM` prefetch) and optionally an `AVURLAsset`/second `AVPlayerItem`; keep 1 h TTL.
| Failure handling | 2× reload at position with fresh URL, HLS retry, auto-skip on 4xx, preload errors ignored, Yasp AbortError retry | single error flag; take_failure closes player; no retry; next Play re-resolves | Medium: add reload-with-fresh-URL at same position (≤2), auto-skip after N consecutive 4xx, buffering/watchdog timeout. |
| Sleep timer | not present in 5.133.2 chunks (analytics enum only) | none | No parity obligation for this build; optional feature. |
| Playback speed / equalizer etc | see above | see above | |

### 8.3 Concrete implementation recommendations for Blood (AVPlayer + curl constraints)

**A. `get-file-info` / quality (net.blood, model.blood)**

1. Use the macOS desktop pair: `DESKTOP_SIGN_KEY = "uz0zSpaYCLmgk6C7YLdo5F"` (or keep win32 key but then keep the Windows UA/header string consistent). Official main path on macOS sends `x-yandex-music-client: YandexMusicDesktopAppMacOS/5.133.2`, `x-yandex-music-device: <deviceInfo "k=v; …">`, `accept-language`, `authorization: OAuth …`, `x-yandex-music-without-invocation-info: 1`. Keep the curl `-K` token config (already good). Blood currently sends `Yandex-Music-Client: YandexMusicDesktopAppWindows/5.95.0` and the same string as User-Agent — the header name/value pair should be switched to the official `x-yandex-music-client: YandexMusicDesktopAppMacOS/5.133.2` (lowercase header names are what the HTTP client emits) if server behaviour depends on it.
2. Because AVPlayer has no Yasp key decryption, keep transport **`raw`**. Request codecs in a container-friendly order for AVPlayer: `"flac-mp4,aac-mp4,mp3,flac,aac"` (official codec vocabulary: `flac, aac, he-aac, mp3, flac-mp4, aac-mp4, he-aac-mp4`). Sign with the exact official concatenation `ts + trackId + quality + codecs.join("") + transports.join("")`, base64 standard with **one** trailing `=` stripped (Blood's all-`=` stripping is equivalent for 32-byte HMAC but make it explicit). For batch preload use `GET /get-file-info/batch?ts&trackIds=<id1,id2>&quality&codecs&transports&sign` with sign over `ts + trackIds.join(",") + quality + codecs.join("") + transport` — this is the cheapest way to prefetch next track URLs (official uses it for 1 next entity).
3. Map product modes exactly: `high_quality → lossless`, `balanced → nq`, `efficient → lq`, plus `preview`; detect `result.downloadInfo.quality == "preview"` and `smart_preview`; handle `downloadInfo.codec` not playable by AVPlayer (e.g. `flac` raw is playable, `mpeg`?) by falling back to `mp3` (request `raw` + `mp3`), mirroring official's encraw→raw retry. Keep the existing 2 attempts + fallback but replace "mode == NQ" fallback with "raw mp3" fallback per quality.
4. Cache stream URL per track in memory for 1 h (`strmUrlsTtlMs = 3_600_000`), keyed by trackId+quality; invalidate on quality change and re-fetch current track with `reload` at same position. Do not close the player before the new URL arrives (official keeps playing then `reload`s; Blood's `start_stream` closing immediately causes a silence gap on every track and on quality change).
5. Quality switch: keep `restart_stream_keep_position` but only pause old player until the new reply arrives, then open at position and restore play/pause state (official paused case uses `setSrc` and stays paused).
6. Add a stream request timeout and surface distinct HTTP errors (401 re-auth, 451 region, 404, 429) like `friendly_http`; requests should use `ts` computed at call time (already).

**B. Engine / buffering / prefetch (audio.blood, app.blood)**

1. Add a real observer-based readiness/buffering model instead of frame polling only: use `AVPlayerItem.status` (0 unknown, 1 ready, 2 failed), `timeControlStatus` / `reasonForWaitingToPlay` for buffering, `loadedTimeRanges` for buffered end (`CMTimeRange`), `AVPlayerItemDidPlayToEndTime` notification (more reliable than `is_finished` heuristic; keep the heuristic as fallback). Expose `buffering: bool` and `buffered_s` to the UI for the loading indicator.
2. On `AVPlayerItemFailedToPlayToEndTime` or status failed: close/replace the item with a freshly fetched URL (bypass cache) at the last known position, up to 2 times (`mediaElementErrorReloadCount = 2`), then report error; add auto-skip for repeated 4xx (up to 10 consecutive, not 401/429) analogous to `ErrorAutoSkipPlugin`.
3. Preload: keep the single player but when `current` changes, immediately request `JOB_STREAM` for `queue[next]` (or the next two) using the batch endpoint and store the URL (1 h TTL), so `start_stream` on auto-next is instant; optionally keep a second idle `AVPlayerItem`/`AVURLAsset` for the next track (`AVURLAsset` with `AVURLAssetPreferPreciseDurationAndTimingKey` and `loadValuesAsynchronously` for duration) to make next-track start seamless.
4. Gapless/crossfade: easiest is `AVQueuePlayer` for sequential natural-end advance (native gapless for same-format items), but crossfade requires two `AVPlayer`s as in official `CrossMediaPlayer`: keep two players, tick 50 ms via a timer while playing, read `fade` params from track meta if present (`result` track meta `fade` object; if absent, no crossfade), ramp `player.volume` linearly per 1/60 s over `inStop-inStart` / `outStop-outStart` (or `AVAudioMix` gain for sample-accurate ramp), swap at `swapTime` = formula in §2.7, cancel crossing on pause/seek/volume/manual next/repeat-one. Persist `crossFadeMode` toggle.
5. Do not close the player until a new URL is ready; swap item with `replaceCurrentItemWithPlayerItem` and seek immediately; this removes the gap and preserves `toggle_play` fast.

**C. Volume, speed (audio.blood, app.blood)**

- Store exponent volume `e` (0..1, default 1) and apply `0.01^(1-e)` (0 if <0.01) to `AVPlayer.volume`; keep mute `prevVolume`; ±0.05 steps. (Blood currently stores linear volume 0.8; migrate setting by converting old linear `v` → `e = 1 - log(max(v,0.01))/log(0.01)` or reset default 1.)
- Add speed selection `[1,1.25,1.5,1.75,2]` (`AVPlayer.rate`), only for podcast/audiobook/fairy-tale/practice track types (`type` in meta / `isNonMusic`); reset to 1 when track doesn't support it; `audio.blood` already has `set_speed` with 0.5–2.0 clamp.

**D. Queue / end-of-track / restore (app.blood, model.blood)**

- Change `prev_track` restart threshold from 3.0 s to official 5.0 s (`ei = 5`); on repeat-one keep `seek(0)+play` (exists in frame loop); on natural end use `AVPlayerItemDidPlayToEndTime` plus `is_finished()` fallback; ensure `auto_next` when queue ends does the same as official (stop/pause at 0, Vibe refill).
- Add skip-unplayable: when navigating, if server meta marks track unavailable/disliked/region-locked, skip forward (official `canBePlayed` filter). At minimum skip tracks with empty id / errors automatically.
- Add burst debounce (300 ms delay, coalesce 3 skips within 1 s; `isPendingBurstDebounce` blocks pause/back).
- Add position restore: when `meta.rememberPosition == true` (audiobooks) store `streamProgress.endPositionSec`/`everFinished` and open track at that position; send `POST /streams/progress/sync` with `{lastSyncTimestamp, trackStreams:[{trackId, positionSec, trackLengthSec, finished, timestamp}]}` (ISO timestamps, floored seconds) on pause/stop/seek/30 s/finish; restore as in §4.3.
- Add `plays` reporting: `POST /plays?clientNow=<ISO>` JSON `{plays:[...]}` with at least `{playId, trackId, from, context, contextItem, albumId, timestamp, totalPlayedSeconds, endPositionSec, trackLengthSeconds, changeReason: "finish"|"skip"|"back_skip"|"dislike"|"in_progress"|"other_track", seek, pause, startTimestamp, maxPlayerStage, isRepeated, isFromAutoflow, isFromPumpkin, radioSessionId, batchId}`; send START on track start, IN_PROGRESS every 30 s (or at least on stop/end/skip/context switch), FINISH on natural end (including repeat one/single-track context), error end on failed track. Store plays for retry in memory (or file) and flush on reconnect. This is required for recommendations, Wave personalization, and history parity.

**E. Wave / Vibe (net.blood, model.blood, app.blood)**

1. Replace `JOB_WAVE_START` body with the official full body: `{"seeds":[...],"queue":[current,next],"includeTracksInResponse":true,"includeWaveModel":true,"allowExplicit":<filter>,"interactive":true,"sessions":[...deferred...]}` and `JOB_WAVE_MORE` with `{"queue":[last two/current+next ids],"feedbacks":[...]}` (or `sessions`). Send standard headers + `X-Yandex-Music-Content-Type` and `X-Yandex-Music-AI-Content-Rate` when applicable.
2. Parse from `/session/new`: `result.radioSessionId`, `result.batchId`, `result.sequence[].track`, `.liked`, `.trackParameters`, `result.wave.{seeds,stationId}`, `result.terminated`; store per-track `batchId` and `radioSessionId` and `liked`/`trackParameters` on the queued track model. Parse `/tracks` the same way (+`terminated`).
3. Maintain a Vibe session store: `{radioSessionId, seeds, batchId, wave, terminated, lastInteractionTime, feedbacks[], historyFeedbacks[]}`; reset if `terminated` (when experiment) or last interaction older than 9 h (`session_lifetime` = 540 min) and not the single default seed; default reset body `seeds:["user:onyourwave"], queue:last-two, includeWaveModel:true, allowExplicit, interactive:true, sessions`.
4. Implement feedback: extend `Track`/queue item with `batchId`, `radioSessionId`, `total_played_seconds`. On track start (after audio starts) send `radioStarted` (first track of a session, then `trackStarted`); `trackStarted` with `{batchId, event:{type:"trackStarted", timestamp:<ms>, trackId}, from}`; on natural end `trackFinished` with `totalPlayedSeconds`, `trackLengthSeconds` (meta durationMs/1000); on manual next/set-index `skip`; on prev `skip`; on dislike `dislike` + move forward with no skip; like/unlike/undislike events. POST `rotor/session/{radioSessionId}/feedback/` with `{event, batchId, from}` (or buffer to `sessions` in next `/tracks`/`/session/new`). Dedupe by (session, batchId, "track-ending"/type, trackId[, timestamp for likes]); skip UGC tracks (UUID ids, `trackSource` UGC); never send batchId-less track events (log).
5. `from` string format: use `<platform>-radio-<context>-autoflow` for autoflow and the page/block `from` for manual start; keep `from` stored on the session and replay it in feedbacks and plays.
6. Refill logic: request `/tracks` when the current index is in the last two positions on natural/manual forward and on index jump; on natural end send `trackFinished` first. Blood already prefetches at `queue_index + 2 >= len`; align to official condition (refill when reaching index `len-2` or `len-1`) and include deferral/session feedback arrays.
7. Reset: on `ACT_VIBE_RESET` call `POST /rotor/wave/last/reset` (if authorized) and then start a default session with seed `user:onyourwave`; also make reset clear `vibe_station` and deferred feedbacks consistently. Mood/activity seeds: use `activity:<x>` and `mood:<x>` (official wheel seeds) rather than custom strings if matching official stations; `startWave(seed)` should treat `seed` as a full seeds array (official supports multiple seeds and id = sorted seed string).
8. Vibe animation reactivity (optional for parity of feel): expose `AVAudioEngine`/tap analyser or skip audio reactivity and use `trackParameters.energy`/`hue` from the rotor response to drive animation pulses; implement like animation hook for the heart button.

**F. Lyrics (new module in model/net + UI)**

1. `JOB_LYRICS(trackId, format)` → `GET /tracks/{trackId}/lyrics?sign=<HMAC-SHA256(secretKey, trackId+ts) base64 with padding>&timeStamp=<ts>&format=TEXT|LRC`; parse `downloadUrl`, `major`, `lyricId`, `externalLyricId`, `writers`; then plain curl `GET downloadUrl` (no auth headers) for the text. Gate by `hasPlus`, online, not content-restricted; `hasSyncLyrics = lyricsAvailability == "SYNC"` (track meta).
2. Implement LRC parser exactly per §5.2 (metadata lines, `[mm:ss.xx]` timestamps, toSec = next line start, trim, drop invalid; toSec optional for last line). For text mode display raw text.
3. Sync lyrics UI: show lines in a scrollable view; active line computed with `getActiveLineIndex` rule; countdown state for first line within 3 s (`ceil(startSec - position)`); auto-scroll to active line; click line seeks to `fromSec + 0.01`; show authors/source footer; send `POST /lyric-views` once when active line was visible twice (or on modal open), body `{lyricViews:[{id: uuid, trackId, majorId, lyricId, externalLyricId, lyricFormat:"LRC"|"TEXT", albumId?, playlistId?}]}`.
4. Optional fallback: official has none; do not present LRCLIB as parity, only as an optional extension when `lyricsAvailability == NONE`.

**G. Media integration (new in main.blood + app)**

1. macOS Now Playing / media keys via AppKit: create `MPNowPlayingInfoCenter.defaultCenter().nowPlayingInfo` with `MPMediaItemPropertyTitle/Artist/AlbumTitle/PlaybackDuration/ElapsedPlaybackTime/PlaybackRate`, `MPMediaItemPropertyArtwork` (load cover from cached PNG or URL; use the same cover sizes as official fallback `.../%%` replaced with `400x400`), and register `MPRemoteCommandCenter` handlers: play, pause, togglePlayPause, nextTrack, previousTrack, changePlaybackPosition (seek). Enable/disable next/previous based on `canMoveForward/canMoveBackward` (queue/channel capability); update info on track change/play/pause/seek and periodically (position state). This replaces Chromium Media Session in the official app and is the native equivalent.
2. Optional `NSStatusItem` menu with Play/Pause/Previous/Next (same labels as official tray, disabled when unavailable), and `IOPMAssertionCreateWithName` ("PreventUserIdleSystemSleep"/"PreventAppSuspension") while playing, mirroring `powerSaveBlocker("prevent-app-suspension")`.
3. Window title / dock: official does **not** change title; keep "Яндекс Музыка" for parity.
4. Sleep timer: not in official 5.133.2; skip unless desired as a Blood extra.

**H. Equalizer (if implemented)**

- AVPlayer has no WebAudio. Feasible approaches: (a) `AVPlayerItem.audioMix` with `MTAudioProcessingTap` that runs 10 serial biquad filters (`kAudioUnitSubType_LowShelfFilter` for band 0, `ParametricEQ` for middle bands, `HighShelf` for last band, Q=1, frequencies 60…16000 Hz, gains from preset, preamp linear gain) and supports AGC/ramps every 300 ms; (b) or switch playback to `AVAudioEngine` + `AVAudioUnitEQ` (10 bands) + `AVAudioPlayerNode` (would require downloading/streaming to disk and loses AVPlayer streaming simplicity). (a) preserves streaming. Persist the same `EqualizerConfig` schema (`{isEnabled, lastPresetId, customPreset:{id:"CUSTOM", preamp, frequencies:[{key,value}]}, version:"6"}`) and the 19 presets/values from §3.4; keep the 10-band UI sliders/preamp (-12..+12) and presets dropdown. Only expose EQ when playback is through the tapped player (official is non-Safari only).
- Do not add loudness normalization (official has none).

---

## 9. Quick reference — endpoints and constants

### 9.1 Endpoints (API base `https://api.music.yandex.net`)

| Method & path | Purpose | Notes |
|---|---|---|
| `GET /get-file-info` | stream URL + codec/quality/transport/key | params `ts, trackId, quality, codecs, transports, sign[, fromPromoLanding]`; HMAC over `ts+trackId+quality+codecsConcat+transportsConcat`, base64 minus one `=` |
| `GET /get-file-info/batch` | batch URLs for preload | params `ts, trackIds(csv), quality, codecs, transports, sign`; sign over `ts+trackIds+quality+codecsConcat+transport` |
| `GET /tracks/{trackId}/lyrics` | lyrics metadata (downloadUrl, major, lyricId, externalLyricId, writers) | params `sign, timeStamp, format=TEXT|LRC`; HMAC over `trackId+timeStamp`, base64 with padding |
| `GET <downloadUrl>` | lyrics text/LRC | plain request, no auth headers |
| `POST /lyric-views` | lyrics view analytics | `{lyricViews:[{id, trackId, majorId, lyricId, externalLyricId, lyricFormat, albumId?, playlistId?}]}` |
| `POST /plays?clientNow=<ISO>` | scrobbles/plays | `{plays:[…]}`, `clientNow` query and in play `timestamp`; starts, 30 s periodic, end, errors, context switches |
| `POST /streams/progress/sync` | rememberPosition sync | `{lastSyncTimestamp, trackStreams:[{trackId, positionSec, trackLengthSec, finished, timestamp}]}` |
| `POST /rotor/session/new` | start/restart Vibe (and autoflow) session | body fields §7.2; headers content-type + optional AI rate |
| `POST /rotor/session/{radioSessionId}/clone` | clone | used when `cloneSessionId` present |
| `POST /rotor/session/{radioSessionId}/tracks` | refill next tracks | `{queue, feedbacks|sessions, aliceExperiments, djData, useIchwill}` |
| `POST /rotor/session/{radioSessionId}/feedback/` | one Vibe feedback | `{event, batchId, from}` |
| `POST /rotor/session/{radioSessionId}/feedbacks/` | batch feedbacks | `{feedbacks:[…]}` |
| `POST /rotor/sessions/feedbacks/` | deferred feedbacks for inactive sessions | `{sessions:[{sessionId, seeds, feedbacks}]}` |
| `GET /rotor/wave/last` | last wave | — |
| `POST /rotor/wave/last/reset` | reset wave | result `ok` → seeds `user:onyourwave` |
| `GET /rotor/wave/settings?seeds=…` | wave settings | — |
| `GET /rotor/station/{id}/stream`, `/info`, `POST /rotor/station/{id}/feedback?streamId=` | radio/generative stations (non-Vibe) | feedback `{type, timestamp}` |
| WS `wss://ynison.music.yandex.ru/redirector.YnisonRedirectService/GetRedirectToYnison` → `/ynison_state.YnisonStateService/PutYnisonState` | cross-device player sync | headers `Ynison-Device-Id`, `Ynison-Redirect-Ticket`, `Ynison-Session-Id`, `Ynison-Device-Info` |

### 9.2 Player / config constants

| Constant | Value | Source |
|---|---|---|
| `yaspVersionStable` / candidate / experiment | `12946` / `15267` / `WebNextYaspVersion15267` | `2978…js` @7068, layout fmt L17344 |
| `yaspSourceLimit` | `3` | `2978…js` |
| `yaspLoadRetryDelayMs` | `1000` | `2978…js` |
| `hlsErrorRetryLimit` | `2` | `2978…js` / `9200` HLS |
| `hls maxBufferSize` | `3_000_000` bytes | `9200` @13868 |
| `configVariablesMainPlayback` | `entitiesToPreloadStrmUrlsCount:1, entitiesToPreloadSourceCount:1, preloadedSourcesMaxCount:1, strmUrlsTtlMs:3_600_000, mediaElementErrorReloadCount:2, windowSize:30, setupQueueWindowSize:80, bufferGoal:5` | `2978…js` @6437 |
| `sessionLifeTimeMin` | `540` (9 h; reset check `324e5 ms`) | `2978…js` @7024; layout fmt L6146 |
| `mediaElementErrorReloadCount` | `2` | same |
| burst debounce | `{delay:300, burstWindowMs:1000, burstThreshold:3, burstExitIdleMs:1200}` | `1424` @fmt L1950 |
| back-skip restart threshold | `5` s | `1424` @fmt L2919 (`ei = 5`) |
| periodic plays send | 30 s; heartbeat store 10 s (trailer 5 s); partial report 2 s | layout fmt L11613/11621/11543 |
| progress sync interval | 30 s | layout fmt L12314 |
| complete playback crop | within 0.5 s of track length | layout fmt L10768-10769 |
| equalizer bands | `60,170,310,600,1000,3000,6000,12000,14000,16000` Hz, Q=1, default preamp 1 | layout fmt L16741+ |
| equalizer storage | `localStorage.EqualizerConfig` v“6” `{isEnabled,lastPresetId,customPreset}` | layout fmt L17080-17137 |
| speed options | `[1,1.25,1.5,1.75,2]` | `module 39185` (7006 raw 31508) |
| player storage keys | `ymPlayerVolume`, `ymPlayerPrevVolume`, `ymPlayerShuffle`, `ymPlayerRepeatMode`, `ymPlayerQuality`, `crossFadeMode` | `module 15253` |
| secret keys | `web 7tvSmFbyf5hJnIHhCimDDD`, `win32 kzqU4XhfCaY6B6JTHODeq5`, `darwin uz0zSpaYCLmgk6C7YLdo5F`, `linux uVNvVMAvdrvjtwN0VlhEt2` | `2978…js` @6302 |
| Yasp script | `https://frontend.vh.yandex.ru/get_player/yasp.js?vpuid=<vpuid>&version=<ver>` (retries 3) | `2551` @3738-3900 |
| Vibe default seed | `user:onyourwave` | layout fmt L5879; `module 90420` |
| Vibe context id | `String([...seeds].sort())` | `module 80989` |
| media session artwork sizes | `[40,50,80,100,200,300,400]` (Safari ×2) | layout fmt L11977 |
| IPC player channels | `desktop:player:state` (renderer→main), `desktop:player:action` (main→renderer: `PLAY|PAUSE|MOVE_BACKWARD|MOVE_FORWARD`) | `preload.js` @9076; `index.js` @36804,101110 |

---

## 10. Reference index (extracted file → key byte offsets / fmt lines)

`layout-96e01d0e5659cf99.js` (byte offsets in extracted file):
- `getFileInfoFromResource` 354789 (fmt L15402); `getMediaSource` 355832 (fmt L15447); `getMediaSourceBatch` fmt L15530; `createMediaSource` 358643 (fmt L15580); `function sk` 380433 (fmt L16449); `function t1` 209184 / fmt L9496; `function rg` 281064 / fmt L12377.
- Preload plugin `r_`: 281861 (fmt L12411); `getPreloadStrmContext` 283870 (fmt L12484); `preload` fmt L12472.
- WebAudio graph: `new AudioContext` 192512 / fmt L8838; `createMediaElementSource` 192604 / fmt L8840; `initializeEqualizer` 193522 (fmt L8869); `initializeCrossfade` 193964 (fmt L8881); equalizer presets fmt L16741-17046; EQ model fmt L17065-17139; equalizer UI toggle fmt L16480-16495; AudioFeaturesPlugin `tR` fmt L8850-8976; analyser `tv` fmt L8251-8287; fade effect `t_` fmt L8455-8595; crossfade `tA` fmt L8628-8702.
- Media Session `rl`: 270811 (fmt L11969-12150); metadata 271232 (fmt L12007); position state 272611 (fmt L12066); action handlers 273752 (fmt L12094).
- Progress sync `rv`: fmt L12198-12333; `sendProgressSync` 278905 (fmt L12296).
- Quality change plugin `rd`: 275417 (fmt L12182).
- ErrorAutoSkip `rm`: 279990 (fmt L12336).
- Plays: `a5` fmt L10979-11408; `sendStartEntityPlay` 247629 (fmt L11053); `sendEndEntityPlay` 249380 (fmt L11123); `rt` fmt L11597-11776; play data fields fmt L10740-10978; `a9` gateway fmt L11568.
- Vibe: feedback builder fmt L5900-5944; `eO` 120726 (fmt L5974); session store `eq` fmt L6174-6280; session controller `eB` 128630 (fmt L6300-6602); `sessionClone` 130397; `sessionNew` 131093; `createSessionWithSettings` 131694; `defaultSessionNew` 132466; `getEntitiesFromCurrentSession` 133718; `getEntitiesFromNextSequence` fmt L6563; VibeContext hooks fmt L6939-7068; `setSettings` 148902 (fmt L7103); `onAutoMoveForward` 150556 (fmt L7175); `onMoveForward` 151147; `loadAndAppendNextTracks` 153303 (fmt L7266); `getAverageFrequencies` 177857 (fmt L8252).
- Autoflow seeds fmt L~? raw 349000; `let eb = "user:onyourwave"` 118793.
- Yasp provider registration fmt L18032-18127; `mediaProvider` params fmt L17436-17461; playlist/plays resource config fmt L17570-17630; `MediaSessionPlugin`/plugins list fmt L17575-17744; `phys` audio graphs init fmt L17389-17399; initial quality fmt L18402-18426; storage subscriptions fmt L18273-18395; shortcuts raw 72865-75305.

`9200.d50ca12d7211eb98.js` (fmt lines): `loadYasp` L29-112; buffered helpers L1-25; HTML core `m` L115-335 (`play` L131, `setProgress` L156, `preloadSrc` L144); Yasp core `v` L337-520 (`play` L392, `preloadSrc` L416, `setProgress` L441); HLS `P` L522-894 (`autoStartLoad:!1` L557, `recoverMediaError` L828); HTML `T` L896-900; `checkBuffering` L902-913.

`1424-2135b0e6e15db8fa.js` (fmt lines): queue controller `Q` L841-1454 (`moveForward` L1006, `autoMoveForward` L1050, `moveBackward` L1113, `setShuffle` L1310, `setRepeat` L1357, `setupQueue` L845, `loadEntitiesIfNeeded` L723, `loadEntitiesInWindow` L761); media controller `er` L2598-2918 (`registerMediaPlayer` L2599, `play` L2623, `reload` L2659, `playerEndHandler` L2808, `playerMediaElementErrorHandler` L2820, `currentEntityHandler` L2825, burst debounce L2904); `MediaPlayer` `Y/H` L1509-1942 (`play` L1510/L1764, `reload` L1786, `preloadSrc` L1820, stop L1856); `CrossMediaPlayer` `ee` L2026-2593 (`playWithCrossing` L2085, `playWithoutCrossing` L2112, `startTimeTracking` L2266, `stopCrossing` L2421, `forceStopCrossfade` L2389); state enums L294-420; volume conversion L1505-1508, L1502; `Playback` `es` L2921-3356 (`moveBackward` L3092, `playContext` L2940, `setContext` L3009, `restartContext` L3046, `setSpeed`/volume L3195-3203); queue model module 28692 L3374-3633 (`setShuffle` L3564, `createOrder` L3584, `inject` L3485, `remove` L3513, shuffle algo `o()` L3435).

`3881-ce533225094f1725.js`: `createSign` module 91577 at 26688 (slice(0,-1) at 27036); `get-file-info` resource module 98594 at 27151 (batch at 27801); quality enum module 59359 at 21169; transport module 60691 at 21337; codec map module 49513 at 17249.

`3594.50d160ad0c40e957.js`: `getLyrics` 19789; `getLyricsText` 5613; `sessionNew` 56624; `sessionTracks` 57924; `sessionFeedback` 58376; `sessionFeedbacks` 58697; `sessionsFeedbacks` 59034; `waveLast` 59288; `waveSettings` 59471; `waveLastReset` 59705; `stationFeedback` 60126; `progressSync` 124078; `markAlbumFinished` 124349; lyric-views resource module 10621 at 16378; Ynison header constants in `9622` at 75-78, 425-4991, redirector/hub 45223/7599.

`9673-8abd0b506e45f6a9.js`: feedback enum module 41747 at 15499; `plays` resource `sendPlays` 23272; `streams/progress/sync` 18759; codec enum 24121; codec map 17249.

`2978.173a48f2b647d868.js`: `secretKey` at 6302; `configVariablesMainPlayback` 6437; `sessionLifeTimeMin` 7024; `yaspVersionStable` 7068; `ynisonConnectionConfig` 5964.

`540-db9e51e54024aad0.js`: LRC sign `ov` fmt L11119; `getActiveLineIndex` 249379 (fmt L11189); `downloadSyncLyrics` 249959 (fmt L11220); `sendViews` 251122 (fmt L11277); text lyrics `getLyrics` fmt L14017; `sendViews` fmt L14047; `PlayQueue` fmt L11014; `FullscreenPlayer` fmt L11305-11350; `resolveInitialQueueModes`/resume in contexts fmt L~ (search `resolveInitialQueueModes`).

`6076.8384fd16d6a819e2.js`: sync lyrics viewer module ~147500-151300 (active line 148799, `np` enum 147662, `sendViews` twice-visible 148870, click-to-seek; text lyrics modal 53127, 34761).

`7006-f53916ac6dfeec09.js`: quality settings module 58292 at 35108/17600-18300; speed options module 39185 at 31508.

`index.js`: `PLAYER_STATE` 36804; `createContextMenu$1` 46134; `setupTray` 48437; `registerPlayerEvents` 101110; `toggleAppSuspension` 21369; `powerSaveBlocker` 20888; `autoplayPolicy` 56154.

`preload.js`: `player: {` 9076 (`reportState` 9090, `onAction` 9177).

---

## 11. Open questions / not present in 5.133.2

- **Sleep timer**: no implementation/UI in the 5.133.2 desktop chunks (only analytics enum labels in `6389…js`). If required, treat as a Blood-only addition.
- **Media keys / MPRIS / native Now Playing**: not implemented by the official desktop code; Chromium's generic Media Session integration provides OS play/pause/next/prev on macOS. Blood must implement `MPRemoteCommandCenter`/`MPNowPlayingInfoCenter` natively to match observed behavior.
- **Loudness normalization / ReplayGain**: absent.
- **Gapless**: no explicit gapless; crossfade is the only seamless-ish path and is experiment-gated (`WebNextCrossMediaPlayer`), persisted default on.
- **Yasp internals** (exact decryption/worker protocol) are external (`yasp.js` loaded at runtime from `frontend.vh.yandex.ru`, version 12946 stable or 15267 experiment) and not part of the extracted bundle; only the adapter contract is observable in `9200`.
- **Balance of feature flags**: several behaviors are experiment-gated (`WebNextTracksPreload`, `WebNextResourcesFileInfo`, `WebNextCrossMediaPlayer`, `WebNextErrorAutoSkip`, `WebNextYnisonV2`, `WebNextEnableSkipDebounce`, `WebNextBatchFeedbacksOnVibeSettingsChange`, `WebNextSendRadioStartedOnVibeSettingsChange`, `WebNextCorrectRotorQueueParam`, `WebNextStoreDeferredVibeFeedbacks`, `WebNextEnableSendFadeFieldsInPlays`, …). All gates are listed inline above with their exact experiment names as used by the code.

---

## 12. Blood implementation notes (parity work)

- **Native Now Playing / media keys**: `blood/kit/nowplaying.blood` + `blood/kit/nowplaying_shim.m` (Objective-C, ARC) publish `MPNowPlayingInfoCenter` metadata (title, artist, album, duration, elapsed, playback rate, artwork from the cached 400x400 cover) and install `MPRemoteCommandCenter` handlers for play, pause, toggle, stop, next, previous and change-playback-position. Handlers write into a `std.hot` command box polled from `App.update`, so keys work while the window is hidden without touching UI state off the main thread. Wired to `App.new`/`App.update`/`App.close` and `audio.blood`.
- **Plays + progress sync**: `App` tracks a `PlaySession` and sends official `POST /plays?clientNow=<ISO>` bodies via `model.build_play_body` (START on stream open with no `maxPlayerStage`, PROGRESS every 30 s, END on finish/skip/back/other_track/dislike/repeat/error with `maxPlayerStage:"play"`, `changeReason`, `seek`, `pause`, `isRepeated`, Vibe `radioSessionId`/`batchId`, `from:"blood-desktop"` or `"blood-desktop-radio"`, `audioOutputName:"Динамик"`, `audioOutputType:"Speaker"`). `rememberPosition` tracks restore from `streamProgress.endPositionSec` (unless `everFinished`, then from 0) and sync via `POST /streams/progress/sync` every 30 s, on pause/seek, and on leaving/finishing the track.
- **Crossfade**: persisted in the settings file (`crossfade=1|0`, default on). `Player` keeps the outgoing AVPlayer alive while the new stream starts and ramps both volumes over 4 s (`open_at_xfade` + `poll`). `App.update` prefetches the next track's stream URL (`JOB_PREFETCH_STREAM`, cached for 1 h, reused by `start_stream`) and triggers the early switch when ≤ 4 s remain, the next track is resolvable, repeat-one is off and crossfade is enabled.
- **Playback speed**: persisted (`speed=...`), options `[1, 1.25, 1.5, 1.75, 2]`, applied only when `track_supports_speed` is true (podcasts, audiobooks, fairy tales, practice; never music). Compact Russian cards in Settings for crossfade and speed.
- **Vibe/rotor parity**: `rotor/session/new` now sends `seeds`, `queue`, `includeTracksInResponse`, `includeWaveModel`, `interactive`; `rotor/session/{id}/tracks` sends the current+next ids; feedback bodies include `from`; `ACT_VIBE_RESET` calls `POST /rotor/wave/last/reset` before starting the default wave; dislike on the current track moves forward (in Vibe it sends dislike without an extra skip, matching `DISLIKE_MOVE_FORWARD`).
- **Equalizer — intentionally skipped**: AVPlayer plays remote HTTP streams and offers no audio-processing graph; Web Audio is unavailable in the native Metal/AppKit stack. Implementing an EQ would require an `MTAudioProcessingTap`/AVAudioEngine pipeline, which is not genuinely feasible without replacing the playback engine (high risk of breaking streaming, lossless and media keys). No fake EQ UI is shown.
