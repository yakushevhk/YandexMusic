# OWNER-YANDEXMUSIC-FIX4-1228-1249 — direct blocked-control coverage, WCAG contrast/focus/truncation/overlap, bounded seek callback ownership, zbus/CI checks

## Identity

- Branch: `audit-fixes/go-20261228`
- Base before this milestone: `3808ccb352a8bf58be81f5530f508800f2467e5c`
- Code commits: `efe9b657828711301bc1b5e85f67f5feefce79bb` — bounded seek hardening; `130d98ec274280bb22012339c1db77f43d98250c` — contrast/focus/layout/overlay fixes; `74c6712e4e454355e8814a83ae61cd4150886fc9` — fixture and direct-control audit coverage; `1c55360e035a204dbce2f40cb814a9009fb3963f` — verified SHA CI pinning
- Release binary: `target/release/yandexfast`
- Release SHA-256: `3b9a618d6167f7611610ef25ba5d8f226e49e3afdd490cba10cb9a0423e40f20`
- Binary size: `68,560,024` bytes
- All runtime scenarios use only original synthetic WAV tones, synthetic PNG covers and loopback HTTP metadata. No live Yandex account, protected media, credentials, network account flow, release keys, deployment, push to main or release publish occurred.

## 1. Fixes in this milestone

### 1.1 Light/dark contrast, focus ring, wave and poster readability

- Modal Listen button: replaced `color_black()` text/icon foreground with `ON_YELLOW`; in light theme the old near-white-on-yellow was measured at 1.07:1 in the FIX3 screenshot and 4.909:1 after the fix; source palette ratios are 1.102:1 before and 17.483:1 after (threshold 4.5:1). Calendar ticket text also uses `ON_YELLOW`.
- Light accent text: `color_accent_text()` light lightness `.28 -> .22`, giving 4.796:1 on `#f5f5f5` and 5.226:1 on white (previous 3.169:1 / 3.453:1).
- Focus outlines: added `focus_ring_color()` / `focus_surface()` and theme ring/selection/progress settings; light focus ring changed from yellow-on-white (1.102:1) to dark olive (4.796:1 static, real focused Search nav measured `3.924:1` against the highlighted surface), dark ring measured `11.96:1`; yellow primary-button focus uses a black border.
- Wave page: added adaptive `wave_ink()`, `wave_solid_ink()`, `wave_accent()` so light theme uses dark ink on pastel/gradient backgrounds while dark theme keeps white/yellow; fixed wave settings icons/reset/close, selected pill borders, active lyrics word colors and header labels. Light active Wave rendered title contrast measured in `visual-checks.json`.
- Poster hover overlay: uses `SCRIM_BLACK.opacity(0.48)` with light icons (`ON_VIVID`) so controls remain visible over bright covers; light feature cards use `SCRIM_BLACK.opacity(0.48)` overlay to keep white text readable on bright gradients (worst-case palette check 5.167:1).
- Dark secondary text `color_dim()` lightness `.302 -> .52` (palette ratio 4.691:1 vs panel), fixing a WCAG AA failure found by the new palette audit.

### 1.2 Truncation, tab wrapping and toast overlap

- Sidebar navigation labels: kept the FIX3 204 px sidebar geometry (so all existing scroll/click coordinates remain stable) and tightened nav item padding/gap so both full “Для вас и Тренды” and “Книги и подкасты” render without ellipsis at 1024 px in light and dark themes.
- Library tabs at width < 1080: compact gap/padding and 12 px tab text. OCR row checks pass for 800 and 600 single-row tabs, and 460 wrap places “Статистика” with other tabs instead of alone.
- Toast/error banners: hidden while track modal, settings dialog, onboarding, changelog or command palette overlays are open (`modal_overlay_open`); verified with real right-click queue-end notice + track modal in both themes (`toast-hidden-under-modal-light/dark`).

### 1.3 Residual bounded seek callback ownership/cancellation

- `BufferedPcmSource` now increments a heartbeat observed from `next()`; `try_seek_with_timeout` uses a bounded 250 ms heartbeat probe (PulseAudio/CPAL periods can exceed 40 ms under software rendering) plus bounded 750 ms worker wait, cancellation flag, and a `SeekCoordinator` limiting in-flight workers to 2 with RAII `SeekPermit`s. Explicit `SeekFailure::{Timeout,CallbackStalled,Busy}` paths report localized errors and mark failed streams; fresh rebuild/recovery players are not rejected by a pre-play heartbeat probe. Direct, rebuild and recovery seek paths all use the wrapper.
- Added/updated player tests (31 player tests pass; full suite 165 pass). Real loopback podcast Now Playing +15/-15 seek persisted position changed `saved_position 20.0->37.79` then `saved_position 37.79->25.0` with no timeout error, closing the earlier seek regression found during UI validation.

### 1.4 Direct blocked-control coverage and fixture expansion

- Direct checks: **66 PASS / 0 FAIL / 66 checks** (`controls/control-direct.json`, `.md`, screenshots under `controls/scenarios/`). Every previously `BLOCKED_FIXTURE_STATE` and `BLOCKED_PLATFORM` source site is now exercised individually with real xdotool clicks and OCR/pixel/filesystem/loopback/PulseAudio corroboration: onboarding/changelog; Home carousel arrow, concert card, legacy continue/forgotten rows, recent-search chip, wave hero toggle and Wave title/main play; non-music continue cards, last-played play, speed, mix grid and mixes page cards, tab; podcast bookmark/seek; sidebar album/artist/liked rows, collapse/expand, artist shuffle/like/pin; playlist pin, reorder up/down, row remove, selection clear/remove, add-current, delete; queue reorder up/down, selection clear/remove; mini expanded dislike; Now Playing synced lyrics; Lyrics offset −/+ (settings returns to zero), word-sync (LRCLIB loopback request), large mode; Wave activity pill, diversity card, mood circle (exact JSON seeds in `/rotor/session/new`); advanced sidebar order up/down, output devices (test-only env device fixture), sleep timer options, clear visual cache sentinels, open cache folder, clear local activity, changelog, copy diagnostics/notice close, issue draft URL, debug overlay; library failure retry; token-delete retry; error-toast close.
- Final inventory: **171** source sites — `99` `TESTED_DIRECT`, `59` `TESTED_SHARED_COMPONENT`, `5` `BLOCKED_LIVE`, `3` `BLOCKED_OPERATOR`, `5` `NONINTERACTIVE`; blocked fixture/platform count `0`.
- Shared-component rows (59) remain explicitly conservative: they name reusable primitives/handlers exercised through scenarios, not individually clicked instances. Live account/device-login/token-connect (5) and signed updater/check/install/restart (3) remain blocked by audit constraints.
- Fixture additions in `scripts/ui_fixture_audit.py`/`scripts/audit_fixes_ui_audit.py`: concert block and `/concerts/*` metadata/place endpoints, non-music tabs/mixes links, test-only loopback LRCLIB endpoint + `YANDEXFAST_TEST_LRCLIB_BASE`, `YANDEXFAST_TEST_OUTPUT_DEVICES`, `YANDEXFAST_TEST_LIBRARY_FAIL_ONCE`, settings/env hooks and stable server flags. No live endpoint is proxied.

### 1.5 zbus advisory investigation (isolated dependency cache, not suppressed)

- Official RustSec DB `/tmp/opencode/advisory-db` at commit `a2b2d223778c83426a56eee2f20ae3eb3127c50e` (`2026-12-27T00:01:30Z`), 1695 advisories loaded.
- Isolated project `/tmp/opencode/zbus-probe` + isolated Cargo home `/tmp/opencode/zbus-cargo-home` (copied index/cache) attempted `cargo update -p zbus@5.19.1 --precise 6.9.0 --offline`; it failed because `souvlaki v0.9.3` requires `zbus ^5.15` (and GPUI/accesskit/atspi/ashpd/ksni lock zbus 5.x). See `zbus-isolated-update-attempt.log`, `cargo-tree-zbus-5.log`, `cargo-tree-zbus-6.log`. No advisory ignore, no Cargo patch, no GPUI break.
- `cargo audit --db /tmp/opencode/advisory-db --no-fetch` remains exit 1: `RUSTSEC-2026-0724` zbus 5.19.1 (patched >=6.9.0) plus 8 unmaintained warnings. zbus 6.9.0 already satisfies `notify-rust 4.19.0` only. This remains a documented upstream migration blocker.

### 1.6 CI Action pinning (verified public upstream SHAs)

- `git ls-remote` verification log: `ci-action-refs-ls-remote.log`. All workflow `uses:` refs now immutable commit SHAs with version comments: `actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1` (v7), `dtolnay/rust-toolchain@e3de266d830a87de7ef0d2a8fd0427848d6e58f1` (stable branch commit pinned), `Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0` (peeled v2 tag commit), `actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9` (v7), `actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333` (v8), `softprops/action-gh-release@3bb12739c298aeb8a4eeaf626c5b8d85266b0e65` (v2).
- No workflow was pushed or published. `dtolnay/rust-toolchain` has no semver tag; its `stable` branch commit is pinned and should be refreshed deliberately.

### 1.7 i18n and both themes

- `python3 scripts/check_i18n.py`: `i18n coverage ok: 412 translated UI strings, 504 Kazakh entries, 504 Uzbek entries`. Both dark and light UX matrices pass the language submenu en→ru round-trip; no new UI literal strings were added outside existing localized helpers.

## 2. Validation results (release binary)

| Check | Command | Result |
|---|---|---|
| Format | `cargo fmt --check` | exit 0 |
| Tests | `cargo test --locked --offline` | 165 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.35s |
| Clippy | `cargo clippy --all-targets --locked --offline -- -D warnings` | exit 0 |
| Release build | `cargo build --release --locked --offline --bin yandexfast` | exit 0 |
| i18n | `python3 scripts/check_i18n.py` | i18n coverage ok: 412 translated UI strings, 504 Kazakh entries, 504 Uzbek entries |
| Shell scripts | `bash -n scripts/*.sh` | exit 0 |
| Python compile | `python3 -m py_compile scripts/*.py` | exit 0 |
| Whitespace | `git diff --check` | exit 0 |
| UX dark | `audit_ux_matrix.py --theme dark` | 73 PASS / 0 FAIL / 73 |
| UX light | `audit_ux_matrix.py --theme light` | 73 PASS / 0 FAIL / 73 |
| Direct controls | `audit_fix4_controls.py` | 66 PASS / 0 FAIL / 66 |
| Visual focus/overlap | `audit_fix4_visual.py` | 5 PASS / 0 FAIL / 5 |
| Contrast/layout | `audit_fix4_contrast.py` | static 15/19, rendered 1/2, layout 8/8 (FIX4 failures=0) |
| Dependency audit | `cargo audit --db /tmp/opencode/advisory-db --no-fetch` | exit 1: 1 vulnerability (RUSTSEC-2026-0724 zbus 5.19.1) + 8 unmaintained warnings; not bypassed |

- Full-width capture matrices: dark `53` captures, light `53` captures across 1440/1024/800/600/460; resize persistence `{'requested': [800, 800], 'saved_width': 800.0, 'saved_height': 800.0, 'persisted': True}` / `{'requested': [800, 800], 'saved_width': 800.0, 'saved_height': 800.0, 'persisted': True}`.
- Contrast audit summary: `{"static_pass": 15, "static_total": 19, "rendered_pass": 1, "rendered_total": 2, "layout_pass": 8, "layout_total": 8, "baseline_failures": 5, "failures": 0}`. Layout checks: 8 rows (see `contrast-audit.md`).
- Direct-control failures: `[]`.
- Visual focus/overlap checks: `[('focus-ring-light', 'PASS'), ('focus-ring-dark', 'PASS'), ('toast-hidden-under-modal-light', 'PASS'), ('toast-hidden-under-modal-dark', 'PASS'), ('wave-active-light-contrast', 'PASS')]`.
- Inventory status counts: `{'BLOCKED_LIVE': 5, 'BLOCKED_OPERATOR': 3, 'NONINTERACTIVE': 5, 'TESTED_DIRECT': 99, 'TESTED_SHARED_COMPONENT': 59}`; `rows_with_unverified_assertions`: `0`.
- Evidence root: `docs/audit-evidence/audit-fixes4-20261228/`; aggregate `manifest.json`, `SHA256SUMS`, `selection-contact-sheet.png`, `before-after/`, `dark/`, `light/`, `ux-dark/`, `ux-light/`, `controls/`, `visual/`, `contrast-audit.*`, `control-inventory.*`, logs.

## 3. Remaining limitations / blocked items

- AT-SPI/real screen reader testing is unavailable on this host (`python3-pyatspi` and `/usr/libexec/at-spi-bus-launcher` absent; no global packages installed). No AT-SPI or OS screen-reader PASS is claimed.
- macOS/Windows native UI, VoiceOver/Narrator/UIA, code signing/notarization, physical audio output device switching/loss remain unverified on this headless Linux VM; output-device selection was exercised only via the explicit synthetic env device fixture and PulseAudio null sink. The `open-cache-folder`/external links use the fake xdg-open logger and clipboard copy verifies the GPUI clipboard request/notice, not OS clipboard contents.
- zbus `RUSTSEC-2026-0724` remains flagged because all GPUI/accesskit/atspi/ashpd/ksni/souvlaki dependents require zbus 5.x; no suppression or breakage was introduced. Requires upstream-compatible migration and a new audit.
- Live Yandex device login/manual token/account flows (5 source sites) and signed update check/install/restart (3 source sites) remain blocked by audit/operator constraints. Update signing private key and verified release feed remain operator tasks; no release artifact was published.
- MPRIS shuffle property publication remains unsupported by current `souvlaki 0.9.3` Linux API; app shuffle state itself works.
- Shared-component audit remains conservative (59 rows) and is not presented as individually clicked coverage.
