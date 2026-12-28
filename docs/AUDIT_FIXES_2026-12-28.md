# AUDIT-FIXES 2026-12-28

## Scope and identity

- Base `main` commit: `905eafb010d4374b39ae40378611bbe5939abd7e`
- Working branch: `audit-fixes/go-20261228` (no push, no force, no deployment)
- Release binary: `target/release/yandexfast`
- Release binary SHA-256: `fd798ff856ef802709bf52cdf83e1cb91489f3a56eb67a3de7da634df1dc6518`
- Size: `68,409,368` bytes
- All tests/UI checks use only synthetic local WAV/PNG data and loopback metadata. No live Yandex account, protected music, secrets, external messaging, deployment or hosted CI was used.

## Implemented fixes

### P1

1. **Account epoch and request ordering (P1-1/P1-8)**
   - Added account-epoch guards to playlist creation/mutations, like/dislike, card playback, wave settings/refill and lyrics completion paths.
   - Added `card_play_generation`, `wave_request_generation`, `wave_settings_generation`, `lyrics_request_generation` so older in-flight responses cannot overwrite newer intent.
   - `reset_account_scoped_state()` now clears `liked_ids`, navigation history/forward stack, return/queue state, modal/context overlays, notifications and request generations.
   - Logout now also stops MPRIS/tray metadata through `media.stopped()`/`tray.stopped()`.
   - Lyrics completion now captures account epoch, track id and request generation; mode toggles cannot overwrite a newer request.

2. **Bounded media, prefetch and HTTP bodies (P1-2/P2-1)**
   - Added byte limits: API JSON 16 MiB, lyrics/LRCLIB 8 MiB, covers 16 MiB, memory audio 256 MiB, prefetch per-track 96 MiB and total prefetch cache 192 MiB.
   - `fetch_stream_bytes()`, API JSON, lyrics, LRCLIB and cover downloads now enforce declared and streamed byte caps.
   - Prefetch cache rejects oversized entries and enforces a total memory budget.
   - Cover temp files use process + atomic sequence names, create parent directories, validate URL/HTTPS policy and reject oversized bodies.
   - Progressive memory-limit overflow now breaks the worker instead of draining the stream forever; cancellation clears buffered bytes; worker handles are reaped without blocking UI; unknown-content-length `SeekFrom::End` is rejected; non-restart evicted positions return `UnexpectedEof` rather than clean EOF; buffered fraction uses contiguous/high-water downloaded coverage.

3. **Signed update boundary (P1-3)**
   - Enabled `self_update` `signatures` feature (zipsign/ed25519).
   - Added compile-time `YANDEXFAST_UPDATE_PUBLIC_KEY` key parsing via `YANDEXFAST_UPDATE_PUBLIC_KEY` (exact 32-byte hex); installs refuse with a truthful error when no public key is compiled in.
   - Startup auto-update now only checks (`spawn_update_check(false)`); installing requires explicit user action.
   - Added parser regression test and humanized missing-key error.
   - Remaining operational step (not done offline): configure the release signing secret and pin GitHub Actions to immutable SHAs.

4. **Crossfade and track finish lifecycle (P1-4/P2-12)**
   - Removed unconditional `player.stop()` before preparing the next track; the old player now remains until the new `Load` command performs fade-out/fade-in.
   - Preparation errors explicitly stop the old player.
   - Added `next_track_available()` so crossfade completion only fires when a real next track exists, preventing false completion/duplicate `trackFinished` and stream completion.
   - next/previous/manual queue loads reset per-track stream recovery attempts.

5. **EQ nominal gain (P1-6)**
   - Corrected RBJ amplitude from linear gain to `sqrt(linear_gain)` (i.e. `10^(dB/40)`).
   - Added `peaking_band_applies_nominal_not_doubled_db_gain`: +6 dB now measures within tolerance of 1.995× rather than ~4×; existing bass/treble test thresholds updated to nominal gain.

6. **Player safety fixes (P1-5/P1-7 partial)**
   - Empty-player `try_seek()` is treated as failure so rebuild path is used instead of silent lost seek.
   - Recovery seeks verify the result, recoverability state is preserved accurately, and failed recovery no longer emits a misleading `Ended`.
   - Invalid/NaN volume commands are rejected.
   - Sleep fade clears itself after its duration instead of keeping the worker busy forever.
   - Remaining architectural items are listed below.

### P2/P3

- **Shuffle/Repeat All:** fixed history trimming for queues >=512 and removed `previous()` jump to unplayed future tails; added large-queue and start-of-shuffle regression tests.
- **Wave races:** guarded wave load/refill/settings by account epoch, request generation and session id; failed wave load clears stale queue metadata.
- **Lyrics:** parsed synced LRC before showing in track modal, added explicit lyrics error state, request generation guard, translated lyrics controls via localized helper, and selected/toggled state for word-sync/large-text toggles.
- **Storage:** added process single-instance `flock` lock; newer-schema/oversized/unreadable stores now fail closed; backup failures are reported truthfully; `.corrupt` backups are removed on activity clear; settings numeric fields clamp on load; backup regression tests added.
- **Networking:** idempotent GET retries with bounded backoff + jitter for network/429/5xx; OAuth `slow_down` waits five seconds and continues polling.
- **MPRIS/lifecycle:** system Play restarts an empty current track; SetVolume rejects non-finite values; volume slider synchronizes from external volume changes during render; Logout stops media/tray metadata.
- **URL/link boundary:** API URLs resolved from base with origin check; exact Yandex Music host allowlist; external API links only https; OAuth verification URL allowlist; loopback test base URL parsed and verified; remote HTTP restricted to loopback fixtures; Debug output for token-bearing clients/device codes redacted.
- **Compact layout:** liked-pin hidden below 620 px height so account control stays reachable; verified in real 460×520 and 600×600 PNGs.
- **Responsive/UI flow:** window-size persistence also runs in tick; stale near-end position is cleared; resume picks maximum positive server/local position; Escape persists onboarding dismissal; global page navigation closes overlays; arrow keys no longer steal focus from library/detail filters; track modal has Dialog role/label.
- **i18n:** KK/UZ missing-key fallback now uses English instead of Russian; lyrics UI strings converted to localized helper; i18n checker remains passing.
- **Tests/CI:** added regression tests for API origin escape, body caps, remote URL policy, loopback validation, progressive worker cap termination, unknown-length seek, nominal EQ gain, large shuffle queue, shuffle start, newer-schema refusal and backup failure. CI now also runs `python3 -m py_compile scripts/*.py`.

## Local verification (exact commands)

| Check | Command | Result |
|---|---|---|
| Formatting | `cargo fmt --check` | exit 0 |
| i18n | `python3 scripts/check_i18n.py` | exit 0 (`412` strings, `504` KK, `504` UZ entries) |
| Shell syntax | `bash -n scripts/*.sh` | exit 0 |
| Python compile | `python3 -m py_compile scripts/*.py` | exit 0 |
| Unit tests | `cargo test --locked --offline` | **157 passed, 0 failed** |
| Clippy | `cargo clippy --all-targets --locked --offline -- -D warnings` | exit 0 |
| Release build | `cargo build --release --locked --offline --bin yandexfast` | exit 0 |
| Diff check | `git diff --check` | exit 0 |
| Dependency audit | `cargo audit --no-fetch` | blocked: local RustSec advisory DB absent; not claimed green |

## Real X11 / Xvfb UI audit

Script: `scripts/audit_fixes_ui_audit.py`

Environment: Xvfb `1600×1100×24`, Openbox, isolated XDG config/cache, PulseAudio null sink for non-musical WAV playback, ImageMagick `import`, xdotool. `python3-pyatspi` is not installed on the host, so this run uses real X11 keyboard/mouse input and PNG capture without AT-SPI, and does not claim screen-reader verification.

- **106 real PNG captures** in `docs/audit-evidence/audit-fixes-20261228/`:
  - `dark/`: 53 captures, manifest `dark/manifest.json`
  - `light/`: 53 captures, manifest `light/manifest.json`
  - combined `manifest.json` and `SHA256SUMS`
- Captured states at widths `1440/1024/800/600/460`: Home, Wave, Library, Chart, Settings, Stations, Search empty, Command palette; later at 460 also compact variants.
- Captured `1024` search loading, populated results, and offline error state.
- Captured `1024/600` synthetic playback, queue, fullscreen Now Playing (including hover controls at 1024), and mini player.
- Source of truth for binary: release binary SHA-256 above.
- Window resize persistence measured in live app: requested `800×800`, saved in `settings.json` as `800.0×800.0` in both dark and light runs (`persisted: true`).
- Resource sample at end of scripted session from `/proc/<pid>/statm`: dark `291.7 MiB`, light `298.3 MiB` RSS; cumulative utime/stime ticks recorded in manifests. This is a debug-at-end sample, not a controlled performance benchmark.
- Compact account control fix compared with old screenshot `docs/audit-evidence/final-release-20261228/geometry/dark/600x520-home.png`; after captures `dark/dark-460-home.png`, `dark/dark-600-home.png`, `light/light-460-home.png` show account control visible.

## Remaining blocked / deferred

1. `cargo audit` could not use a fresh RustSec DB; audit status of `RUSTSEC-2026-0724` and other advisories is not independently reverified. No warning was suppressed or bypassed.
2. Audible/device crossfade verification was not acoustically measured; code path and UI playback were exercised with null sink/synthetic tones.
3. Full audio callback decoupling (network reads decoded on cpal callback) and timeout-bounded rodio `try_seek` require a larger decoder/ring-buffer refactor and remain architectural risk.
4. Shared progressive restart state contention between old and new decoders during seek rebuild remains a design risk; non-restart eviction now fails explicitly.
5. MPRIS Linux Shuffle property publication remains unavailable through current souvlaki API path (no-op), though event handling works.
6. Update signing requires operator-provided release private key and Actions pinned by SHA; no private key was created, read, printed or committed.
7. Windows/macOS native GUI, VoiceOver/Narrator, physical audio-device loss/switch and tray tooltip were not runnable on this Linux host.
8. AT-SPI accessibility assertions and every individual control click could not be rerun because `python3-pyatspi` is absent; existing UI harness remains available where pyatspi is installed.
9. Some user-facing notices outside the lyrics flow remain raw Russian literals; the i18n checker validates `.tr` tables, not every literal sink.

## Suggested follow-up features

- Async cancellable reqwest transport for account-scoped requests.
- Dedicated audio producer thread with bounded PCM ring buffer (fixes callback stalls and seek deadlock class).
- Keyring-backed token storage with file fallback.
- Content-addressed cover cache index with max-object LRU and signed update workflow automation.
- Optional loudness normalization/EQ per-track profile and ListenBrainz opt-in scrobbling.
