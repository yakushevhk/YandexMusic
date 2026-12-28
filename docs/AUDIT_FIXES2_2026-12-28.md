# OWNER-YANDEXMUSIC-FIX2-1228-1110 — UX/UI matrix + audio architecture milestone

## Identity

- Branch: `audit-fixes/go-20261228`
- Base for this milestone: `f84d3683d494d26647291c2662328fc1ae02c5ef`
- Release binary: `target/release/yandexfast`
- Release SHA-256: `8ed40dda2b773a090eacab4174aff776effa5f2b3c32bf552b267359ea991844`
- Binary size: `68,410,392` bytes
- All checks use synthetic WAV/PNG + loopback metadata. No live account, protected media, credentials, external communications, push to main or deployment.

## Audio / player architecture resolved in this milestone

1. **Producer-thread bounded PCM ring buffer** (`src/player.rs`)
   - `prepare_decoder_player` now wraps the rodio `Decoder` in `BufferedPcmSource`.
   - Decoding and network reads run on `yf-pcm-producer`, never on the cpal callback.
   - Ring is bounded to `MAX_PCM_BUFFER_SAMPLES = 44_100 * 2 * 5` samples (~5 s stereo 44.1 kHz, ~1.7 MiB) with condvar backpressure; producer blocks when full, never grows unbounded.
   - Audio callback returns `0.0` underrun silence while the queue is temporarily empty and does not stall `periodic_access` (volume/seek/pause processing).
   - Producer `seek_request` handling runs decoder `try_seek` off the audio thread; `BufferedPcmSource::try_seek` returns immediately after signaling the producer. This removes network/decoder blocking from the audio callback seek path.
   - Regression test `buffered_pcm_source_preserves_samples_and_never_blocks_on_empty_producer` verifies sample preservation and non-blocking empty behavior.
2. **Restart decoder isolation for seek rebuilds**
   - Seekable rebuild now stops/drops the old decoder before cloning shared progressive state, preventing old/new readers from thrashing the shared restart target.
3. **Compact queue behavior**
   - `Ctrl+Q` on compact viewports (`width < 960`) opens the standalone Queue page instead of a compact Now Playing view that hid the queue below an unscrollable primary pane. Verified by real 600×600 before/after captures.
4. **MPRIS shuffle**
   - `souvlaki 0.9.3` exposes `set_shuffle` only on macOS; Linux MPRIS has no shuffle-property publisher in the current dependency API. Event handling remains, property publication is documented blocked rather than claimed.
5. **Residual audio risk**
   - If the underlying cpal output callback stops completely without setting the stream error flag, rodio's synchronous `Player::try_seek` can still wait for feedback. The audio callback itself is now non-blocking, so ordinary network stalls no longer stall seek coordination; full timeout isolation would require replacing rodio's Player/seek control layer and remains documented.

## UX/UI assertion matrix (31/31 PASS)

- Script: `scripts/audit_ux_matrix.py`
- Matrix: `docs/audit-evidence/audit-fixes2-20261228/ux-matrix.md`
- Machine-readable: `docs/audit-evidence/audit-fixes2-20261228/ux-matrix.json`
- Evidence folder: `docs/audit-evidence/audit-fixes2-20261228/ux/`
- Method: real Xvfb + Openbox + xdotool keyboard/mouse, tesseract OCR (`rus+eng`) for visible text, Pillow pixel assertions for focus/toggles/progress, PulseAudio null-sink `pactl` for actual synthetic audio playback, loopback FakeMetadataServer request log, filesystem settings/token assertions. No AT-SPI assertion is claimed because `python3-pyatspi`/at-spi-bus-launcher are unavailable and no global package was installed.

Assertions proven in the real application:

- Routes: Home, Wave, Library, Chart, Settings, Stations with OCR titles.
- Wave settings panel open via real click; Search empty/populated/offline-error states with `/search` request log and OCR.
- Command palette open; playlist detail open; track modal; context menu with queue actions.
- Playback start via double-click with yellow pause pixel + live PulseAudio sink-input; queue (`Сейчас играет` / `Далее в очереди`); fullscreen Now Playing + hover pixel diff; Pause/Resume via Ctrl+Space pixel/state.
- Mute via Ctrl+M persisted volume `0.82→0.0→0.82`; volume keys `0.82→0.9→0.82`; shuffle/repeat visual state pixel changes; mini player real window width `460` + track OCR.
- Settings: EQ sheet, Hotkeys dialog, crossfade switch persisted JSON `True→False`; compact account menu at `460×520`; account menu at `1024`; synthetic logout removes token file and shows login screen.
- Resize persistence: requested `800×800`, saved `800×800` in both theme sessions (`persisted: true`).
- Dark/light theme covers full 106-capture matrix at `1440/1024/800/600/460`.

### Coverage limitations

The 31 assertion rows cover route/control families and the interactive controls listed above, not literally every one of ~171 button-like source sites in one automated pass. Existing source inventory and pre-existing manual matrices remain historical evidence. `python3-pyatspi` is not installed, so screen-reader/AT-SPI semantics could not be re-run in this environment; no AT-SPI/physical OS-reader PASS is claimed. Windows/macOS GUI, VoiceOver/Narrator, physical audio-device switch, tray tooltip and protected service playback were not run.

## Screenshots / manifests / curated comparison

- Full screenshot run: **106 PNG** (`dark/`: 53, `light/`: 53) via `scripts/audit_fixes_ui_audit.py`, release binary.
- All PNG under evidence folder (including assertion captures, curated sources and contact sheet): **153 PNG**.
- Combined manifest: `docs/audit-evidence/audit-fixes2-20261228/manifest.json`
- Per-theme manifests: `.../dark/manifest.json`, `.../light/manifest.json`
- Checksums: `docs/audit-evidence/audit-fixes2-20261228/SHA256SUMS`
- Selection contact sheet: `docs/audit-evidence/audit-fixes2-20261228/selection-contact-sheet.png`
- Curated before/after:
  - Compact account before: `docs/audit-evidence/final-release-20261228/geometry/dark/600x520-home.png`
  - Compact account after: `docs/audit-evidence/audit-fixes2-20261228/before-after/compact-account-after-460.png` (and 460 light / 600 dark)
  - Compact queue before: `docs/audit-evidence/audit-fixes-20261228/dark/dark-600-queue.png`
  - Compact queue after: `docs/audit-evidence/audit-fixes2-20261228/before-after/compact-queue-after-600.png` (and light)
  - Search error after: `docs/audit-evidence/audit-fixes2-20261228/before-after/search-error-after-1024.png`

## Local checks (release milestone)

| Check | Command | Result |
|---|---|---|
| Format | `cargo fmt --check` | exit 0 |
| Tests | `cargo test --locked --offline` | **158 passed, 0 failed** |
| Clippy | `cargo clippy --all-targets --locked --offline -- -D warnings` | exit 0 |
| Release build | `cargo build --release --locked --offline --bin yandexfast` | exit 0 |
| i18n | `python3 scripts/check_i18n.py` | exit 0 (`412` / `504` / `504`) |
| Shell | `bash -n scripts/*.sh` | exit 0 |
| Python compile | `python3 -m py_compile scripts/*.py` | exit 0 |
| Diff check | `git diff --check` | exit 0 |
| UX assertions | `python3 scripts/audit_ux_matrix.py --binary target/release/yandexfast --out docs/audit-evidence/audit-fixes2-20261228` under Xvfb/Openbox/Pulse | **31 PASS / 0 FAIL** |
| Full visual matrix | `python3 scripts/audit_fixes_ui_audit.py ...` dark + light | **53 + 53 captures**, resize persisted |
| Dependency audit | `cargo audit --no-fetch` | blocked: local advisory DB absent; not claimed green |

### Resource measurements (not controlled benchmark)

From release process `/proc/<pid>/statm` at end of each scripted session:

- dark: RSS `304.1 MiB`, cumulative utime `4547` / stime `364` ticks.
- light: RSS `303.2 MiB`, cumulative utime `4516` / stime `372` ticks.

These include the entire long screenshot session and are not idle/playback comparative benchmarks.

## Still blocked / deferred

- AT-SPI screen-reader assertions (`python3-pyatspi` and `/usr/libexec/at-spi-bus-launcher` absent; no global install performed).
- Physical OS audio output and real device loss/switch; validated only against isolated PulseAudio null sink.
- Windows/macOS native GUI, system accessibility, code signing/notarization.
- Linux MPRIS Shuffle property publication (not supported by current souvlaki API).
- Full timeout isolation if cpal callback entirely dies while rodio `Player::try_seek` waits; requires replacing rodio Player seek control.
- RustSec audit status (advisory DB unavailable offline; `RUSTSEC-2026-0724` and others not independently reverified).
- Release private signing key and SHA-pinned GitHub Actions remain operator/network tasks.
- Some non-lyrics raw Russian notices still bypass translation tables; i18n script checks `.tr` tables, not every literal sink.
