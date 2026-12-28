# OWNER-YANDEXMUSIC-FIX3-1228-1149 — comprehensive UX/UI inventory, audio seek timeout, light-theme contrast fixes

## Identity

- Branch: `audit-fixes/go-20261228`
- Base before this milestone: `dddea5f024beff87b2908109e74416ff27cc2e9a`
- Code commits:
  - `1fbcbca30ad662d0c547519692f8b4918cbac2af` — `Harden bounded audio seek path and normalize LRC lyrics`
  - `79caf7093c375cd71f28731053e889777d3a54d7` — `Fix light-theme contrast in settings dialogs and auth screen`
- Release binary: `target/release/yandexfast`
- Release SHA-256: `86c5a65070fcefbb87dd436b4ddd17e5fbf3f6f82c1eacdc7c43055eb4573a0`
- Binary size: `68,580,888` bytes
- All runtime scenarios use only synthetic original tones/PNG covers + loopback metadata requests. No live Yandex account, protected media, credentials, release keys, deployment or push to main.

## 1. Fixes in this milestone

### 1.1 Lyrics LRC timestamp normalization (visible UX defect found by real UI inspection)

- Root cause: `YandexClient::lyrics()` requested `format=TEXT`, but when the loopback/returned download URL contained LRC (`[00:00.00]...`), the track modal rendered the raw timestamp tags. This was present in the prior release evidence and was not actually fixed by the old family-only assertion (the old check only looked for “Synthetic”).
- Fix: added `normalize_plain_lyrics()` in `src/text.rs` and used it in the track modal lyrics path (`src/app.rs`). Synced LRC parsing (`parse_lrc`) remains for synced lines; plain/modal text strips LRC timestamps conservatively.
- Added unit test `plain_lyrics_strips_lrc_timestamps_for_modal_and_unsynced_view` and extended the deterministic fixture lyrics with a 5th line to exercise modal “Read all” expansion.
- Assertion evidence: `ux-dark/ux/track-modal-ocr.png`, `ux-dark/ux/lyrics-expanded.png`, `ux-light/ux/track-modal-ocr.png`, plus `before-after/lyrics-before-raw-lrc.png` vs `before-after/lyrics-after-clean-lrc.png`.
- UI assertions `track-modal` (clean lines alpha/beta, no `[00:`/`00:00`), `lyrics-expand` (epsilon line visible), `track-modal-listen`, `track-modal-overflow`, `track-modal-close`.

### 1.2 Bounded PCM ring + bounded seek acknowledgement (closing remaining callback timeout where possible)

- Root cause 1: `BufferedPcmSource` producer read up to `PCM_PRODUCER_BATCH` (512) samples before checking capacity, so the ring could exceed its configured bound by a batch.
- Root cause 2: `rodio::Player::try_seek` waits for the audio callback's `periodic_access` feedback indefinitely. If the cpal callback stops without setting the stream-error flag, the player thread can hang forever even though `BufferedPcmSource::try_seek` itself only signals the producer.
- Changes:
  - `PcmBufferState` now stores explicit `capacity`; `new_with_capacity` used by tests; producer computes remaining room and reads at most `min(PCM_PRODUCER_BATCH, room)` samples, so the ring never exceeds capacity and producer blocks on condvar at capacity.
  - Added `try_seek_with_timeout(player: &Arc<Player>, pos, 750ms)` worker using a bounded channel timeout; both output-recovery seek and seekable rebuild seek use it. Timeout stops the candidate player and emits an explicit localized error instead of blocking the player thread. Player state is held in `Arc<Player>` so the seek worker can run off the player thread.
- New unit tests (6 added in this milestone; 164 total):
  - `buffered_pcm_source_bounds_capacity_and_applies_backpressure`
  - `buffered_pcm_source_underruns_as_silence_and_recovers_when_producer_unstalls`
  - `buffered_pcm_source_drop_stops_producer_and_releases_source`
  - `buffered_pcm_source_seek_returns_without_waiting_for_slow_decoder`
  - `bounded_seek_times_out_when_audio_callback_never_acknowledges`
  - plus existing progressive restart tests and `buffered_pcm_source_preserves_samples_and_never_blocks_on_empty_producer`.
- Residual limit: a detached seek worker whose old callback is permanently wedged can remain blocked until it finishes/process exits; the player thread and UI remain responsive and the error is reported. Full cpal callback/device loss recovery still relies on the rodio stream error flag; physical device switching is not testable on this headless VM.

### 1.3 Light-theme contrast defects found by the new light-theme assertion run

- Root cause 1: `SettingsDialog` painted a hardcoded dark surface (`Hsla l=26/255`) while title/body used theme-derived dark `color_fg()/color_muted()` in light theme — Hotkeys and About dialogs were nearly unreadable (light OCR failed).
- Root cause 2: the auth/login screen uses a fixed dark stage photo but heading, subtitle, confirmation-code hints and inactive language/Connect-token links used `color_fg()`, which becomes dark ink in light theme — near-black text on the dark photo.
- Fix: light theme uses `color_panel2()` white surface + `color_border()` + explicit `color_fg()` text inheritance in settings dialogs; auth heading/subtitle/code hints/inactive language buttons/Connect token use `ON_VIVID` light text and light hover styling. Primary yellow auth button is unchanged.
- Validation: light-theme UX matrix now renders Hotkeys/About/login screen legibly and OCR passes; correctness is covered by the `ux-light` matrix and screenshots (`before-after/appearance-toggled-light.png`, `before-after/appearance-restored-dark.png`, `before-after/language-english.png`, `before-after/language-russian.png`).

### 1.4 i18n notices

- Replaced 34 direct `show_notice`/`show_error` Russian-only literals in `src/app.rs` with `localized_interface_text(...)` (Russian + English, existing KK/UZ fallback tables).
- Checker `python3 scripts/check_i18n.py` passes (`412` translated UI strings, `504` Kazakh entries, `504` Uzbek entries).
- UI language assertion switches settings `interface_language` `ru -> en -> ru` via real account language submenu clicks and settings JSON checks.
- Still present: some pre-existing raw Russian literals outside this set and server/detail strings; not claimed fully translated.

## 2. Expanded assertion-backed UX matrix (73 assertions per theme)

Script: `scripts/audit_ux_matrix.py`  
Method: real Xvfb + Openbox + xdotool mouse/keyboard + tesseract OCR (`rus+eng`) + Pillow pixel/crop assertions + real PulseAudio null-sink `pactl` sink-input + loopback metadata request/form log + filesystem settings/token/export/opened-log assertions. No AT-SPI claim.

Commands:
- dark: `python3 scripts/audit_ux_matrix.py --binary target/release/yandexfast --out docs/audit-evidence/audit-fixes3-20261228/ux-dark --theme dark`
- light: `python3 scripts/audit_ux_matrix.py --binary target/release/yandexfast --out docs/audit-evidence/audit-fixes3-20261228/ux-light --theme light`

Results:
- dark: **73 PASS / 0 FAIL / 73** (`ux-dark/ux-matrix.json`, `ux-dark/ux-matrix.md`)
- light: **73 PASS / 0 FAIL / 73** (`ux-light/ux-matrix.json`, `ux-light/ux-matrix.md`)

Expanded coverage includes:

- **Startup/auth**: authenticated startup wait (`startup-ready`), logout token removal + login screen (`logout-synthetic`), auth language/login-state assertions.
- **Navigation/routing**: Home, Wave, Library, Chart, Settings, Stations; detail header Back/Forward (`nav-back`, `nav-forward`); search empty/results/offline-error/retry with real `/search` request log; command palette; wave customize panel.
- **Account**: desktop account menu; compact account menu at 460×520; account Support link via fake `xdg-open` log; account language submenu open + English/Russian switch with settings JSON; account appearance submenu open + light/dark toggle and restore; logout.
- **Playlist**: sidebar playlist detail; Back/Forward; export JSON/CSV/TXT files; cover upload multipart loopback POST; private→public visibility POST; description POST; rename title update; empty-title create validation (no POST + notice); create public playlist POST + card; card body opens detail; JSON import via real input + loopback `/change-relative` requests.
- **Track/likes/context**: clean lyrics modal + Read all expansion + modal Listen (Pulse sink + yellow pause) + overflow menu + X close; right-click track context menu + “Add to end of queue” notice; row heart unlike Beta 24→23 with removal while Alpha remains.
- **Library**: every tab — Треки, Плейлисты, Альбомы, Артисты, Подкасты, История, Статистика — with distinct content OCR needles.
- **Playback/player**: row double-click resume/play with PulseAudio sink + yellow pause; Ctrl+Q queue; fullscreen Now Playing; poster hover pixel diff; Now Playing close; Ctrl+Space pause/resume pixels; Ctrl+Shift+Right seek timeline pixel diff; Ctrl+M mute persisted `0.82→0.0→0.82`; Ctrl+Up/Down volume `0.82→0.9→0.82`; shuffle/repeat pixel changes.
- **Mini player**: real width 460 + OCR title; mini play pause/resume pixel states; mini like unlike/restore pixel states; mini next twice + previous title cycle; expanded shuffle/repeat pixel states; expand/collapse real height `168→306→168`; restore button returns real `1024×800`.
- **Settings**: Equalizer sheet, Hotkeys dialog, crossfade switch persisted flip, About dialog + GitHub Issues fake-open log, Advanced settings expands Interface language section.
- **Compact layout**: compact account menu at 460×520; compact Ctrl+Q standalone Queue page at 460×520.
- **Negative states**: offline search error/retry, empty playlist title rejection without POST, unlike removes liked row, light/dark and language round-trips restore persisted settings.

### Full width/theme capture matrix

`scripts/audit_fixes_ui_audit.py --binary target/release/yandexfast --out docs/audit-evidence/audit-fixes3-20261228/<theme> --theme <theme> --widths 1440,1024,800,600,460`

- dark: 53 captures; light: 53 captures; total **106 fresh full-capture PNGs**.
- Resize persistence: requested 800×800, saved 800×800 in both themes (`persisted: true`).
- Resource samples (not a benchmark): dark RSS `291.5 MiB`, utime/stime ticks `4277/438`; light RSS `291.2 MiB`, utime/stime `4083/381`.
- Evidence directory total: **399 PNGs** across full captures, 73+73 assertion captures and curated before/after/contact sheet; manifest lists 413 files before checksum file.

## 3. 171-source-site control inventory (measured coverage)

Script: `scripts/build_control_matrix_fix3.py` (uses `scripts/build_ui_inventory.py:extract_source`).  
Outputs: `docs/audit-evidence/audit-fixes3-20261228/control-inventory.json` and `.md`.

Every one of the **171** button-like source sites in `src/app.rs` has one row with source line, function, static/dynamic id, role/state, and either named assertion IDs or an explicit blocked/noninteractive rationale. Reused primitives are deduplicated via `TESTED_SHARED_COMPONENT` (the listed scenario proves the shared component/handler family; it does not claim every instance was separately clicked).

Measured categories:

| Status | Count | Share |
|---|---:|---:|
| `TESTED_DIRECT` | 33 | 19.3% |
| `TESTED_SHARED_COMPONENT` | 59 | 34.5% |
| **Tested mapped total** | **92** | **53.8%** |
| `BLOCKED_FIXTURE_STATE` | 62 | 36.3% |
| `BLOCKED_LIVE` | 5 | 2.9% |
| `BLOCKED_PLATFORM` | 4 | 2.3% |
| `BLOCKED_OPERATOR` | 3 | 1.8% |
| **Blocked total** | **74** | **43.3%** |
| `NONINTERACTIVE` (informational ListItem/status) | 5 | 2.9% |

Blocked rationale groups:

- `BLOCKED_FIXTURE_STATE` (62): non-music continue cards/routes/mix cards, onboarding/changelog hidden states, error-state retry variants, carousel arrows, sidebar pin/collapse rows, wave settings pills/mood controls, playlist pin/delete/bulk/selection/reorder controls, destructive or multi-select actions, Now Playing sync/lyrics offset/word-sync/large-mode controls, advanced settings options (sidebar order/quality/animation/speed/sleep/cache/diagnostics/debug), toast dismiss, etc. These are not claimed as tested; the inventory names each rationale explicitly.
- `BLOCKED_LIVE` (5): auth language on logged-out flow, device login/cancel, manual token connect.
- `BLOCKED_PLATFORM` (4): audio output device selection (only PulseAudio null sink on headless VM), open cache folder (host file manager), copy diagnostics clipboard (host clipboard integration).
- `BLOCKED_OPERATOR` (3): check/install/restart update (signed release feed + `YANDEXFAST_UPDATE_PUBLIC_KEY` not present; updater disabled).

`rows_with_unverified_assertions` is empty for the dark release matrix: every named assertion referenced by the inventory exists and passes.

## 4. Evidence paths

Root: `docs/audit-evidence/audit-fixes3-20261228/`

- `manifest.json` — aggregate milestone manifest (binary SHA, capture counts, UX results, inventory summary, RustSec info, checks).
- `SHA256SUMS` — checksums of all evidence files.
- `selection-contact-sheet.png` — curated 16-image contact sheet across themes/widths/assertions.
- `before-after/` — curated comparisons:
  - `lyrics-before-raw-lrc.png` (FIX2 release screenshot showing raw `[00:00.00]` tags)
  - `lyrics-after-clean-lrc.png`, `lyrics-after-clean-lrc-light.png`
  - `appearance-toggled-light.png`, `appearance-restored-dark.png`
  - `language-english.png`, `language-russian.png`
  - `fix2-compact-queue-before-600.png`, `fix2-compact-queue-after-600.png`, `fix2-compact-account-after-460.png`
- `dark/` and `light/` — 53+53 full-width captures with `manifest.json`.
- `ux-dark/` and `ux-light/` — 73+73 assertion matrices and per-assertion PNGs under `ux/`.
- `control-inventory.json` / `control-inventory.md` — 171-row source-site mapping.
- `rustsec-audit.log` — official isolated RustSec audit output.

## 5. Local checks (release binary)

| Check | Command | Result |
|---|---|---|
| Format | `cargo fmt --check` | exit 0 |
| Tests | `cargo test --locked --offline` | **164 passed, 0 failed** |
| Clippy | `cargo clippy --all-targets --locked --offline -- -D warnings` | exit 0 |
| Release build | `cargo build --release --locked --offline --bin yandexfast` | exit 0 |
| i18n | `python3 scripts/check_i18n.py` | exit 0 (`412` / `504` / `504`) |
| Shell | `bash -n scripts/*.sh` | exit 0 |
| Python compile | `python3 -m py_compile scripts/*.py` | exit 0 |
| Diff check | `git diff --check` | exit 0 |
| UX dark | `audit_ux_matrix.py ... --theme dark` | **73 PASS / 0 FAIL** |
| UX light | `audit_ux_matrix.py ... --theme light` | **73 PASS / 0 FAIL** |
| Full visual matrix | `audit_fixes_ui_audit.py ...` dark + light | **53 + 53 = 106 captures** |
| Control inventory | `build_control_matrix_fix3.py --out ... --ux .../ux-dark/ux-matrix.json` | exit 0, 171/171 rows mapped |
| Dependency audit | `cargo audit --db /tmp/opencode/advisory-db --no-fetch` | **exit 1: 1 vulnerability + 8 unmaintained warnings** (not green, not bypassed) |

### RustSec details

- Official public DB: `https://github.com/rustsec/advisory-db`, isolated clone `/tmp/opencode/advisory-db`, commit `a2b2d223778c83426a56eee2f20ae3eb3127c50e` (2026-12-27), 1695 advisories loaded; no global package/cache changes.
- `RUSTSEC-2026-0724` — zbus 5.19.1, CVSS 5.5 medium, patched `>=6.9.0`. Transitive chain: gpui/accesskit/souvlaki/tray-icon/ashpd/ksni; zbus 6.9.0 already exists for notify-rust but cannot satisfy these dependents without upstream migration. Not suppressed or ignored.
- 8 unmaintained warnings: chrono, instant, paste, rustls-pemfile, ttf-parser, zbus_names, zvariant, zvariant_derive.

### MPRIS / pinning / signing / i18n status

- **MPRIS shuffle**: `souvlaki 0.9.3` exposes `MediaControls::set_shuffle` only on macOS; Linux MPRIS has no shuffle-property publisher in its current API. App shuffle event/state works; property publication remains unsupported, not claimed fixed.
- **Workflow pinning**: `.github/workflows/{ci,release,warm-macos-cache}.yml` still reference tag/stable Action refs (`actions/checkout@v7`, `dtolnay/rust-toolchain@stable`, `Swatinem/rust-cache@v2`, `actions/upload-artifact@v7`, `actions/download-artifact@v8`, `softprops/action-gh-release@v2`). Pinning to immutable SHAs/release signing key remains an operator/network/security-review task; no private keys were created, read, printed or committed; no release/push/deploy performed.
- **i18n**: 34 notices localized; checker passes; language switch en→ru asserted; remaining raw literals and server data are stated, not claimed translated.

## 6. Remaining platform/environment limitations

- AT-SPI/screen reader testing blocked: `python3-pyatspi` and `/usr/libexec/at-spi-bus-launcher` absent; no global packages installed. No AT-SPI or OS screen-reader PASS is claimed.
- Windows/macOS native GUI, VoiceOver/Narrator/UIA, notarization/code signing not testable on Linux VM.
- Physical audio output device switch/loss not testable; validated against isolated PulseAudio null sink only.
- Broadcast MPRIS shuffle property unsupported by current souvlaki Linux API (documented above).
- Residual audio risk: if cpal callback totally stops without setting stream error flag, detached seek worker can remain pending until process exit despite player-thread timeout; physical device loss relies on stream error flag/recovery tests.
- RustSec vulnerability `RUSTSEC-2026-0724` remains flagged for zbus 5.19.1; requires upstream-compatible dependency migration, not bypassed.
- Update signing private key and SHA-pinned workflow Actions remain operator/network tasks; no release artifact created/published.
