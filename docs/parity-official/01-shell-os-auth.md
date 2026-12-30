# Official Yandex Music Desktop 5.133.2 — Shell, OS integration, auth/token storage and lifecycle

Scope: `index.js`, `preload.js`, `package.json`, first-party renderer chunks responsible for desktop auth/header construction, `app-update.yml`, `Info.plist`, signing/entitlements, and the `@yandex-music-int/electron-certificate-verification` package.

Artifact under analysis: `extracted-5.133.2/` (from `app-5.133.2.asar` / `Yandex_Music_universal_5.133.2.dmg`). Build info in `index.js:30`: version `5.133.2`, branch `858726efdc041e764f22fd8895e6e5b1e40b0e1b`, build time `2026-12-23T15:17:20Z`.

REA analysis (main + preload + package.json only, `source_paths`): parent evidence `ev_a7e0b16d1bf5527698fa1fde7981383b547fb938a0c438d487c239fce8367c7a`; summary view evidence `ev_dd58edb9a6bde02f8624ef25d55c6d9a2f8a603dfa3705feaa6f7e8b36d29012`. REA reports 1 `BrowserWindow`, 2 context-bridge APIs, 7 explicit `webPreferences`, 3 protocol registrations, 1 sender-validation observation, 2 literal main handlers and 18 dynamic channel operations (channel enums are property accesses on `IpcChannel`, so REA classifies them as dynamic expressions; they resolve to the 25 literal string constants listed below). REA marks the semantic coverage partial, so all findings below were verified against the extracted source.

Artifact-level facts from the mounted DMG:

- Electron Framework version **38.2.2** (`Яндекс Музыка.app/Contents/Frameworks/Electron Framework.framework/Versions/A/Resources/Info.plist`).
- `CFBundleIdentifier` `ru.yandex.desktop.music`; `CFBundleShortVersionString` `5.133.2`; `CFBundleVersion` `5.133.2.858726efdc041e764f22fd8895e6e5b1e40b0e1b`; `LSMinimumSystemVersion` `12.0`; `LSApplicationCategoryType` `public.app-category.music`; `NSPrincipalClass` `AtomApplication`; `ElectronAsarIntegrity` SHA256 for `Resources/app.asar` (`.../Contents/Info.plist`). (`dmg-Info.plist` in the temp dir is a stale 5.123.4 copy and is not the shipped plist.)
- CFBundleURLSchemes: `yandexmusic` (`.../Contents/Info.plist`, `CFBundleURLTypes`).
- `Resources/app-update.yml`: `provider: generic`, `url: https://desktop.app.music.yandex.net/stable/`, `useMultipleRangeRequest: true`, `updaterCacheDirName: yandexmusic-updater`.
- Universal binary (x86_64 + arm64), hardened runtime, Developer ID `DIRECT CURSUS COMPUTER SYSTEMS TRADING LLC (ZGH7X9AJBC)`, notarization ticket stapled. Entitlements: `allow-dyld-environment-variables`, `allow-jit`, `allow-unsigned-executable-memory`, `disable-library-validation` (`codesign -d --entitlements` / `codesign -dv`).
- `package.json` dependencies: `@formatjs/icu-messageformat-parser`, `@yandex-music-int/electron-certificate-verification` (canary `7cde337...`), `electron-log ~5.4.3`, `electron-store ~8.2.0`, `electron-updater ~6.6.2`, `file-type ~22.0.1`, `intl-messageformat`, `node-cron ~4.2.1`, `semver ~7.7.3`, `uuid ~13.0.0`.

---

## 1. Official architecture

### 1.1 Process split

- **Main process** — bundled CommonJS `index.js` (3502 lines, `main: "./index.js"` in `package.json`). It contains all shell logic (window, tray/menu, updater, deeplink, single-instance), IPC handlers, the custom `music-application://` static file protocol, navigation/CSP/CORS interception, TLS certificate verification, logging/ErrorBooster, `electron-store`, a small cron scheduler, and locale/menu translations (`ru`, `en`, `kk`, `uz`).
- **Preload** — `preload.js` (235 lines) loaded as `preload: path.join(__dirname, "preload.js")` (`index.js:1414`). It runs in an isolated world and exposes two contextBridge globals.
- **Renderer** — the Next.js static app in `app/` (`app/index.html`, route HTML files such as `app/oauth.html`, `app/settings.html`, hashed chunks under `app/_next/static/chunks/`, service workers, CSS, fonts, icons). It is loaded from the custom protocol origin `music-application://desktop`, not from `file://` or a remote URL (`index.js:3029-3035`, `index.js:3493`). Renderer-side auth/network code lives in webpack chunks (`app/_next/static/chunks/3025...js` module `23025`, `3760...js` module `33760`, `3881...js`, `819...js` module `53647`, etc.).

WebPreferences (`index.js:1407-1415`):

```js
webSecurity: true,
sandbox: true,
nodeIntegrationInWorker: false,
nodeIntegration: false,
contextIsolation: true,
autoplayPolicy: "no-user-gesture-required",
preload: path.join(__dirname, "preload.js")
```

There is no Node integration in the renderer; all privileged operations go through the preload bridge.

### 1.2 Custom protocol and app loading

Defined at `index.js:30`: `appProtocol: "music-application"`, `appHostname: "desktop"`. `DESKTOP_APPLICATION_URL = "music-application://desktop"` (`index.js:968`).

`loader()` (`index.js:2978-3032`):

- Registers scheme as privileged before `ready` (`index.js:3010-3021`): `standard: true`, `secure: true`, `allowServiceWorkers: true`, `supportFetchAPI: true`, `corsEnabled: true`.
- On `app.ready`, registers `session.defaultSession.protocol.registerFileProtocol("music-application", handler)` (`index.js:3022-3024`).
- Serves from `path.resolve(app.getAppPath(), "app")` (`index.js:2982`).
- Path resolution (`index.js:2917-2977`, `2984-3009`):
  - Resolves request pathname under `buildPath`, rejects `..` traversal, encoded `%25/%2e/%2f/%5c` after decode, and rejects any path whose segments are symlinks via `lstat` (`isSafeFileProtocolPathToServe`).
  - If the resolved path is a file, serves it; if directory, appends `index.html`.
  - If no extension, `.html`, or `.asar`, falls back to `index.html` for `/` and `not-found.html` otherwise. Missing files return `{ error: -6 }` (`FILE_NOT_FOUND`).
- Next.js app is a static export (`app/index.html`, `app/oauth.html`, `app/settings.html`, route directories with `*.html` and `*.txt` RSC payloads, `_next/static/...`). It is loaded with `window.loadURL("music-application://desktop")` (`index.js:3025-3028`, `3033-3035`). On connection failure (`did-fail-load`, error code `<= -100` or `-15`/`-21` excluding `yandex.*/user-id` iframe), it loads `music-application://desktop/unavailable.html` (`index.js:3225-3236`, `3036-3038`).
- **Service workers** are allowed by the protocol privileges. The renderer registers `/ya-music-service-worker.js?config=...&capture=...` (Workbox 7.4.0, `app/ya-music-service-worker.js`, `app/service-worker-cache.js`). It optionally imports `mockServiceWorker.js` (MSW 2.14.6) when `config.mocks === true`; production config has `mocks.enabled: false` (`3760...js` module `33760`).

### 1.3 Renderer trust profiles and preload bridge

Trust classification exists identically in `preload.js:115-147` and `index.js:968-1001`:

- `APPLICATION`: `music-application://desktop` (no port).
- `AUTH`: HTTPS `oauth.yandex.{ru,com,kz,by,uz}`, `passport.yandex.*`, `sso.passport.yandex.*`, `sso.ya.*`, no port.
- Everything else: `UNTRUSTED`.

`preload.js` (`exposeBridge`, lines 224-236) only runs in the top frame (`window === window.top`). For `APPLICATION` it exposes `window.musicDesktop`; for `AUTH` it exposes only `window.musicDesktopCommon` with `window.close()`; no bridge for untrusted URLs.

#### `window.musicDesktop` API (preload.js:165-215)

- `runtime`: frozen object from synchronous IPC `desktop:bootstrap` (preload.js:206, index.js:2205-2213, 2408-2410):
  - `version` (`5.133.2`), `branch` (git SHA), `platform` (`darwin|win32|linux`), `deviceHostname` (hostname sliced to 50 chars, trimmed), `deviceInfo` (`manufacturer: ""`, `model: ""`, `uuid` (persisted UUIDv4), `os: platform`, `os_version: ""`, `device_id` (sha256 hex), `clid: 0`).
- `window.minimize()`, `window.maximize()`, `window.close()` — `ipcRenderer.send` to `desktop:window:*` (preload.js:167-171).
- `app.ready(language)` — sends `desktop:application:ready` (preload.js:173; index.js:2415-2433).
- `app.setTheme(theme)` — sends `"light"|"dark"` on `desktop:application:theme` (preload.js:174; index.js:2434-2441 sets window background color).
- `app.installUpdate()` — `desktop:application:install-update` (preload.js:175; index.js:2411-2414).
- Subscriptions returning disposer functions: `app.onUpdateAvailable`, `app.onRefreshData`, `app.onFirstLaunch`, `app.onProbabilityBucket`, `app.onLoadReleaseNotes`, `player.onAction`, `navigation.onOpenDeeplink`, `offline.onRefreshTracksAvailability`, `offline.onRefreshRepositoryMeta`. `subscribe()` wraps listeners to strip the Electron `event` argument (`preload.js:156-164`).
- `authorization.getPassportLogin()` / `getYandexUid()` — `ipcRenderer.invoke` (`preload.js:183-184`; handlers `index.js:2632-2665`). `reportDiagnostic(payload)` — `ipcRenderer.send` (`preload.js:185`).
- `player.reportState({isPlaying, canMoveBackward, canMoveForward})` (`preload.js:188`; handler `index.js:2756-2775`).
- `offline.setSyncConfig(config)`, `notifyTracksAvailabilityUpdated()`, `notifyRepositoryMetaUpdated()` (`preload.js:195-197`; handlers `index.js:2742-2755`).
- `files.savePng(defaultPath, ArrayBuffer)` (`preload.js:202`; handler validates payload, MIME via `file-type`, extension, shows save dialog and writes file; `index.js:2666-2719`).

`window.musicDesktopCommon` exposes only `window.close()` → `desktop:common:window:close` (preload.js:216-223; allowed for AUTH profile, index.js:2812-2815).

Preload also reads initial theme from `localStorage` (`theme`, JSON `{value}`), falling back to `matchMedia("(prefers-color-scheme: light)")`, and sets `document.documentElement.style.backgroundColor` to `#FFFFFF`/`#000000` on DOMContentLoaded (`preload.js:40-66`, 211-214).

### 1.4 IPC channels

`IpcChannel` enum (`index.js:849-875`, duplicated `preload.js:1-27`):

| Channel | Direction | Purpose / validation |
|---|---|---|
| `desktop:bootstrap` | preload `sendSync` → main | Returns runtime info; only if sender is application profile, else `returnValue = undefined` (`index.js:2336-2341`, 2408-2410). |
| `desktop:window:minimize` | renderer → main | `window.minimize()`, state update (`index.js:2776-2779`, 2800-2803). |
| `desktop:window:maximize` | renderer → main | Toggle maximize/unmaximize (`index.js:2780-2787`, 2804-2807). |
| `desktop:window:close` | renderer → main | `closeWindow()` (macOS: quit; Win/Linux: hide if playing, else quit) (`index.js:2788-2798`, 2808-2811). |
| `desktop:common:window:close` | AUTH renderer → main | Same `closeWindow`, allowed for AUTH profile (`index.js:2812-2815`). |
| `desktop:application:install-update` | renderer → main | `updater.install()` (`index.js:2411-2414`). |
| `desktop:application:ready` | renderer → main | Language must be one of `ru/en/kk/uz`; sends pending deeplink, update-available, first-launch, probability bucket, release notes (`index.js:2415-2433`). |
| `desktop:application:theme` | renderer → main | `"light"|"dark"`; calls `window.setBackgroundColor("#FFFFFF"|"#000000")` (`index.js:2434-2441`). |
| `desktop:authorization:diagnostic` | renderer → main | Strict schema-validated auth diagnostic event; logged (`index.js:2629-2631`, 2442-2563). |
| `desktop:authorization:get-passport-login` | renderer `invoke` → main | Reads cookie `yandex_login` for domain `.yandex.ru` from `session.defaultSession.cookies` (`index.js:2632-2652`). |
| `desktop:authorization:get-yandex-uid` | renderer `invoke` → main | Reads cookie `yandexuid` for `.yandex.ru` (`index.js:2653-2665`). |
| `desktop:application:update-available` | main → renderer | Version string (`index.js:1030-1032`). |
| `desktop:application:refresh-data` | main → renderer | On focus after ≥10 min blurred/hidden (`index.js:3156-3161`). |
| `desktop:application:first-launch` | main → renderer | First launch analytics flag (`index.js:1042-1044`, 2428-2430). |
| `desktop:application:probability-bucket` | main → renderer | Update rollout bucket e.g. `"0-5"`, `"5-25"`, `"25-50"`, `"50-100"` (`index.js:585-590`, 763-770, 2431). |
| `desktop:application:load-release-notes` | main → renderer | Release notes dictionary + keys + whether to show (`index.js:1018-1029`, 2370-2403). |
| `desktop:player:state` | renderer → main | Validated object with only `isPlaying`, `canMoveBackward`, `canMoveForward` optional booleans; updates tray and suspension blocker (`index.js:2305-2314`, 2756-2775). |
| `desktop:player:action` | main → renderer | `PLAY|PAUSE|MOVE_BACKWARD|MOVE_FORWARD` (`index.js:829-834`, 1036-1038; renderer handler `app/(product)/layout-...js`). |
| `desktop:navigation:open-deeplink` | main → renderer | Internal pathname derived from `yandexmusic://` (`index.js:1039-1041`, 1348-1363). |
| `desktop:offline:sync-config` | renderer → main | Object with `fullSyncDisabled`, optional hours; clamped to ≥24h full sync and ≥30min availability sync (`index.js:2720-2745`). |
| `desktop:offline:tracks-availability-updated` | renderer → main | Stores `Date.now()` in electron-store (`index.js:2746-2750`). |
| `desktop:offline:repository-meta-updated` | renderer → main | Stores `Date.now()` in electron-store (`index.js:2751-2755`). |
| `desktop:offline:refresh-tracks-availability` | main → renderer | Cron-triggered refresh (`index.js:1045-1047`, 3378-3389). |
| `desktop:offline:refresh-repository-meta` | main → renderer | Cron-triggered full sync refresh (`index.js:1048-1050`, 3390-3400). |
| `desktop:files:save-png` | renderer → main | Payload validated: non-empty defaultPath ≤1024 chars no NUL, `ArrayBuffer` 0 < size ≤ 50 MiB; checks `.png`, PNG MIME via `file-type`, save dialog, extension re-check, `fs.writeFile` (`index.js:2317-2324`, 2666-2719). |

Every handler is registered through `createIpcEventRegistry` (`index.js:2332-2369`), which enforces `isTrustedIpcSender(window, event, expectedProfile)` (`index.js:1003-1008`): same `webContents`, same main frame, frame not destroyed, URL classified as the expected profile. Rejected IPC is logged as `"IPC rejected"`; handler exceptions are caught and logged. Events sent to the renderer (`sendToApplicationRenderer`, `index.js:1009-1014`) are dropped unless the window URL is still the APPLICATION profile.

The 18 REA "dynamic channel operations" are simply calls like `registry.registerOn(IpcChannel.WINDOW_MINIMIZE, ...)` where the channel is a computed enum member; the concrete wire strings are the table above.

### 1.5 Security and network interception

- **Navigation allow-list** (`safeRedirects`, `index.js:3038-3064`): `will-navigate` permits only `music-application://desktop` and HTTPS hosts matching `yandex.{ru,com,kz,by,uz}`, `music.(qa.)?yandex.*`, `oauth.yandex.*`, `passport.yandex.*`, `sso.passport.yandex.*`, `sso.ya.*`, with empty port. Everything else is prevented.
- **Window-open policy** (`handleExternalLink`, `index.js:3096-3125`): `setWindowOpenHandler` always returns `{action: "deny"}`. Only when the opener is the APPLICATION profile and the URL uses `http:`, `https:`, `mailto:`, `tel:` or `yandexmusic:` is it acted on (asynchronously, re-checking the opener profile): `yandexmusic:` becomes an internal deeplink; others go through `shell.openExternal`.
- **CSP / frame headers** (`framesHandler`, `index.js:3309-3344`, `3366-3374`): for subframe responses, removes `X-Frame-Options` and rewrites `Content-Security-Policy` `frame-ancestors` to include `music-application:` (so passport/oauth pages can be embedded). `frame-ancestors` in the app's own CSP already contains `'self'` plus `music-application:` (`3760...js` module `74168`).
- **CORS** (`corsHandler`, `index.js:3345-3363`): for `https://mc.yandex.{tld}` where `access-control-allow-origin` is `music-application:`, rewrites it to `music-application://desktop`; for `https://yandex.{tld}` unconditionally sets `access-control-allow-origin: music-application://desktop`.
- **Downloads disabled**: `webContents.session.on("will-download", event => event.preventDefault())` (`index.js:3261-3264`).
- **TLS certificate verification** (`setupCertificateVerification`, `index.js:3401-3469`, called before window creation at `3477`): `@yandex-music-int/electron-certificate-verification` installs a coordinator on both `session.defaultSession` (`chromium`) and `updater.netSession` (`updater`). Hosts are split into `yandexInternal` (music/strm/mds/s3/ynison/avatars/cdn/etc.), `nuc` (yandex.ru/com/kz/uz/by, ya.ru/..., desktop.app.music.yandex.net, cdn.yandex.net) and `revocationDefense` (subset of music/strm/mds/s3). Built-in trust anchors in `node_modules/@yandex-music-int/electron-certificate-verification/build/commonjs/config/defaultCertificateTrustConfig.js`: **Russian Trusted Root CA** (requires embedded SCT) and **YandexInternalRootCA** (no SCT requirement); CT log registry includes Yandex Agate 2026/2027, VK NCA 2026/2027, Ministry of Digital Development 2026/2027 logs; CT log list fetched from `https://browser-resources.s3.yandex.net/ctlog/ctlog.json` with max age 30 days (`config/certificateVerificationSettings.js`). Feature gates in main config: `CERTIFICATE_VERIFICATION_ENABLED: true`, `REVOCATION_DEFENSE_ENABLED: false` (`index.js:30`, 3450-3454). **Revocation Defense** is an optional GlobalSign-rooted revocation-only fallback with 30-day lifetime from build time (`REVOCATION_DEFENSE_LIFETIME_MILLISECONDS`, `defaultCertificateTrustConfig.js`), disabled here. After setup, both sessions `closeAllConnections()`, and the CT log list refresh is kicked off unawaited (`index.js:3464-3468`).
- **No permission handlers configured** (`setPermissionRequestHandler`, `setPermissionCheckHandler` are absent); media autoplay is allowed. No `webSecurity: false`, no remote module.
- **Auth diagnostic payload validation** (`index.js:2442-2479`) uses exact key sets and allow-listed enum values; at most 12 events per attempt (`AuthDiagnostics`, `2480-2562`). It is a diagnostic channel only, not an auth mechanism.

---

## 2. Window behavior

`createWindow()` (`index.js:1406-1434`):

```js
new BrowserWindow({
  show: false,
  center: true,
  frame: ["win32", "darwin"].includes(platform),
  titleBarStyle: "hidden",
  trafficLightPosition: { x: 16, y: 10 },
  minWidth: 768,
  minHeight: 650,
  width: 1280,
  height: 800,
  webPreferences
})
```

- **Title bar / traffic lights**: native `frame` is true on macOS and Windows, false on Linux. `titleBarStyle: "hidden"` hides the title bar while keeping native traffic lights on macOS; the traffic lights are repositioned to `(16, 10)`. No `titleBarOverlay`, no custom `title` option in BrowserWindow; the document title comes from the HTML (`<title>Яндекс Музыка</title>`). On macOS the window is shown once `ready-to-show` fires (`index.js:1431-1433`).
- **Vibrancy / material / transparency**: none. There is no `vibrancy`, `visualEffectState`, `backgroundMaterial`, `transparent`, or `backgroundColor` in BrowserWindow options. The only background coloring is `window.setBackgroundColor("#FFFFFF" | "#000000")` driven by `desktop:application:theme` from renderer (`index.js:2434-2441`) and preload's initial `documentElement.style.backgroundColor` (`preload.js:211-214`).
- **Minimum size**: 768×650 (Blood currently uses 980×640, `blood/main.blood:107-109`).
- **State persistence**: none. No `getBounds`/`setBounds`, no `electron-window-state`, no saved frame/maximized/fullscreen state. The `state` object (`index.js:393-403`) is in-memory only (`isWindowHidden`, `isMinimized`, `willQuit`, `lastWindowBlurredOrHiddenTime`, `deeplink`, `player` flags). Launch size/position are always 1280×800 centered.
- **Multi-window**: single `BrowserWindow`, created once (`index.js:3478`). New windows are denied by `setWindowOpenHandler` (`index.js:3102-3125`). Passport user menu and login are embedded iframes, not separate windows.
- **Drag regions**:
  - On every `did-finish-load`, the main process injects CSS (`index.js:3237-3249`): `a, button, input, textarea, select` inside body get `-webkit-app-region: no-drag`; `.passp-page` gets `-webkit-app-region: drag`.
  - On `did-navigate` to an AUTH-profile URL (Windows/Linux only path `createCustomTitleBar` called at `3494-3496`, but injection itself is keyed to AUTH profile), main injects a custom 32px-tall drag bar (`#ym-title-bar`, `-webkit-app-region: drag`, fixed top, z-index 9999) with a 46×32 close button (`#ym-close-button`, `no-drag`, hover `#f23f42`) calling `musicDesktopCommon.window.close()` (`index.js:2825-2908`). On macOS this injection is not installed because `createCustomTitleBar` is only invoked on Win/Linux, though the CSS rule for `.passp-page` still applies.
  - The main app's own header/window controls are rendered by Next.js; on Windows/Linux it shows custom minimize/maximize/close buttons using `window.musicDesktop.window.*` (`app/_next/static/chunks/7161...js`).
- **Fullscreen**: no explicit fullscreen IPC. On macOS, closing a fullscreen window is handled in the `close` listener (`index.js:3207-3223`): if fullscreen, it waits for `leave-full-screen` then hides the window instead of closing. Fullscreen itself is the native green zoom/traffic-light behavior.
- **Close-to-hide / quit semantics**:
  - macOS: `close` event is prevented unless `state.willQuit` is set (`before-quit` sets it, `index.js:3169-3171`). Closing therefore hides the window (`toggleWindowVisibility(window, false)` → `window.hide()`, `setSkipTaskbar(true)`), keeping the app running. `app.on("activate")` shows the window again (`index.js:3166-3168`). `window-all-closed` quits only on Windows/Linux (`index.js:3172-3176`). `desktop:window:close` IPC on macOS calls `app.quit()` directly (`closeWindow`, `2788-2798`), so in-app titlebar close quits whereas the traffic-light close hides — an intentional distinction.
  - Windows/Linux: `close` is not intercepted; `window-all-closed` quits. The app's `closeWindow()` hides the window if audio is playing, otherwise quits (`2788-2798`). A tray icon exists only on Windows/Linux (`setupTray`, `1162-1171`, called at `3480-3482`); on macOS there is **no tray/menu-bar status item at all**.
- **Single instance**: `requestSingleInstanceLock()` is called at module load (`index.js:1385`); if not first instance the new process calls `app.quit()` (`1403-1405`). The first instance's `second-instance` handler restores a minimized window, treats the last command-line arg as a deeplink if it matches `yandexmusic://`, shows the window, and logs (`1386-1402`). On macOS additionally `open-url` events deliver deeplinks.
- **Window show/hide state**: `toggleWindowVisibility` (`index.js:1172-1184`) updates `state.isWindowHidden/isMinimized` and refreshes tray menu. Window events `show/hide/minimize/maximize/restore` update flags and trigger data refresh on maximize/restore (`3183-3206`).

---

## 3. Tray, menu, shortcuts, now-playing, deeplinks, updater, lifecycle

### 3.1 Menus and tray

- **macOS application menu** (`createContextMenu`, `index.js:1185-1295`; `setupSystemMenu`, `1296-1298`, always called at `3479`):
  - App menu (labels from RU/EN/KK/UZ dictionaries `index.js:780-785`): About (`role: about`), “Check updates” → `updater.check()`, separator, Terms of use (`shell.openExternal(TERMS_OF_USE_URL)`), Recommendation rules, Support chat (`https://yandex.ru/chat?context={"entrypoint":"web_desktop"}#/user/ee219...`), separator, Hide (`role: hide`), Close Yandex Music (`CmdOrCtrl+W`, calls `toggleWindowVisibility(window, false)` — hides rather than quits), Quit (`role: quit`).
  - Edit menu with standard roles/accelerators: Undo `Cmd+Z`, Redo `Shift+Cmd+Z`, Cut/Copy/Paste/Select All.
  - Window menu: Minimize `Cmd+M` (`role: minimize`). Note: no Zoom/Fullscreen item, no playback items on macOS.
  - On Windows/Linux `createContextMenu` returns an empty template (`1187-1293`), so no application menu bar.
- **Tray** (`setupTray`, `index.js:1162-1171`): constructed only on Windows/Linux (`3480-3482`). Icon: `resources/assets/icon.ico` on Win/macOS fallback; `createPngIcon` on Linux uses `resources/assets/icons/icon_{16,22,24,32,48}x*.png` (`1054-1078`; these files are present in `Contents/Resources/assets/`). Tooltip = localized product name. Single click and double click toggle window state (`toggleWindowState`, `838-848`: shows if hidden, restores if minimized, otherwise minimizes). Context menu (`createContextMenu$1`, `1079-1158`): Show/Hide (label roll-up/unwrap), Check updates, separator, Play/Pause (depending on last reported player state, sends `desktop:player:action`), Previous/Next track (enabled by `canMoveBackward`/`canMoveForward`), separator, About submenu (Terms, Recommendations, Support), separator, Quit. The menu is rebuilt whenever player state/window state changes (`updateTrayMenu`, `1159-1161`, called from player IPC, window events, `toggleWindowVisibility`, `toggleWindowState`).
- **Global shortcuts / media keys**: no `globalShortcut` registration in main/preload, no `MediaSession` main-process integration. **Now Playing / media keys** are handled entirely in the renderer via the W3C Media Session API (`navigator.mediaSession` in `app/_next/static/chunks/app/(product)/layout-96e01d0e5659cf99.js` around the media-session controller): sets `MediaMetadata` (title, artist, album, cover artwork 40–400px from `coverUri`), `playbackState` (`playing`/`paused`), `setPositionState({duration, position})`, and action handlers `play`, `pause`, `stop`, `seekto`, `previoustrack`, `nexttrack` (prev/next enabled based on queue actions). This relies on Chromium/Electron MediaSession integration with the OS, not Electron APIs.
- **Player state IPC**: renderer subscribes to Sonata player state and calls `window.musicDesktop.player.reportState({isPlaying, canMoveBackward, canMoveForward})`; main records state, refreshes tray menu, and toggles `powerSaveBlocker` (`index.js:2756-2775`). Main can send `desktop:player:action` (`PLAY`, `PAUSE`, `MOVE_BACKWARD`, `MOVE_FORWARD`) from tray menu; renderer maps them to `togglePause/moveBackward/moveForward` (`index.js:829-834`, layout chunk).

### 3.2 Deep links / protocol handler

Scheme `yandexmusic://` (`YANDEX_MUSIC_SCHEME`, `index.js:1325-1327`), registered in Info.plist (`CFBundleURLSchemes`) and at runtime: if not default protocol client, `app.setAsDefaultProtocolClient("yandexmusic")` on startup (`1364-1371`).

Sources of deeplinks:
- Startup argv: `process.argv.pop()`; if it matches `^yandexmusic://` (case-insensitive), stored in `state.deeplink` (`1364-1368`).
- macOS `app.on("open-url")` registered before app ready to buffer into `state.deeplink` (`1372-1376`), and again after window creation to navigate immediately (`handleDeeplink`, `1378-1384`).
- `second-instance` command line last argument (`1388-1401`).
- Renderer `window.open("yandexmusic://...")` via `setWindowOpenHandler` (`3118-3121`).

Normalization (`transformUrlToInternal`, `1331-1347`): strips `yandexmusic://` (case-insensitive), ensures leading `/`, validates decoded pathname: rejects `../` or `..\` segments and residual encoded `%25`, `%2e`, `%2f`, `%5c` (`isSafeUrlPathnameAfterDecode`, `889-915`). Valid path is sent via `desktop:navigation:open-deeplink`; invalid path logs warning, focuses window, clears pending deeplink. Renderer maps internal path to Next router push (`layout` chunk, handler around bytes ~39193–39400; maps URL routes and calls `router.push`; ignores unknown if not a known route). Pending deeplink is delivered on `desktop:application:ready` (`2422-2424`).

### 3.3 Updater

`Updater` class (`index.js:597-771`), singleton `getUpdater()` (`772-780`):

- Backed by `electron-updater` 6.6.2; config read from `Contents/Resources/app-update.yml` (generic provider `https://desktop.app.music.yandex.net/stable/`, `useMultipleRangeRequest: true`, cache dir `yandexmusic-updater`; on macOS cache base is `app.getPath("cache")`/updaterCacheDirName, i.e. `~/Library/Caches/yandexmusic-updater`).
- `autoDownload = false`, `autoRunAppAfterInstall = true`, `disableDifferentialDownload = false` (`609-612`). Logger bridged to `electron-log`.
- Polling: `start()` checks immediately and every `UPDATE_POLL_INTERVAL_MS` = 1,800,000 ms (30 min) (`732-737`, config line 30); started after URL load (`3498`).
- On `checkForUpdates()`: applies `updateInfo.commonConfig` via `Object.assign(config.common, commonConfig)` (`650-655`, `38-40`), which can remotely override `SHOW_RELEASE_NOTES`, `UPDATE_POLL_INTERVAL_MS`, `DEPRECATED_VERSIONS`, `CERTIFICATE_VERIFICATION_ENABLED`, URLs, etc.
- Rollout gating: `clientUpdateProbability = parseInt(deviceId, 16) % 101`; bucket strings `0-5`, `5-25`, `25-50`, `50-100` (`585-590`, `752-770`). Download only if `clientUpdateProbability <= updateProbability && updateProbability > 0`; bucket sent to renderer on `ready`. (Note `parseInt` on a 64-hex-char string loses precision, but is deterministic cross-platform.)
- Deprecated versions: if current version satisfies `config.common.DEPRECATED_VERSIONS` (semver range), download immediately and auto-install on `update-downloaded` without user prompt (`591-596`, `616-626`, `665-669`).
- When a higher version arrives while another is downloading/downloaded, cancels previous download (`633-649`, `680-696`). `powerSaveBlocker` is enabled during download (`enableSuspensionBlocker`, `565-584`, `702`, disabled on finish/cancel/error).
- `update-downloaded` sets `latestAvailableVersion` and notifies renderer listeners via `desktop:application:update-available`. Renderer shows an in-app toast with “Update” button, which sends `desktop:application:install-update`; main calls `autoUpdater.quitAndInstall()` with `state.willQuit = true` (`746-751`). No native notification, no silent auto-install except deprecated versions.
- `onUpdateListeners` registered after URL load (`3499-3501`) to send `update-available` if a version was already downloaded before renderer `ready`; `desktop:application:ready` also replays `updater.latestAvailableVersion` (`2425-2427`).
- Release notes fetched independently from `${UPDATE_URL}release-notes/${language}.json` with `electron.net.fetch(..., {cache:"no-store"})` (`2251-2264`), filtered to ≤ current version and sent on `desktop:application:load-release-notes`; `needToShowReleaseNotes` compares electron-store `version` with current app version and `SHOW_RELEASE_NOTES` (`458-468`, `2370-2403`).
- Updater network session (`autoUpdater.netSession`) is the second session covered by certificate verification (`3444-3447`).

### 3.4 Notifications, auto-launch, power/sleep

- **Notifications**: no Electron `Notification` usage in main/preload; no native notification for updates (renderer toast only). Renderer may use web APIs/services (not part of shell). No notification permission handler.
- **Auto-launch / login items**: none. No `app.setLoginItemSettings`, no LaunchAgent/helper code, no `openAtLogin` anywhere in `index.js`/`preload.js`.
- **Power / sleep**: `powerSaveBlocker.start("prevent-app-suspension")` while playing (`toggleAppSuspension(isPlaying)` from `desktop:player:state`, `index.js:565-584`, `2764-2767`) and while downloading an update (`702`). No `powerMonitor` listeners (no sleep/wake/resume hooks), no `systemPreferences` usage.
- **Renderer activity gating**: `document.visibilitychange` pauses/reconnects Ynison WebSocket; offline/online probes (`/generate_204` via `api.browser.yandex.ru`) implemented in renderer chunks (`761...js` module `42953`, layout chunk).
- **Background tasks** (`handleBackgroundTasks`, `index.js:3375-3400`): two `node-cron` schedules with randomized minute and every 5–10 min (availability) / 30–35 min (full sync). They skip if `state.isWindowHidden`; availability refresh fires when `tracksAvailabilityUpdatedAt` missing or older than config (default 30 min, min 30 min); repository meta refresh fires when not disabled and timestamp older than default 24h (min 24h). Config comes from renderer via `desktop:offline:sync-config` (`2720-2745`), persisted timestamps via two IPC events.
- **Focus refresh**: `lastWindowBlurredOrHiddenTime` set on blur/hide/minimize; on focus/maximize/restore if ≥ `REFRESH_EVENT_TRIGGER_TIME_MS` (600,000 ms = 10 min) main sends `desktop:application:refresh-data`, causing renderer to reload experiments/library (`index.js:3156-3206`; renderer handler in layout chunk).
- **Crash handling** (`handleCrash`, `index.js:3065-3080`): on `render-process-gone`, logs reason+exitCode; if reason `crashed` → `app.relaunch({args: process.argv.slice(1)})` then `app.exit(0)`; if `oom` → `app.exit(0)` without relaunch. Uncaught main-process errors are logged (`handleUncaughtException`, `3250-3260`) plus `electron-log` errorHandler `startCatching({showDialog:false})`.

---

## 4. Auth and tokens

Official desktop uses **Passport web OAuth implicit flow** (web login inside the Electron session) plus API calls with the OAuth token. There is no device-code flow, no refresh token, no custom backend token service.

### 4.1 OAuth configuration

Renderer config (`app/_next/static/chunks/3760.75dba9b7dbded462.js`, webpack module `33760`, built from module `97373`):

```js
oauthCredentials: { host: "https://oauth.yandex." + tld, clientId: "97fe03033fa34407ac9bcf91d5afed5b" },
passportCredentials: { host: "https://passport.yandex." + tld, origin: "music_desktop" },
player: { secretKey: { darwin: "uz0zSpaYCLmgk6C7YLdo5F", win32: "kzqU4XhfCaY6B6JTHODeq5", linux: "uVNvVMAvdrvjtwN0VlhEt2", web: "7tvSmFbyf5hJnIHhCimDDD" } },
```

Supported TLDs: `ru, com, kz, by, uz, kg` (`chunk 3025...js` module `4182` and `3760...js` module `31884`; `preload.js:117` only lists `ru, com, kz, by, uz` for auth-page trust classification, so `kg` auth redirects would classify as UNTRUSTED unless rewritten elsewhere — worth noting as a quirk). Passport origin is `music_desktop` (sometimes overridden by experiments via `setPassportOriginResolver`, layout chunk around bytes ~19989 / module `22383`).

### 4.2 Login flow (renderer chunk `3025.0ae1eb16db7f30a5.js`, module `23025`; oauth page `app/(technical)/oauth/page-7460846dcf9fe758.js` module `68306`)

Desktop-specific `Authorization` subclass `eA extends eL` (module `23025`):

- On construction, loads `passportLogin` via IPC `getPassportLogin()` (`window.musicDesktop.authorization.getPassportLogin`) and `yandexUid` via `getYandexUid()`, using `Promise.allSettled`; when both settle, calls `setDataIsLoaded()` and `check()`.
- `check()` rules (all reported through auth diagnostics):
  1. `passportLogin` empty/missing but token present → decision `remove-token-reload`: `removeToken()` (localStorage `oauth`), `location.reload()`.
  2. Token missing and `passportLogin` present and not on `/oauth` page → `redirect-authorization`: navigate to `authorizationUrl`.
  3. Passport login string and token-owner login string both present and differ → `redirect-oauth`: navigate to `oauthUrl`.
  4. Otherwise `continue`.
- `authorizationUrl` = `${passportHost}/auth?noreturn=1&origin=music_desktop&language=<lang>&retpath=<oauthUrl>`.
- `oauthUrl` = `${oauthHost}/authorize?response_type=token&display=popup&scope=music:content&scope=music:read&scope=music:write&client_id=97fe03033fa34407ac9bcf91d5afed5b&redirect_uri=<origin>/oauth?redirectUri=<currentPath+Query>&language=<lang>&state=<oauthState>&origin=music_desktop&language=<lang>`. `redirect_uri` is always `music-application://desktop/oauth?...` (origin is the custom protocol). Requested scopes: `music:content`, `music:read`, `music:write`.
- `oauthState` is generated as `Math.round(1e11 * Math.random()).toString(16)` and stored in localStorage `oauthState` with `expires: 1` (1 day); invalidated/recreated when empty (`updateOauthState`).
- OAuth callback page (`/oauth`): reads `window.location.hash`, parses `access_token`, `expires_in`, `state`, optional `error`; clears `ymUid` and `isServiceWorkerCacheEnabled` from localStorage; removes `window.location.hash`; if `expires_in && access_token && state`, calls `authorization.setToken({expiresIn: parseInt(expires_in,10), token: access_token, state})`, otherwise throws/reports `Error on OAuth page`. Then redirects to `redirectUri` from query (origin + path). Diagnostics: `oauth-callback` result `token|error|malformed|missing`, state presence, TTL bucket (`missing|invalid|lt-1d|1-30d|gt-30d`). On `setToken`: if state missing/mismatch, skips write and reports `state-missing`/`state-mismatch`; otherwise writes `oauth` and reads it back, reporting `stored` or `readback-missing`.
- Token owner login is populated by product layout after `/account/about` loads: `authorization.setTokenOwnerLogin(v.account.data.login)` (`app/(product)/layout-96e01d0e5659cf99.js`, around bytes ~91098) and `authorization.check()` is invoked there as well.
- Token getter: `get token() { return this.storage.get("oauth") || undefined }` in desktop subclass (requires passportLogin for base class getter in `eL`; `eA` overrides to direct read, but `check()` runs after auth load).
- Base auth redirect handler (`setRedirectHandler`) performs `window.location.assign(url)`; it also handles account switching/deeplinks in the non-desktop implementation (chunk `911...js`), while the desktop build uses Passport's embedded user widget (see below).

### 4.3 Token storage, expiry, logout, account switching

- **Storage**: localStorage key `oauth` on origin `music-application://desktop`, written through the renderer `LocalStorage` wrapper (`chunk 819-9e3e666cc3dab9a5.js`, module `53647`): `setItem("oauth", JSON.stringify({value: token, expires: Date})`. `expires` is computed as `expires_in / 86400` days from now and stored as ISO date; on `get`, if `Date.now() > new Date(expires).getTime()`, the item is removed and `null` returned (`StorageKeys` enum module `15253`: `Oauth="oauth"`, `OauthState="oauthState"`, `YandexLogin="yandex_login"`, `YandexUid="yandexuid"`, `SessionId="Session_id"`, etc.). **No encryption / no `safeStorage` / no keychain call is used for the token.** It lives in Chromium's Local Storage LevelDB under the Electron `userData` directory (`~/Library/Application Support/YandexMusic/Local Storage/leveldb` for this package name) in clear JSON. Passport cookies (`yandex_login`, `Session_id`, `yandexuid`) live in Chromium's cookie store (`~/Library/Application Support/YandexMusic/Cookies`, Chromium-encrypted via OS keychain/crypto).
- **Expiry / refresh**: no refresh token flow; when `oauth` expires, `storage.get` deletes it; next auth check sees passport login + missing token and redirects through Passport `/auth` → `/authorize` (SSO cookies make this mostly transparent). No background refresh.
- **401 handling** (`chunk 761...js`, module `55267`): API client wraps resources; on 401 it calls `accountResource.about(undefined, {cacheControl:"no-cache"})`. If that succeeds → `account-validation: keep-session` and the original error is returned (no token deletion). If that fails with 401 → diagnostics `attempt-start` trigger `confirmed-401`, `account-validation: redirect-authorization`, and `redirectToAuthorizationUrl()` (Passport `/auth`). Other failures → `decision: none`. No token removal on 401.
- **Logout**: handled by the embedded Yandex Passport user widget iframe (`User` component from passport, layout chunk around bytes ~19989–24400): `origin: music_desktop`, `project: music`, `retpath: current href`, `queryParams: {uid, music.locales, l10n, music.showBugReport, music.showSettings, music.chatContext, music.chatUtmSource, target:"_blank", origin}`. On menu callback events `logout`, `logout-master`, `account-action`, `user-item` (and settings/settings bug report) renderer removes localStorage keys `ymUid` and `isServiceWorkerCacheEnabled`; Passport itself clears cookies. There is no dedicated "logout" IPC or token-delete endpoint. Next auth `check()` sees no passport cookie + token → removes token and reloads. Logout from Passport also affects browser Passport cookies (shared Chromium profile).
- **Account switching / multi-auth**: no custom UI; Passport widget can switch accounts (it uses Passport multi-account UI). Web chunk `911...js` has an iframe POST to passport `change_default` with `uid` and `yu` (`yandexuid`), retpath `/login-status` for web builds; the desktop app has no `login-status` route in `app/` (`ls app` shows no login-status.html), and desktop `check()` instead compares `yandex_login` cookie with API `account.data.login`, redirecting to OAuth on mismatch. `yandexuid` cookie is fetched via `getYandexUid` and exposed to analytics. `passportUid` from `/account/about` is used as `x-yandex-music-multi-auth-user-id` and Ynison `multiAuthUserId`.
- **Auth diagnostics** (`chunk 1777...js` module `99890`, `index.js:2442-2563`): structured `attempt-start`, `oauth-callback`, `token-storage`, `authorization-decision`, `account-about`, `account-validation`, `passport-state-read` events; includes only enum values/TTL buckets, never raw token/login. Sent via `desktop:authorization:diagnostic` and logged at info level with `schemaVersion: 1`, `attemptId`; cap 12 events/attempt.

### 4.4 Device identity and request headers

Device identity (main, `index.js:404-505`, `2193-2213`; renderer `chunk 3025...js` module `47720`, `chunk 2499...js` module `85230`):

- `uuid`: random UUIDv4 persisted in electron-store key `uuid` (`getUuid`, `486-494`).
- `deviceId`: if not cached in store key `deviceId`, `sha256([os.hostname(), os.platform(), os.machine(), os.totalmem(), first globally-unique MAC].join(","))` as hex (`generateDeviceId`, `429-431`, `495-505`).
- `deviceHostname`: `os.hostname().slice(0,50).trim()` (`2193-2194`).
- Runtime info frozen and sent via bootstrap; `deviceInfo` serialized as `manufacturer=; model=; uuid=<uuid>; os=darwin; os_version=; device_id=<sha256>; clid=0` (`chunk 3025...js` module `47720`).

Client header value (`chunk 2499...js` module `85230`, `chunk 8438` module `8438`, `module 55956`, `chunk 1777...js` module `30282`): `"YandexMusicDesktopApp" + platformLabel + "/" + version`, where platform labels are `Windows|MacOS|Linux` (note `MacOS`, not `darwin`). For 5.133.2 on macOS this is **`YandexMusicDesktopAppMacOS/5.133.2`**.

HTTP header builder (`app/_next/static/chunks/3881-ce533225094f1725.js`, `createRequestHeadersFromParams`):

```
authorization: "OAuth <oauth token>"            (only when token present)
x-yandex-music-client: "YandexMusicDesktopAppMacOS/5.133.2"
accept-language: <language code>                (from i18n storage, e.g. ru/en)
x-yandex-music-device: manufacturer=; model=; uuid=...; os=darwin; os_version=; device_id=...; clid=0
x-yandex-music-multi-auth-user-id: <passportUid> (when known; resource common param/hook)
x-yandex-music-without-invocation-info: "1"     (default true)
x-request-id: <uuid>                            (module 20049 / 54020, per request; retries append .<retryCount>)
x-yandex-music-crowdtest-token: <token>         (optional hook, module 20049)
```

API base is `https://api.music.yandex.<tld>` with per-resource `params.common: {oauth: token, client, device, language}` (`chunk 3025...js` lines/module `23025`, e.g. accountResource, file info resource). **No custom `User-Agent` is set by first-party code** — Electron's Chromium default UA is used; the `user-agent` only appears in a header-normalization helper (`chunk 3594...js`, `optionsConverter`, around bytes ~51930). There is **no request signing for REST API calls**; signing exists only for media URLs (`/get-file-info` HMAC-SHA256 with the per-platform `player.secretKey.darwin = uz0zSpaYCLmgk6C7YLdo5F`, base64 without padding, message `${ts}${trackId}${quality}${signCodecs}transport`; see `file_info_endpoint` equivalent in the official chunk and Blood's existing implementation in `blood/app/net.blood:59-86`).

Retry policy (`index.js:62-174` for main net client; renderer chunk `1777...js` module `71242`): default timeout 10,000 ms via `AbortController`; retries for HTTP 408, 429 (2s, 5s), 500/502/503/504 (1s/3s), NON_HTTP_ERROR (1s,1s), TIMEOUT (0.5s); default total request limit 3; renderer retry config uses 1s/2s constant backoff, total limit 2.

### 4.5 Cookies and session

- Uses `electron.session.defaultSession` (shared with Chromium). Reads cookies via `session.defaultSession.cookies.get({name, domain:".yandex.ru"})` (`index.js:207-216`, `2636-2665`).
- `x-yandex-music-crowdtest-token` optional; experiments/headers mostly from API responses. `yandexuid` used by ErrorBooster payload (`getUserYandexId`, `index.js:207-216`, `266-274`) and auth diagnostics.
- Certificate verification alters TLS trust for Yandex internal CA / NUC only on listed hosts (see §1.5). `NSAppTransportSecurity` in Info.plist has `NSAllowsArbitraryLoads: true` + local networking exceptions (Electron default for web content).

---

## 5. Settings, storage, logging, crash reporting, flags

### 5.1 Paths and files

- **Electron userData**: `~/Library/Application Support/YandexMusic` (electron-store default `app.getPath("userData")`, `electron-store/index.js` lines 15/63; `app.getName()` = package `name` `"YandexMusic"`). Contains chromium profile dirs: `Local Storage/leveldb` (all renderer localStorage including `oauth` token), `Cookies` (Passport), `Session Storage`, `Cache`, `Code Cache`, `GPUCache`, `IndexedDB`, `Service Worker`, `Network`, plus `config.json` (electron-store), `.updaterId` (electron-updater staging UUID), `Preferences`, etc.
- **electron-store** `const store = new Store()` (`index.js:442`) → `userData/config.json`. Keys (`StoreKeys`, `432-441`): `version`, `hasRecentlyLaunched`, `uuid`, `deviceId`, `deviceSoftwareRevision`, `deviceCpuRevision`, `tracksAvailabilityUpdatedAt`, `repositoryMetaUpdatedAt`. Accessed through `useCachedValue` for deviceId/timestamps (`443-457`); `isFirstLaunch()` uses presence of `version`/`hasRecentlyLaunched`; `isRevisionChanged()` stores MD5 hashes of software/hardware info to log only on change (`481-485`, `2214-2235`, `3265-3303`). Store is plaintext JSON (no encryption).
- **Logs**: `electron-log` 5.4.3 (`Logger.setupLogger`, `index.js:388-392`, `3470`). Default file transport path on macOS is `~/Library/Logs/YandexMusic/main.log` (`electron-log/src/node/NodeExternalApi.js:17`), scope-aware format `[date] [level] (scope) ...` (`index.js:17-29`). Console and file transports both use custom format. `Logger.startCatching({showDialog:false})` plus `process.on("uncaughtException")` catches main errors.
- **Updater cache**: `~/Library/Caches/yandexmusic-updater` (`app-update.yml` `updaterCacheDirName`).
- **No dedicated download directory**; downloads blocked; offline tracks stored in browser storage (Cache API/IndexedDB) under userData.

### 5.2 Renderer storage keys and caches

localStorage wrapper (`chunk 819...js` module `53647`) stores JSON `{value, expires?}` with optional day-based expiry. Keys enum (`chunk 3025...js` module `15253`): `theme`, `AllowAnalyticsLogs`, `navbarCollapsed`, `sessionHistoryState`, `Session_id`, `ymPlayerRepeatMode`, `ymPlayerVolume`, `ymPlayerPrevVolume`, `ymPlayerShuffle`, `ymPlayerQuality`, `ymUid`, `yandex_login`, `yandexuid`, `oauth`, `oauthState`, `forcedLoginAttempt`, `forcedLoginSuppressed`, onboarding flags, `SavedUserLanguage`, `ExEx`, `contentRestrictionEnabled`, `EqualizerConfig`, metrics debug keys, `overwrittenExperiments`, `isServiceWorkerCacheEnabled`, `offer`, `offlineMode`, `navbarDownloadBarIsHidden`, `offlineDegradation`, `desktopPaywall`, `liteVersionMode`, `downloadMobileApp`, `mainPageEntryPointPlayedAnimations`, `hideDeeplinkAndOnelink`, `ynisonDeviceId`, `crossFadeMode`, `CustomPlayerThumbConfig`, `buySubscriptionParams`, `EnableCrossfadeDebugMode`, `EnableBurstDebounceDebugMode`, `ConcertLocation`, `wizardRefresh`. Theme is stored under `theme` as `{value:"light"|"dark"}`; if absent, preload chooses from `prefers-color-scheme`, and renderer toggles theme + calls `app.setTheme` IPC.
- **Session storage** wrapper `fW` (`module 53647`) for transient keys. **Cookies** helper `MJ("client desktop", "cookie")` for cookie/platform.

Service worker / offline caching (`app/service-worker-cache.js`, `app/ya-music-service-worker.js`, `app/mockServiceWorker.js`):

- Workbox 7.4.0 runtime with per-client config via `postMessage({type:"SET_CACHE_CONFIG", payload})` and `GET_CACHE_CONFIG`; cache names keyed by puid: `music-landing-blocks-<puid>`, `music-landing-skeletons-<puid>`, `music-images`, `music-account-about-<puid>`, `music-account-experiments-<puid>`.
- Intercepts API GET requests matching `https://api.music.yandex.<tld>/*` (capture pattern generated in `chunk 761...js` module `59174`). `network-first` with 3s timeout for landing blocks/skeletons/account about/experiments; `cache-first` 24h for images from `avatars.yandex.net` `/get-music-*`; `no-cache` requests bypass cache; account/about cache validated by uid+login; cache expiry 24h (max 200 entries for blocks/skeletons/images, 1 for account). Service worker is enabled/disabled via localStorage `isServiceWorkerCacheEnabled` and experiment `WebNextServiceWorkerCache`; started/stopped from `chunk 2499...js` module `89319`.
- Offline mode: localStorage `offlineMode`, `offlineDegradation`; Ynison websocket and API clients use `navigator.onLine` + probe `https://api.browser.yandex.ru/generate_204` (`chunk 761...js` module `42953`, config); downloaded tracks/file storage implemented in renderer via FileStorage over browser storage (IndexedDB/Cache), metadata in IndexedDB (`music_plays_1.0.0` for plays; repositories/entities/cache in IndexedDB). Offline background refresh schedule controlled via `desktop:offline:sync-config` and persisted timestamps (see §3.4).
- Experiments: fetched from API `/account/experiments/details` (cached by SW), stored/checked through `experiments` store; localStorage `overwrittenExperiments` allows local overrides; feature flag names are listed in `chunk 2940...js` (e.g. `WebNextYnisonActivityInterception`, `WebNextServiceWorkerCache`, `WebNextForcedLogin`, `WebNextDesktopPaywall`, `WebNextOtelTechMetrics`, etc.). Main-side flags come from compile-time `config.common` (`index.js:30`) overridable by updater `commonConfig` (`index.js:38-40`, `652-655`): `SHOW_RELEASE_NOTES` (false), `CERTIFICATE_VERIFICATION_ENABLED` (true), `REVOCATION_DEFENSE_ENABLED` (false), `REFRESH_EVENT_TRIGGER_TIME_MS` (600000), `UPDATE_POLL_INTERVAL_MS` (1800000), `UPDATE_URL`, `SUPPORT_URL`, `TERMS_OF_USE_URL`, `RECOMMENDATIONS_URL`, optionally `DEPRECATED_VERSIONS`.

### 5.3 Crash/telemetry/error reporting

- Main logging via `electron-log` (console+file, scoped). Error-level log messages are forwarded to **ErrorBooster** (`getErrorBoosterTransport`, `index.js:311-349`; `ErrorBooster` class `255-310`): POST to `https://yandex.ru/clck/click` with `Content-Type: text/plain;charset=UTF-8`, `Accept-Encoding: deflate, gzip, br`, payload `/path=690.2354/vars=-region=.../-yandexid=.../-loggedin=.../-project='music.frontend.desktop'/-env=.../-platform=desktop/-version=5.133.2/-page=.../-msg=.../-level=error/-stack=.../-source=.../-additional=.../cts=<ms>/*`; attaches `yandexuid` cookie value as `-yandexid`; batches of 3 when offline, retry every 10s; uses `electron.net.fetch` via `ElectronNetHttpClient` with retry/timeout (`175-200`, `62-174`).
- Renderer telemetry: OpenTelemetry-style logs/metrics export to `https://telemetry.music.yandex.net/telemetry/frontend` with `X-Yandex-Music-Client` header, 60s default interval (`chunk 761...js` module `90692`, `80750`); RUM to `https://yandex.ru/clck/click` with `project:'music.frontend.desktop'`; Yandex Metrika counter `0x65cd571` (106...? see module `8193` / `10466`; config `metrika` enabled), plus `rumScript.js`/`errorBoosterScript.js` assets in `app/`. Renderer logger supports secure-field redaction (`secureFields` includes cookie/authorization/x-ya-* headers, `chunk 1777...js` module `98939`); main logger passes those to ErrorBooster only for error-level logs (payload fields incl. err stack/message/additional OS info).
- Main crash relaunch as described in §3.4. Renderer error boundary logs via renderer logger (`layout` chunk module `19129`). No Sentry/Crashpad config in main beyond Electron defaults.

---

## 6. Concrete gaps vs Blood (native macOS client)

Blood current state (baseline): `blood/main.blood`, `blood/app/net.blood`, `blood/app/app.blood`, `blood/kit/window.blood`, `blood/kit/mac.blood`, `blood/Info.plist`, `blood/package.blood`. Network is curl subprocess (`/usr/bin/curl`) in background worker; token in `~/Library/Application Support/yandexmusic-blood/token` 0600 (`net.blood:498-577`); OAuth device flow with client `23cabbbdc6cd418abb4b39c32c41195d` + embedded secret (`net.blood:4-10`, `369-385`); settings flat file `dark/quality/volume` (`net.blood:579-624`); AppKit window via BloodKit (`kit/window.blood:54-78`, menu only Quit at lines 39-52; `main.blood:107-109`); Info.plist has no URL types or category (`blood/Info.plist`).

Priority legend: **P0** parity-critical for auth/OS integration and daily usability, **P1** shell/window parity, **P2** polish/advanced integration, **P3** lower priority offline/telemetry.

| # | Gap | Official behavior / evidence | Blood current | Priority | Implementation notes in Blood |
|---|---|---|---|---|---|
| 1 | API client identity headers | `x-yandex-music-client: YandexMusicDesktopAppMacOS/5.133.2`; `x-yandex-music-device: manufacturer=; model=; uuid=<uuid>; os=darwin; os_version=; device_id=<sha256>; clid=0`; `x-yandex-music-multi-auth-user-id: <puid>`; `x-yandex-music-without-invocation-info: 1`; `accept-language: <lang>`; `x-request-id: <uuid>`; no custom UA; OAuth header `Authorization: OAuth <token>` (`chunk 3881...js`, `chunk 2499...js`, `chunk 3025...js` module `47720`, `index.js:429-505`) | Sends `Yandex-Music-Client: YandexMusicDesktopAppWindows/5.95.0` (wrong name, no `X-`, wrong platform/version) plus curl `-A` same old UA, fixed `Accept-Language: ru`, no device/multi-auth/request-id (`net.blood:116-146`) | **P0** | Cheap fix in `curl_run`/`curl_json`: send `-H "x-yandex-music-client: YandexMusicDesktopAppMacOS/<app version>"`, build and persist `uuid` (v4) and `device_id` (sha256 of host info, or simpler stable random hex; official uses host+platform+machine+mem+mac sha256), add `x-yandex-music-device`, `x-yandex-music-multi-auth-user-id` (from `/account/about` uid), `x-yandex-music-without-invocation-info: 1`, `x-request-id` per request; remove fake `-A` (or keep curl default); localize Accept-Language from settings. |
| 2 | Media signing key/quality | macOS key `uz0zSpaYCLmgk6C7YLdo5F` in production config (`3760...js` module `33760`); `DESKTOP_CLIENT` includes app version/platform | Uses Windows key `kzqU4XhfCaY6B6JTHODeq5` and 5.95 Windows string (`net.blood:9-10`, `59-86`) | **P0** | Switch `DESKTOP_SIGN_KEY` to `uz0zSpaYCLmgk6C7YLdo5F` (or per-platform selection if more platforms later). Keep endpoint query format; check `sign` stripping `=`. |
| 3 | Login flow parity (Passport web OAuth implicit vs device flow) | Official: renderer navigates to `https://passport.yandex.<tld>/auth?noreturn=1&origin=music_desktop&language=..&retpath=<oauthUrl>`; OAuth `/authorize` with client `97fe03033fa34407ac9bcf91d5afed5b`, scopes `music:content music:read music:write`, response_type token, redirect to `music-application://desktop/oauth?redirectUri=..&language=..&state=<hex>`, hash `access_token/expires_in/state`; token only stored if state matches; `oauth` page clears hash and redirects (`chunk 3025...js` module `23025`, `oauth` page module `68306`, `3760...js` module `33760`) | Blood uses OAuth device code (`/device/code`, polling `/token`) with old client id + client secret; shows user code on `https://ya.ru/device`; no Passport cookies/state/yandex_login/yandexuid | **P0** (parity) / P1 (if device flow still works, treat as fallback) | Interactive JS login cannot be done with curl alone. Options: embed `WKWebView` (WebKit framework via ObjC FFI) pointed at Passport auth URL, intercept navigation to `music-application://desktop/oauth...` via `WKNavigationDelegate`/`decidePolicyForNavigationAction` (or register scheme + NSAppleEvent), parse fragment `access_token/expires_in/state`; or open system browser with custom URL scheme callback (`yandexmusic://`/blood scheme) and handle URL event. Implement OAuth client id `97fe03033fa34407ac9bcf91d5afed5b`, state random hex with expiry, exchange nothing (implicit token). Keep device flow as fallback if desired, but align scopes/client. Note Blood currently embeds client secret in binary (`net.blood:8`) — avoid for new flow. |
| 4 | Token persistence/security & expiry | Official token: localStorage `oauth` JSON `{value, expires:<daily expiry>}` on `music-application://desktop` origin (LevelDB, plaintext at rest), expiry check deletes expired; no safeStorage/keychain; 0600-ish userData permissions rely on macOS user account | Blood: plaintext `token` file 0600 in `~/Library/Application Support/yandexmusic-blood`, also `curl-auth.conf` 0600 temp; imports `yandexfast/token`; no expiry metadata; `logged_out` marker | **P1** | Recommended: store token in macOS Keychain via Security framework `SecItemAdd/SecItemCopyMatching/SecItemUpdate/SecItemDelete` (`kSecClassGenericPassword`, service `com.yakushev.yandexmusic.blood`, account `oauth`) or keep 0600 file but add expires-at, state validation, atomic write, and `chmod 700` dir; never write token to argv (already uses curl config; ensure config removed on logout/exit). Implement token expiry: on get, clear if past `expires`; no refresh token (re-run Passport flow when missing/expired/401). |
| 5 | Passport cookie / account validation / 401 / logout | Official reads cookies `yandex_login` (domain `.yandex.ru`) and `yandexuid`, compares to `/account/about.login`; missing token+cookie → redirect auth; token but no cookie → delete token + reload; mismatch → OAuth authorize; 401 → re-check `/account/about` no-cache, if 401 redirect to Passport `/auth` (do not delete token); logout via Passport widget clears cookies, renderer removes `ymUid`/`isServiceWorkerCacheEnabled`; diagnostics JSON (`index.js:2632-2665`, chunk `3025` module `23025`, chunk `761` module `55267`, layout chunk) | Blood only stores token and shows “Сессия истекла — войдите снова” on 401 (`net.blood:108`); no cookie check, no `/account/about` validation, no auth state machine, no diagnostics, logout only clears local token/marker (`app.blood:945-952`, `net.blood:565-577`) | **P0/P1** | With embedded login webview, cookie storage can be shared/queried via `WKHTTPCookieStore` or simply persist token + fetch `/account/about` at launch to validate; on 401 re-auth. Implement explicit auth state machine: no token → welcome/login; token present → validate `account/about` (`uid`, `login`, `displayName` etc.); on 401 → clear token and show login; on network error keep token and offline state. Add diagnostics/log lines with stage/result enums (can log locally/file, no need contextBridge). Since no Passport cookies without webview, cookie-owner comparison only matters if cookie jar is implemented; otherwise remove token only on confirmed 401 or user logout. Logout should clear keychain/file + cached account/scoped storage. |
| 6 | Account info/multi-auth headers | `/account/about` returns login, uid; header `x-yandex-music-multi-auth-user-id` from passportUid; Ynison `multiAuthUserId`; local storage persisted puid (`chunk 3025` module `23025`, `chunk 9622...js` module `27092`, layout) | Blood `JOB_ACCOUNT` parses account; no multi-auth header or puid storage | **P1** | Store `uid` from `account/about` in memory/settings; pass as `x-yandex-music-multi-auth-user-id` on all API calls once known; include in websocket/ynison auth if implemented. |
| 7 | Deep links `yandexmusic://` + protocol registration | Info.plist `CFBundleURLTypes` scheme `yandexmusic`; runtime `setAsDefaultProtocolClient`; handles startup argv last arg, macOS `open-url` (buffered until ready), `second-instance` command line, renderer `window.open("yandexmusic://")`; normalizes to internal path `/...`, rejects traversal/encoded unsafe chars; sends `desktop:navigation:open-deeplink`; renderer router pushes mapped route (`index.js:1325-1405`, `2405-2433`, `3081-3125`, layout chunk) | Blood Info.plist has no `CFBundleURLTypes` (`blood/Info.plist`); no `open-url`/AppleEvent handling; no route mapping from deeplinks; no single-instance | **P0** | Add `CFBundleURLTypes` in `blood/Info.plist` (scheme `yandexmusic`, role Editor/Viewer) and `LSApplicationCategoryType=public.app-category.music`. Register `NSAppleEventManager` `kInternetEventClass/kAEGetURL` handler (or NSApplicationDelegate `application:openURLs:` via ObjC runtime/delegate implementation) to receive URLs; parse `yandexmusic://...` → internal path, validate traversal (reject `..`, `%2e/%2f/%5c/%25` after decode), map route path to Blood screen (e.g., `/album/<id>`, `/playlist/<uid>/<kind>`, `/artist/<id>`, `/track/<id>`), and route into existing navigation. Buffer URL until app ready. Add handle URL open from cold start (check `NSAppleEventManager`/command-line args if launched by URL). |
| 8 | Single instance | Electron `requestSingleInstanceLock` + `second-instance` show/restore/deeplink (`index.js:1384-1405`) | No lock; launching app again creates second process/window | **P1** | Use `NSDistributedNotificationCenter`/`CFMessagePort`/flock file on `~/Library/Application Support/.../lock` with PID + URL relay; or simplest add `LSMultipleInstancesProhibited=true` to plist (prevents second instance launch, but don't get deeplink forwarding); better implement lock + socket/FIFO/DistributedNotification so second process sends deeplink to first and exits. On receiving, activate/show window. |
| 9 | Window chrome / traffic lights / drag | Official BrowserWindow: frame true, `titleBarStyle:"hidden"`, `trafficLightPosition:{x:16,y:10}`, min 768×650, 1280×800, center, show on ready, background color via theme; drag CSS for auth title bar / `.passp-page`, no-drag for controls (`index.js:1406-1434`, `2825-2908`, `3237-3249`) | Blood: 1280×800, min 980×640, titled/closable/mini/resizable/full (32783), titlebar transparent, title hidden, no traffic-light position, hardcoded 46px top drag forwarding (`kit/window.blood:54-78`, 146-220; `main.blood:107-109`) | **P1** | Set min 768×650, set traffic light position via ObjC `NSWindow` private/standard API (`standardWindowButton:NSWindowCloseButton` frame origin or `NSWindow` `setTrafficLightPosition` not public; KVC/private selector may be needed; otherwise adjust via `standardWindowButton:forStyleMask:` frame). Set window background color per theme (`setBackgroundColor:` NSColor) and expose theme changes. Keep hidden titlebar (`setTitlebarAppearsTransparent:true`, `setTitleVisibility:1`). Drag region: Blood currently routes top 46px mouse events to AppKit; match content header hit-testing (or implement draggable region per view layout), ensure buttons/inputs not dragged. |
| 10 | Window state persistence / close-to-hide / activation / fullscreen close | Official hides on macOS Cmd+W/traffic-light close (unless quitting), `activate` shows, in-app `window.close` IPC quits; no bounds persistence; fullscreen close leaves fullscreen then hides (`index.js:2788-2798`, `3165-3223`, `1172-1184`) | Blood closes window ends `run_window` loop and exits; no hide/restore on Dock activate, no fullscreen close interception, no bounds save | **P1** | Decide parity: close-to-hide (official) requires app delegate `applicationShouldTerminateAfterLastWindowClosed:` returning false, intercept `windowShouldClose:` to `orderOut:` (hide) and set flag; handle `applicationShouldHandleReopen:hasVisibleWindows:` / `applicationDidBecomeActive:` to show window; Quit menu/Cmd+Q terminates. Blood's manual event loop currently treats `!visible && !hidden` as exit (`kit/window.blood:181-183`) — adapt `run_window`/app lifecycle so hidden window keeps loop alive (maybe pause rendering at low rate based on occlusion/hidden). No official window state persistence; optional: add `NSWindow.setFrameAutosaveName:` (not needed for strict parity, but nice). Fullscreen close: check `isFullScreen` / `toggleFullScreen:` or styleMask before hide. |
| 11 | App menu completeness | Official macOS menu: About, Check updates, Terms/Recommendations/Support links, Hide, Close (Cmd+W hides), Quit; Edit roles (Undo/Redo/Cut/Copy/Paste/Select All); Window Minimize Cmd+M (`index.js:1185-1298`, translations `780-785`) | Blood menu only Quit (`kit/window.blood:39-52`) | **P1** | Build NSMenu in BloodKit or app code: app menu with About (orderFrontStandardAboutPanel:), Check updates (hook once updater exists; otherwise disabled/open site), Terms/Recommendations/Support via NSWorkspace openURL; Hide (hide:), Hide Others (hideOtherApplications:), Show All (unhideAllApplications:), Close Window Cmd+W → hide window (not terminate), Quit (terminate:); Edit menu with selectors undo:/redo:/cut:/copy:/paste:/selectAll: (standard responder chain); Window menu minimize: (Cmd+M), zoom:, bringAllToFront:. Need add FFI symbols: `NSApp`, selectors, `orderFrontStandardAboutPanel:`, `terminate:`, `hide:`, `miniaturize:`, etc. Menu item targets nil for responder chain. |
| 12 | Tray / status item | Official: **No tray on macOS**; tray only Win/Linux (`index.js:3480-3482`, `1162-1171`) | Blood has no tray | **Out of scope for macOS parity** (do not add unless product wants extra). If added, use NSStatusItem; official menu items list for Win/Linux at `index.js:1079-1158`. |
| 13 | Media keys / Now Playing | Official renderer uses `navigator.mediaSession` metadata/artwork/playbackState/position/action handlers play/pause/stop/seek/prev/next (layout chunk ~270841-274500); main player state only drives tray/suspension (`index.js:2756-2775`) | Blood has no MediaSession/Now Playing; AVPlayer plays audio (`app/audio.blood`), no MPNowPlayingInfoCenter/MPRemoteCommandCenter | **P1** | Native implementation: link MediaPlayer framework; set `MPNowPlayingInfoCenter.defaultCenter.nowPlayingInfo` (title, artist, album, duration, elapsed, playbackRate, artwork `MPMediaItemArtwork` from cover) and `playbackState`; register `MPRemoteCommandCenter` handlers `playCommand`, `pauseCommand`, `togglePlayPauseCommand`, `nextTrackCommand`, `previousTrackCommand`, `changePlaybackPositionCommand`; update on track/state/progress changes. Also handle `NSApplication` `applicationReceiveRemoteControl`? MediaPlayer handles. Add Info.plist `NSAppleMusicUsageDescription` not required for now playing. |
| 14 | Background suspension / power assertions / visibility | Official `powerSaveBlocker("prevent-app-suspension")` while playing or downloading (`index.js:565-584`, `2764-2767`, `702`); background cron skips when window hidden (`3378-3400`); renderer pauses/reconnects network on visibilitychange; focus after 10 min triggers refresh (`3156-3161`, `3165-3206`) | Blood has background worker always running; no power assertion; BloodKit pauses rendering when occluded (`kit/window.blood:174-189`) but no sleep prevention | **P2** | Add IOKit `IOPMAssertionCreateWithName` (`kIOPMAssertionTypeNoIdleSleep` or `PreventUserIdleSystemSleep`; equivalent to prevent-app-suspension) while playing, release on pause/stop/exit. Add NSWorkspace/NSApplication notifications `NSWorkspaceDidWakeNotification` / `didBecomeActive` to refresh/retry network jobs; skip periodic background sync when window hidden/occluded (already detect occlusion). |
| 15 | Updater / release notes | Official electron-updater generic feed `https://desktop.app.music.yandex.net/stable/`, poll every 30 min, rollout probability via deviceId, deprecated force update, in-app update toast, install via quitAndInstall, release notes from `<url>/release-notes/<lang>.json`, remote `commonConfig` override (`index.js:597-771`, `2251-2264`, `app-update.yml`) | Blood has no update mechanism/version check | **P2** | Could implement simple check: fetch `https://desktop.app.music.yandex.net/stable/latest-mac.yml` (generic electron-builder feed) or project's own endpoint; download DMG/zip and install not trivial; at minimum check version and open release page / show in-app banner. Do not attempt `quitAndInstall` without signing/update framework (Sparkle has different feed format). Document as low priority unless distribution requirement. Add About/Check updates menu item. |
| 16 | Auth diagnostics / logging / crash reporting | Official structured auth diagnostics (`index.js:2442-2563`) and electron-log file + ErrorBooster (`388-392`, `255-349`); crash handler relaunches on renderer crash, exits on OOM (`3065-3080`) | Blood prints to stderr (`main.blood:100`, etc.), no file log/crash reporter, no relaunch | **P2** | Add lightweight file logger (append to `~/Library/Logs/YandexMusic-Blood/main.log` or app support) with rotation; auth state transitions logged with enum values (never token); register `NSSetUncaughtExceptionHandler` for ObjC exceptions (C function pointer constraints) and handle signals (`SIGSEGV` not reliable in-process; consider `NSApplication` crash reporting via `NSExceptionHandler`); optional crash relaunch after fatal signal using a watchdog helper process (complex). At minimum log errors from net worker and app lifecycle. |
| 17 | Theme following system / settings parity | Official theme localStorage `theme` light/dark, falls back to `prefers-color-scheme` in preload (`preload.js:40-66`); theme sent to main to set window bg; renderer calls `app.setTheme` on change (`layout` chunk ~40400); settings keys include volume, repeat, shuffle, quality, equalizer, crossfade, language, animations, offline mode, experiments overrides (`module 15253`) | Blood settings only `dark`, `quality`, `volume` in flat file (`net.blood:579-624`), forced dark default, no system appearance following, no language setting | **P2** | Add `theme` mode (system/light/dark) using `NSApp.effectiveAppearance` / `NSAppearanceNameDarkAqua` and `NSDistributedNotificationCenter` for system appearance changes; persist as settings key; set window background color accordingly; add settings UI for language (accept-language header + UI strings if localized), repeat/shuffle (Blood has some playback state), equalizer later. Keep backward-compatible `settings` file parsing. |
| 18 | Local cache / offline / experiments | Official service worker caches, IndexedDB, offline mode flags, offline sync cron + timestamps in electron-store, experiment flags from API (`service-worker-cache.js`, `chunk 3025` module `15253`, `index.js:2720-2755`, `3378-3400`) | Blood caches covers on disk (`covers/` in main.blood prepare_dirs) and settings/token; no API response cache, offline mode, experiments, or offline sync scheduling | **P2/P3** | Add simple JSON cache under app support (landing/sections/account/tracks availability) with TTL, offline fallback when curl fails; store sync timestamps and retry on wake/focus; optionally fetch `/account/experiments/details` and expose feature gates if needed. Full service-worker/IndexedDB parity not necessary for native client; focus on offline read cache and clear-cache settings action. |
| 19 | Config path / data separation | Official Electron userData `~/Library/Application Support/YandexMusic` with Chromium storage subdirs; logs `~/Library/Logs/YandexMusic`; updater cache `~/Library/Caches/yandexmusic-updater` | Blood `~/Library/Application Support/yandexmusic-blood` (override `BLOOD_MUSIC_CONFIG_DIR`), no logs dir, no cache dir | **P3** | Keep Blood path (avoid clobbering official Electron profile and vice versa) but add `covers/`, `cache/`, `logs/` subdirs; if importing from official client is desired (token import), copying official LevelDB token is fragile and plaintext; better not rely on it. Document path in README. |
| 20 | Certificate/TLS trust | Official verifies Yandex internal CA + Russian Trusted Root CA (NUC) + CT logs on listed hosts via Electron session hook; NSAllowsArbitraryLoads true (`index.js:3401-3469`, package config) | Blood uses system `/usr/bin/curl` TLS (system trust store). No custom YandexInternalRootCA/NUC trust pinning; no CT list verification; curl follows redirects (`-L`) | **P3** | macOS system trust likely includes NUC? Not guaranteed for Yandex internal CA; if API endpoints require it, curl may fail where Electron succeeds. Could use `--cacert` bundle with YandexInternalRootCA/NUC for specific hosts (extract PEMs from official package or system), or rely on curl + `--connect-to`/host allowlist. For parity implement host allowlist/redirect restrictions instead of `-L` blindly (official limits navigation/CORS, API client follows redirects according to fetch; `-L` is broad). CT verification via curl is not feasible; consider documenting as accepted difference. |
| 21 | Zoom / fullscreen / min size / window controls | Official native traffic lights, `titleBarStyle hidden`, no custom zoom UI; min 768×650; fullscreen native; window background follows theme | Blood min 980×640, top 46px drag area, no background color updates, no fullscreen-close hide | **P1** | Adjust min size to 768×650; set window background color on theme; handle fullscreen close; consider standard traffic light position if feasible. Blood window style `TITLED_CLOSABLE_MINI_RESIZABLE_FULL = 32783` (`kit/window.blood:26`) is `NSWindowStyleMaskFullSizeContentView` (32768) + titled|closable|miniaturizable|resizable (15), so Blood already has full-size content with transparent hidden titlebar, matching Electron's `titleBarStyle:"hidden"` model. Differences are the hardcoded 46px top inset/drag routing, traffic light placement, and titlebar background color following theme; verify against screenshot. |
| 22 | Restore/refresh data on focus | Official sends `desktop:application:refresh-data` after 10 min hidden/blur (`index.js:3156-3161`); renderer reloads experiments+library and triggers `refreshTracksMeta` on offline cron events | Blood has no focus-refresh or offline cron | **P2** | On `NSApplicationDidBecomeActiveNotification`/window show, if >10 min since hidden/blur, trigger background refresh of account/home/library; on wake refresh session and retry failed jobs. |

### 6.1 Suggested order of implementation in Blood

1. **P0 header + signing fixes** (items 1–2): pure string/build changes in `blood/app/net.blood`, immediate parity and lowest risk. Add stable device identity persisted in settings or separate `device` file (`uuid` v4, `device_id` sha256); include `x-yandex-music-client: YandexMusicDesktopAppMacOS/<version>`, `x-yandex-music-device`, `x-yandex-music-without-invocation-info: 1`, `x-request-id` per call, `x-yandex-music-multi-auth-user-id` once uid known, accept-language from settings; switch media HMAC key to darwin key.
2. **P0 deep links + Info.plist** (items 7–8): add URL scheme, AppleEvent/openURL handling, deeplink route mapping, single-instance lock/forwarding. This unlocks login callback if moving to web OAuth and satisfies official deeplink behavior.
3. **Auth completion** (items 3–6): implement Passport web OAuth (embedded WKWebView or system browser + custom URL callback) with state/expires validation, token storage upgrade (Keychain preferred or 0600 file with expiry), `/account/about` validation on startup and after 401, explicit login/logout state machine, uid persistence/multi-auth header, logging of enum diagnostics. Keep device flow as fallback only if web flow blocked by environment.
4. **Window/menu/lifecycle parity** (items 9–11, 16–17): min size 768×650, traffic light position/background color, close-to-hide + activate/show + fullscreen close, complete app menu with standard Edit/Window/Hide roles and links, system theme following, power assertion while playing, focus refresh/wake handling.
5. **Now Playing / media keys** (item 13): MediaPlayer framework integration; highest visible OS-integration gap after auth/deeplinks.
6. **P2/P3** (items 14–15, 18–22): logging/crash reporting, updater check, offline cache/experiments, config/cache dirs, TLS trust considerations.

### 6.2 Blood FFI / constraint notes

- Blood's `package.blood` FFI currently lists AppKit/Metal/CoreText/ImageIO/AVFoundation symbols (`blood/package.blood:12-...`). Add only needed symbols/classes and frameworks:
  - Deep links/menu/dialogs: `NSAppleEventManager`, `NSAppleEventDescriptor`, `kInternetEventClass`, `kAEGetURL`, `setEventHandlerForEventClass:andEventID:withHandler:andContext:`, `NSApplicationDelegate` (or runtime class creation), `orderFrontStandardAboutPanel:`, `terminate:`, `hide:`, `hideOtherApplications:`, `unhideAllApplications:`, `miniaturize:`, `zoom:`, `performClose:`, `NSWorkspace` `openURL:` / `openURLs:`.
  - Window: `setBackgroundColor:`, `standardWindowButton:forStyleMask:`, `setFrameOrigin:`, `setFrameAutosaveName:`, `toggleFullScreen:`, `isFullScreen`, `setIsVisible:`, `orderOut:`, `orderFront:`, `NSWindowDidBecomeKeyNotification`/NSWorkspace wake notifications.
  - Now Playing: framework `MediaPlayer`; `MPNowPlayingInfoCenter`, `MPRemoteCommandCenter`, `MPMediaItemArtwork`, `MPNowPlayingInfoPropertyElapsedPlaybackTime`, `MPNowPlayingInfoPropertyPlaybackRate`, `MPNowPlayingInfoPropertyDefaultPlaybackRate`, `MPMediaItemPropertyTitle/Artist/AlbumTitle/PlaybackDuration/Artwork`.
  - Power: framework `IOKit`; `IOPMAssertionCreateWithName`, `IOPMAssertionRelease`, `kIOPMAssertionTypePreventUserIdleSystemSleep` (or `NoIdleSleep`), `kIOPMAssertionLevelOn`.
  - Keychain (optional): framework `Security`; `SecItemAdd`, `SecItemCopyMatching`, `SecItemDelete`, `kSecClassGenericPassword`, `kSecAttrService`, `kSecAttrAccount`, `kSecValueData`, `kSecReturnData`, `kSecMatchLimitOne`. Blood's `caps`/FFI allowlist is explicit (`allow_ffi: true`), so missing symbols fail at build/load; add strings to `symbols` and frameworks to `macos: Link { frameworks: [...] }`.
  - `Info.plist`: CFBundleURLTypes, LSApplicationCategoryType, LSMultipleInstancesProhibited (if no custom lock), maybe `NSAppTransportSecurity` not needed since curl handles network, and `NSRequiresAquaSystemAppearance` false to support dark mode (Blood draws own theme; use `NSAppearance` check from `effectiveAppearance`).
- **curl constraints**: interactive Passport login cannot be done with curl (JS/cookies/redirects); use WKWebView or system browser. For API calls, token in a 0600 curl config file (`-K`) already avoids argv exposure; keep config in app support and delete on logout/exit; note crash could leave `curl-auth.conf` behind — clean on startup. `curl -L` follows arbitrary redirects; add `--proto =https --proto-redir =https` and maybe `--max-redirs` to avoid leaking Authorization to unexpected hosts. Curl timeout currently 30s vs official 10s fetch timeout + retries; consider `--connect-timeout 8 --max-time 15` and retry 408/429/5xx per official policy; use `--fail-with-body` or inspect status marker carefully. Curl `-A` currently sends fake UA; official has no custom UA, only client header — remove `-A` or leave default curl UA (better not to send a misleading old Windows UA that could trigger deprecation checks).
- **BloodKit window loop**: `run_window` exits when window is not visible and not hidden (`kit/window.blood:181-183`). Close-to-hide parity requires modifying this loop/lifecycle (hide via `orderOut:` and keep app alive, or intercept windowShouldClose via delegate) and an app activate/reopen handler. Keep `limit` test mode behavior.
- **Blood settings file**: keep simple line format for backwards compatibility; when adding theme mode (`theme=system|dark|light`), language (`language=ru|en|...`), uid/puid (`uid=...`), device uuid/device_id, parse old `dark=0/1` as fallback. Prefer atomic write (tmp+rename) like token save; current `save_settings` writes directly (`net.blood:613-624`).

---

### Appendix A — Key official values cheat sheet

| Item | Value |
|---|---|
| App version / branch | `5.133.2` / `858726efdc041e764f22fd8895e6e5b1e40b0e1b` |
| Electron | `38.2.2` |
| Bundle id | `ru.yandex.desktop.music` |
| App protocol | `music-application://desktop` |
| Deeplink scheme | `yandexmusic://` |
| Window | 1280×800, min 768×650, centered, hidden titlebar, traffic lights (16,10), frame on win/mac |
| User-Agent | Electron/Chromium default (not customized) |
| Client header | `x-yandex-music-client: YandexMusicDesktopAppMacOS/5.133.2` |
| Device header | `x-yandex-music-device: manufacturer=; model=; uuid=<uuid>; os=darwin; os_version=; device_id=<sha256>; clid=0` |
| OAuth client_id | `97fe03033fa34407ac9bcf91d5afed5b` |
| OAuth scopes | `music:content`, `music:read`, `music:write` |
| OAuth host / passport host | `https://oauth.yandex.<tld>` / `https://passport.yandex.<tld>` |
| Passport origin | `music_desktop` |
| Token localStorage key | `oauth` (`{value, expires}`), state key `oauthState` |
| Passport cookies | `yandex_login` (domain `.yandex.ru`), `Session_id`, `yandexuid` |
| Media HMAC key (darwin) | `uz0zSpaYCLmgk6C7YLdo5F` |
| Updater feed | `https://desktop.app.music.yandex.net/stable/` (generic, differential, 30 min poll) |
| userData / logs / updater cache | `~/Library/Application Support/YandexMusic`, `~/Library/Logs/YandexMusic`, `~/Library/Caches/yandexmusic-updater` |
| ErrorBooster | `POST https://yandex.ru/clck/click`, path `690.2354`, project `'music.frontend.desktop'` |
| Telemetry | `https://telemetry.music.yandex.net/telemetry/frontend` (OTLP-style), RUM `https://yandex.ru/clck/click` |
| TLS verification | YandexInternalRootCA + Russian Trusted Root CA (+SCT), CT log list `browser-resources.s3.yandex.net/ctlog/ctlog.json`; Revocation Defense off |

### Appendix B — Evidence index

- Main shell: `index.js` (line refs throughout; key anchors: config `30-40`, device identity `404-505`, store `432-505`, updater `597-771`, tray/menu `1053-1298`, deeplinks `1325-1405`, window `1406-1434`, runtime/device info `2193-2213`, IPC registry/handlers `2332-2824`, auth handlers `2627-2665`, custom auth titlebar `2825-2908`, loader `2917-3038`, security `3038-3469`, bootstrap `3470-3503`).
- Preload: `preload.js` (channel enum `1-27`, trust profiles `28-147`, bridge `156-235`).
- Renderer auth/config/storage/network: `app/_next/static/chunks/3025.0ae1eb16db7f30a5.js` (modules `23025`, `15253`, `47720`, `4182`), `app/(technical)/oauth/page-7460846dcf9fe758.js` (module `68306`), `app/_next/static/chunks/3760.75dba9b7dbded462.js` (module `33760`/`31884`/`97373`), `app/_next/static/chunks/3881-ce533225094f1725.js` (header builder), `app/_next/static/chunks/819-9e3e666cc3dab9a5.js` (module `53647` storage), `app/_next/static/chunks/761.d53849c5505d6873.js` (modules `44698`, `55267`, `42953`, `59174`, `90692`), `app/_next/static/chunks/2499-e44056789d72f946.js` (modules `85230`, `8438`, `89319`), `app/_next/static/chunks/3317-49bb2afce81d24fe.js` (module `55956`), `app/_next/static/chunks/9622-e86dda9a709cf1fe.js` (Ynison headers), `app/(product)/layout-96e01d0e5659cf99.js` (user/passport widget, mediaSession, IPC subscriptions, theme, deeplink routing), `app/service-worker-cache.js`, `app/ya-music-service-worker.js`.
- Artifact metadata: mounted `Яндекс Музыка.app/Contents/Info.plist`, `Contents/Resources/app-update.yml`, `Contents/Resources/assets/`, `Contents/Frameworks/Electron Framework.framework/.../Info.plist`, `codesign -d --entitlements`/`codesign -dv`.
- Certificate verification package: `node_modules/@yandex-music-int/electron-certificate-verification/build/commonjs/config/defaultCertificateTrustConfig.js`, `config/certificateVerificationSettings.js`, `setupCertificateVerificationCoordinator.js`.
- REA: `rea analyze-javascript-application` on `index.js`, `preload.js`, `package.json` → evidence `ev_a7e0b16d1bf5527698fa1fde7981383b547fb938a0c438d487c239fce8367c7a`; summary view `ev_dd58edb9a6bde02f8624ef25d55c6d9a2f8a603dfa3705feaa6f7e8b36d29012` (retained bundle `.../ym-official/rea-work/shell/analysis.json`). REA limitations: semantic coverage partial; dynamic channel expressions unresolved by design; facts above were confirmed by direct source reading.
