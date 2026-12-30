# Authorized auth, gateway boundary and integration feasibility

## Current state: local synthetic only

Blood 0.3.0 implements two enabled provider adapters in `src/provider.blood`:

- `LocalFixture` (default): reads `fixtures/library.json` + generated 8 kHz mono WAV tones.
- `Mock` (`BLOOD_MUSIC_PROVIDER=mock`): deterministic in-process adapter over the same fixture
  for catalog/playlists/queue/search contract tests.

No network client exists in the binary. No live Yandex API request, token store, cookie jar,
scraping, reverse-engineered signature, DRM bypass, or protected media access is present.
Authorization is a local **mock device-flow state machine only** (`src/auth.blood`); it never
sends a request, shows a real Yandex activation code, or stores/display any bearer/refresh/secret
value.

Local persistence is intentionally non-secret: `state.json` in the user-controlled state
directory (`BLOOD_MUSIC_STATE_DIR`, otherwise `~/.config/yandexmusic-blood`) contains only UI
preferences, synthetic fixture library indices/playlists, queue position and validated imported
local WAV metadata. It is capped at 4 MiB, schema-checked, written atomically and contains no
credential fields. Imported WAV bytes are accepted only through the explicit local
`import.wav` handoff in that directory, bounded to 32 MiB, decoded/validated as PCM WAV, copied
to generated `state:local-import-N.wav` names and never resolved through `..` or nested paths.
`state.json`, `import.wav` and `playlist-export.json` are `lstat`-checked as regular files;
symlinks/directories are rejected, and state/export writes use atomic replace rather than
following pre-existing symlink leaves.

## Authorized Yandex ID device flow (documented boundary, mock only)

The only Yandex authorization contract consulted is the official published Yandex ID
documentation:

- Documentation: <https://www.yandex.ru/dev/id/doc/ru/codes/screen-code-oauth>
- Device authorization request: `POST https://oauth.yandex.ru/device/code`
- Token exchange: `POST https://oauth.yandex.ru/token` with `grant_type=device_code`
- User verification page: `https://oauth.yandex.ru/device`

The documented device flow returns a non-secret `user_code` and verification page, with a
short lifetime (documented as 10 minutes) and a polling interval. Polling errors documented
there include `authorization_pending`, `slow_down`, `access_denied`, `expired_token`,
`invalid_grant`, `invalid_scope`, `invalid_client` and `unauthorized_client`.

**Important boundary:** Yandex ID device flow authenticates **identity only** (minimal identity
scopes such as `login:info`, `login:email`, `login:avatar`). It does **not** grant access to
Yandex Music catalog, playback, artwork or lyrics APIs. No partner-approved, officially published
Yandex Music API contract/entitlement was supplied or verified for this task, so the live music
provider remains **BLOCKED** independently of identity sign-in.

### What is enabled in Blood (no network, no secrets)

`src/auth.blood` implements these local mock phases and UI controls in the account overlay
(click the sidebar account row; overlay blocks other navigation until closed with the Close
button/Escape):

| Phase / control | Behaviour |
|---|---|
| `SignedOut` / `LoggedOut` | start mock sign-in or log out (clears mock flags, no credential files) |
| `DevicePending` | shows explicit mock code `MOCK-482913` and `mock://device` — **not** a real Yandex code |
| `Authorized` | after mock Approve, account label becomes "Mock Yandex"; no token/session secret exists |
| `Refreshing` / `RefreshFailed` | mock refresh and mocked `invalid_grant` failure/retry |
| `Expired` | mock expiry (600 s boundary mirrored as state only) |
| `Denied` | mock `access_denied` |
| `InvalidScope` | mock `invalid_scope` |
| `LiveBlocked` | "Live OAuth" check; reports blocked/configured status, never opens a socket |

Configuration validation in `auth_from_env()` reads only presence/values of:

| Environment | Accepted shape | Result |
|---|---|---|
| `BLOOD_YANDEX_OAUTH_CLIENT_ID` | any non-empty value (presence checked; value never logged/stored) | missing → `live OAuth blocked: missing owner-registered OAuth client id` |
| `BLOOD_MUSIC_OAUTH_SCOPES` | minimal identity scopes only: `login:info`, `login:email`, `login:avatar` (single or combinations separated by spaces) | empty/other → explicit blocked error |
| `BLOOD_MUSIC_OAUTH_OWNER_APPROVED` | `authorized` | otherwise → explicit owner approval required |

Even when all three are present, `validate_live_oauth_config()` returns
"live OAuth prerequisites present; network transport intentionally disabled in this synthetic
build; music provider still blocked without documented partner API contract". The UI **never**
displays a fake live activation code. If a registered owner OAuth application and explicit
minimal permitted scopes are supplied in a future authorized build, only then may a real
activation code/verification page be shown for identity; credentials must be written only to
the OS keychain (macOS Keychain / Secret Service) or an isolated owner-approved secure store,
never to repo files, logs, shell history, screenshots, conversation/context or plaintext env
dumps.

### Account / credential storage rules for any future live phase

- No token/secret field exists in `AuthState`; tests assert mock flow never retains credentials.
- Do not ask for or accept bearer tokens in chat/shell/logs; do not commit credentials.
- Live phase requires owner-registered app client ID + permitted identity scope + explicit
  owner approval, and a separate documented Music partner contract/entitlement.
- Store/refresh credentials exclusively via OS keychain or isolated owner-approved secure
  storage with restrictive permissions, never in this repository or evidence directory.

## Authorized gateway configuration validation (no network)

`BLOOD_MUSIC_PROVIDER=gateway` (or `yandex`/`authorized`) validates only configuration shape:

| Environment | Requirement | Failure status in app |
|---|---|---|
| `BLOOD_MUSIC_GATEWAY_URL` | non-empty, starts with `https://` | "unavailable: missing documented endpoint" / "endpoint must be https" |
| `BLOOD_MUSIC_TOKEN` | present (value never stored or logged) | "unavailable: missing authorized credential" |
| `BLOOD_MUSIC_ENTITLEMENT` | exactly `authorized` (case-insensitive trim) | "unavailable: missing service entitlement" |
| verified official API contract | required to implement an adapter | "configured; no verified public endpoint adapter in this build" |

`provider_query` for `AuthorizedGateway` always returns
`ok: false, message: "unavailable: <missing>"`; no socket/HTTP code is called. Tests in
`tests/model_tests.blood` cover local/mock queries plus auth phases, minimal-scope validation and
blocked gateway responses for each missing prerequisite.

## Feasibility assessment for real Yandex Music integration

1. **Public/authorized API availability**: no verified public developer API contract, OAuth
   client registration and partner terms were supplied or confirmed for this task. The Rust
   reference study contains an embedded OAuth app ID and uses `https://api.music.yandex.net`;
   those values/endpoints are **not copied or used** by Blood. We did not scrape, reverse
   engineer or call undocumented endpoints. Live music integration is **BLOCKED** by missing
   verified official documentation, entitlement and owner approval.
2. **Prerequisites for a future authorized adapter**:
   - official partner/developer agreement and explicit owner authorization,
   - registered OAuth application/client ID + approved device-flow rules and minimal scopes,
   - owner-provided entitlement with documented scopes, rate limits and allowed regions,
   - documented playback/stream endpoint contract and license for metadata/artwork/audio,
   - secure OS credential storage (never plaintext repo files), privacy/telemetry review.
3. **Safe next step**: keep `LocalFixture`/`Mock` and the mock auth overlay as the tested
   default; when the prerequisites exist, implement a narrow adapter behind the existing
   `ProviderInfo`/`ProviderResponse` and auth boundaries (identity first, metadata/search next),
   using TLS, bounded reads, redacted logs and explicit entitlement checks.
4. **Evidence**: current evidence uses only synthetic metadata/tones and mock auth state; no
   credentials, real activation codes or protected assets are included.
