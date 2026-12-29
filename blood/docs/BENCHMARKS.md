# Benchmarks — 0.2.0 baseline same-run vs Rust, plus 0.3.0 spot measurements

> **0.3.0 completion status (owner-directed stop):** the full three-way interleaved
> baseline-0.2.0 vs optimized-0.3.0 vs Rust benchmark and the 15-minute soak were **not
> completed**. Same-sandbox spot profiles (15–25 s, final optimized code + rebuilt stripped
> wgpu lib) measured playback CPU **7.06–7.56%** of one core vs baseline 0.2.0 **12.86–13.35%**
> (per-thread/perf files in `/var/tmp/opencode-owner-parity-20261229-0512/Blood-opt-1555-evidence/perf/`),
> idle/paused 0%, and VmRSS **181.4–182.6 MB** vs **186.4 MB** with the old wgpu lib (same
> binary; baseline 0.2.0 spot profile in a separate run measured ~210.8 MB, so exact RSS
> reduction is not claimed beyond the same-binary lib comparison). These are raw spot
> observations, not medians/p95 of the 5-trial interleaved harness. The section below is the
> **last complete 0.2.0 baseline same-run benchmark** and is preserved for reference; it is
> not a 0.3.0 measurement.

All numbers below are from the **0.2.0 baseline** 2026-12-29 follow-up run of
`scripts/evidence_followup.py bench` on the same host/environment using the final Blood binary
(SHA-256 `f95ac890…eb32`) and the clean Rust reference binary (SHA-256 `736901ea…4297`). Raw
samples are in
`/var/tmp/opencode-owner-parity-20261229-0512/Blood-followup-1100-evidence/benchmark/`:
`raw.json`, `raw.csv`, `summary.json`. No speedup multipliers or cross-environment comparisons
are claimed beyond these raw same-run measurements.

## Environment (identical for both apps)

- Host: `Sweden`, Ubuntu 26.04 x86_64, Linux `7.0.0-56-generic`, 8 logical CPUs, 31 GiB RAM.
- Display: private Xvfb `1600x1000x24`, X11 + openbox + minimal `dummy_compositor.c` advertising
  `_NET_WM_CM_S0`/`_GTK_FRAME_EXTENTS`; app window `1280x800` for all measurements.
- Renderer: Mesa **lavapipe software Vulkan** (`VK_ICD_FILENAMES=lvp_icd.json`) for both apps.
- Audio: private PulseAudio 17.0 null sink `blood_test` with active `parec` monitor reader.
- Fonts: same fontconfig Inter config for both apps.
- Binaries:
  - Blood ELF `1,966,888` bytes, SHA-256
    `f95ac890c14369c529e4ac3b175ee09b4e7be6fa412f29ea5ceea197d5eeeb32`
    (+ bundled `libwgpu_native.so` `9,330,952` bytes).
  - Rust reference ELF `68,425,752` bytes, SHA-256
    `736901ea5b87dbe4dcd2a547cc1ab131b9224f4a578dc447032eb4eb8dca4297`
    (clean commit `3d1bf99a0bf937ef8fe3f4c7909e4a5da4a53c25`).
- Packages:
  - Blood self-contained release tar.gz (binary + wgpu lib + fixtures + Inter fonts + docs +
    licenses) — final archive size/hash after docs freeze is recorded in
    `benchmark/summary.json` and the evidence `REPORT.md` (archive bytes depend on bundled docs).
  - Rust like-for-like release tar.gz (binary + README + LICENSE + third-party notices), same
    caveat; bare ELF sizes/hashes are stable and listed above. The two archives are not
    identical contents (Blood includes runtime lib/fixtures/fonts/docs); bare ELF sizes are also
    reported for a cleaner binary comparison.

## Startup / time-to-visible (5 fresh launches each, seconds)

Method: spawn → first mapped X11 window (`xdotool`) = `startup_to_mapped_window_s`; then
capture-based first non-uniform frame = `time_to_visible_first_frame_s` (includes `import`
capture polling overhead, upper-bound style).

| Metric | App | Median | p95 | Samples |
|---|---|---:|---:|---|
| mapped window | Blood | **0.1975 s** | 0.2238 | 0.2000, 0.1950, 0.1974, 0.1975, 0.2238 |
| mapped window | Rust | 0.3203 s | 0.3496 | 0.3203, 0.3194, 0.3496, 0.3236, 0.3084 |
| first visible frame | Blood | **0.7105 s** | 0.7695 | 0.7002, 0.7105, 0.7058, 0.7470, 0.7695 |
| first visible frame | Rust | 0.7276 s | 0.8024 | 0.7276, 0.7208, 0.7403, 0.7046, 0.8024 |

## Idle / playing / paused (5 trials × 5 s each; `/proc` RSS/PSS, CPU % of one logical core)

Scenario definitions: `home_idle` = fresh launch on Home with no input; `tracks_playing` =
Collection → Tracks → liked hero playback; `tracks_paused` = same then Space pause. CPU is sum
of process-tree utime+stime delta / wall time (can exceed 100% with multiple threads/llvmpipe
workers).

| Scenario | App | RSS median (MiB) | RSS p95 | PSS median (MiB) | PSS p95 | CPU% median | CPU% p95 | Peak RSS / PSS (MiB) |
|---|---|---:|---:|---:|---:|---:|---:|---|
| home_idle | Blood | 176.457 | 176.617 | 138.263 | 138.418 | **0.000** | 0.000 | 176.617 / 138.418 |
| home_idle | Rust | 254.695 | 255.355 | 226.154 | 226.663 | 172.488 | 186.768 | 255.355 / 226.679 |
| tracks_playing | Blood | 186.789 | 187.070 | 143.856 | 144.051 | 14.629 | 15.713 | 187.070 / 144.051 |
| tracks_playing | Rust | 275.195 | 276.324 | 244.989 | 246.148 | 6.688 | 8.252 | 276.324 / 246.148 |
| tracks_paused | Blood | 186.766 | 186.891 | 143.786 | 143.945 | **0.000** | 0.000 | 186.891 / 143.945 |
| tracks_paused | Rust | 274.879 | 275.559 | 244.682 | 245.270 | 1.939 | 2.285 | 275.559 / 245.270 |

CPU sample lists: Blood playing `[14.484, 15.593, 14.182, 15.713, 14.629]`, Rust playing
`[6.683, 6.688, 6.365, 7.191, 8.252]`; Blood paused all 0.0; Rust paused
`[2.108, 1.939, 1.939, 1.767, 2.285]`; Blood idle all 0.0; Rust idle
`[171.519, 183.009, 186.768, 172.488, 171.774]`.

Notes:
- Blood's `home_idle` is static (no animation timer) so CPU is 0; Rust's Home contains a
  continuously animating SVG aura, which under software llvmpipe costs ~1.72 cores continually
  — a real observed state difference, not a fair "static idle" parity comparison.
- Blood playing CPU dropped from the pre-optimization baseline (~28% total core) to **14.629%**
  median (p95 15.713) by invalidating progress UI at 1 Hz instead of 2 Hz and removing redundant
  full-frame clears/fills. It is still **higher than Rust's 6.688%** (p95 8.252): under lavapipe
  each full-window software-Vulkan rasterization still costs ~12% of one core; this residual
  regression is documented honestly and was not hidden by lowering resolution/quality or
  disabling features. Idle/paused stay ~0%, RSS/PSS is consistently lower than Rust.

## Profile-driven playback optimization (before / after, wins and regressions)

Per-thread `/proc` profiles + voluntary context switches + strace aggregates are saved in
evidence `perf/profile-baseline-55cb.json`, `profile-opt1.json`, `profile-opt2.json` (baseline
28% figures are from the pre-optimization 500ms-tick/55cb binary copied to
`/var/tmp/opencode-blood-work/baseline-followup/`).

| Measurement (1280×800 playback on lavapipe) | Baseline 55cb | Opt1 (progress 1 Hz) | Final opt2 (+ removed redundant clears) |
|---|---:|---:|---:|
| Playing CPU %, 4 s profile window (total core) | 28.25 | 25.50 | **14.75** (final bench median 14.63) |
| Playing CPU %, 15 s profile window (total core) | — | 27.05 | **13.33** |
| Voluntary context switches / s | ~20.3 (81/4 s) | ~20.1 (302/15 s) | **10.0** (150/15 s) |
| Playing RSS (kB) | 190,820 | 191,324 | **191,108** (191,072 → 191,108 over 15 s, +36 kB) |
| Home idle / paused CPU % | 0 / 0 | 0 / 0 | **0 / 0** |
| Idle voluntary ctx delta (3 s) | 7 | — | 7 |

Wins:
- **Playback CPU roughly halved** (4 s 28.25% → 14.75% profile / 14.63% final median; 15 s
  13.33%) on the same software renderer, by reducing actual invalidation/redraw frequency and
  removing redundant clears/background quads instead of lowering resolution or disabling UI
  features.
- Per-thread profile showed 8 `llvmpipe-*` threads dominating (≈26–28% total core, ~3.25% each
  at 2 Hz; ~1.5% each at 1 Hz); main/audio/UI threads stayed under ~1.5% and no crypto/network
  threads existed. Voluntary context switches halved and RSS stayed flat over the 15 s run
  (no leak observed). Paused/idle remain 0% with no periodic timer.
- Profile/repro artifacts: `perf/profile-*.json`, final `benchmark/raw.json`, `raw.csv`.

Regressions / tradeoffs (explicit):
- Displayed playback progress redraws at **1 Hz instead of 2 Hz** (500ms→1000ms tick) and
  end/error poll granularity is 1 s instead of 500ms; all button/keyboard input still redraws
  immediately, and same-run screenshot parity metrics were re-captured with the final binary.
- **Visual regression caught and fixed**: an intermediate style change stripped explicit
  `bg: clear()` from `ui.Style` definitions; because Blood defaults interactive/field styles to
  a theme fill, light-theme fields/icon buttons rendered dark (MAE jumped to ~8.99). Restoring
  explicit transparent backgrounds fixed the visuals (final mean MAE 8.402) while retaining the
  1 Hz invalidation optimization; final evidence was recaptured with that fixed binary.
- Blood playing CPU remains above Rust on lavapipe (~14.6% vs ~6.7% median) because a 1 Hz full
  window frame is still expensive in software Vulkan; a further reduction would require partial
  damage-region redraw or GPU hardware, neither of which is claimed here.

## Search responsiveness (5 warm trials per app, ms after typing dispatch)

Method: 1280×800 Search page; harness clears query, waits until previous settled result crop is
gone, re-types `tone` (550ms debounce active for both; Rust results supplied by loopback synthetic
metadata server with N results; Blood uses local N-track JSON fixture with paginated rendering),
and stops at first capture matching the settled result crop. Includes 550ms debounce + X11
`import` capture overhead; excludes typing duration; capture cap 12000ms (no trial hit the cap
in this run). Raw sample lists are in `benchmark/raw.json`.

| Dataset | App | Median (ms) | p95 (ms) | Samples (ms) |
|---|---|---:|---:|---|
| 100 | Blood | 787.90 | 863.02 | 863.02, 787.90, 771.13, 739.56, 828.86 |
| 100 | Rust | 905.36 | 926.92 | 905.36, 759.60, 802.23, 919.48, 926.92 |
| 1,000 | Blood | 782.17 | 813.01 | 760.27, 769.92, 782.17, 813.01, 791.94 |
| 1,000 | Rust | 1078.35 | 1097.13 | 1078.35, 1097.13, 1090.81, 1009.78, 1071.19 |
| 10,000 | Blood | 739.79 | 782.88 | 782.88, 732.39, 778.26, 739.79, 735.12 |
| 10,000 | Rust | 7472.61 | 7919.94 | 170.05, 7919.94, 7519.18, 7132.12, 7472.61 |

Notes: Run-to-run variance exists for Rust: at 10k four samples took 7.1–7.9 s and one sample
170ms (likely a fast/cached frame match); Blood stays ~740–788ms across 100/1k/10k because
lists paginate 60 rows; these are raw observations on software rendering, no universal speedup
ratio claimed.

## Scroll responsiveness (5 wheel-down samples on Library Tracks, ms to first changed pixel)

Method: 1280×800 Library Tracks; wheel-down at content area; timer from input to first captured
window pixel change; includes X11 import capture overhead (~240ms baseline across both apps), so
absolute numbers are capture-bound upper bounds rather than pure frame latency.

| Dataset | App | Median (ms) | p95 (ms) | Samples (ms) |
|---|---|---:|---:|---|
| 100 | Blood | 246.19 | 264.94 | 240.24, 246.19, 245.04, 255.43, 264.94 |
| 100 | Rust | 251.52 | 263.10 | 251.52, 263.10, 248.06, 262.56, 244.09 |
| 1,000 | Blood | 263.88 | 284.36 | 239.83, 245.39, 263.88, 284.36, 275.17 |
| 1,000 | Rust | 255.49 | 275.53 | 255.49, 248.45, 254.70, 267.70, 275.53 |
| 10,000 | Blood | 242.76 | 267.08 | 237.76, 267.08, 260.31, 242.75, 242.76 |
| 10,000 | Rust | **BLOCKED** | — | Rust `fixture_track_limit` is clamped to 1000 in `src/app.rs`; 10k local library cannot be configured |

## Binary / package size

| Artifact | Bytes | MiB | SHA-256 |
|---|---:|---:|---|
| Blood release ELF | 1,966,888 | 1.88 | `f95ac890c14369c529e4ac3b175ee09b4e7be6fa412f29ea5ceea197d5eeeb32` |
| Blood bundled `libwgpu_native.so` | 9,330,952 | 8.90 | (toolchain wgpu v29.0.1.1) |
| Blood ELF + bundled wgpu lib | 11,297,840 | 10.77 | — |
| Blood self-contained release tar.gz | recorded in `benchmark/summary.json` / evidence `REPORT.md` | | final archive hash in summary/REPORT |
| Rust reference ELF | 68,425,752 | 65.26 | `736901ea5b87dbe4dcd2a547cc1ab131b9224f4a578dc447032eb4eb8dca4297` |
| Rust like-for-like release tar.gz | 26,202,912 | 24.99 | `98ddc3b49fbe3802cd02facb40f8f846c0bc42e7a7af11945b0b1159e0000d5d` |

Caveats: gzip/tar amounts differ in contents (see above); both binaries link different UI stacks
(Blood statically links Blood runtime/decoder, Rust statically links GPUI/app crate). No ratio is
claimed as universal; report raw bytes/hashes. Physical hardware audio/GPU/macOS are not part of
these measurements.
