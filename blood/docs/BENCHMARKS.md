# Benchmarks — raw samples and method

All numbers below are from `scripts/evidence_linux.py bench` on the exact built binary and
same host/environment. Raw data is in the evidence directory at `benchmark-raw.json`.

## Environment (fixed for all samples)

- Host: `Sweden`, Ubuntu 26.04.1 LTS x86_64, Linux `7.0.0-56-generic`, 8 logical CPUs, 31 GiB
  RAM (available ~25 GiB).
- Display: private Xvfb `1280x820x24`, X11, no window manager.
- Renderer: Blood Linux `ui` + verified `wgpu-native v29.0.1.1`, Vulkan forced to Mesa
  **lavapipe software** via `VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json`.
- Audio: ALSA `default` routed to a private PulseAudio 17.0 `module-null-sink` (`blood_test`)
  with an active `parec` monitor reader so the virtual sink consumes real time. No physical
  sound card was required or tested.
- Build: Blood `0.0.26` (`#9278c48e`, store vintage `#33f2e756`), Clang 21.1.8, release build,
  `CARGO_BUILD_JOBS=2`, `BLOOD_JOBS=2`, built as unprivileged `nobody` inside a private
  mount+network namespace.
- Binary measured: 1,653,416 bytes, SHA-256
  `59f245289b5d818b59fc0985f2571ed5f532a7de92b032bc7f7d6185d5c1c23a`.
- Workload: dark Library page, synthetic `fixtures/library.json` (5 tracks, 3 playlists);
  `fixture_playing` = Space starts 4s 440 Hz Tone Alpha and continues auto-advance across the
  synthetic playlist; `fixture_paused` = Space play then Space pause ~0.4s later.
- Method: fresh process per trial. Cold-start wall time = spawn to first mapped X11 window found
  by `xdotool`. RSS/PSS from `/proc/<pid>/status` and `/proc/<pid>/smaps_rollup` every 250 ms over
  5 seconds. CPU = process utime+stime delta / `CLK_TCK` / elapsed, expressed as percent of one
  logical core (can exceed 100% if multiple threads are busy; not observed here).

## Raw samples

### Cold start to mapped window (seconds, 5 fresh processes)

| trial | seconds |
|---:|---:|
| 1 | 0.056 |
| 2 | 0.053 |
| 3 | 0.056 |
| 4 | 0.054 |
| 5 | 0.058 |

min 0.053 · median 0.056 · max 0.058 s.

### Home idle, 5 s per trial (3 fresh processes)

| trial | RSS MiB end | PSS MiB end | CPU % one core |
|---:|---:|---:|---:|
| 1 | 170.09 | 134.69 | 0.000 |
| 2 | 170.51 | 134.84 | 0.000 |
| 3 | 170.50 | 134.66 | 0.000 |

median 170.50 MiB RSS / 134.69 MiB PSS / 0.000% CPU.

### Synthetic fixture playing, 5 s per trial (3 fresh processes)

| trial | RSS MiB end | PSS MiB end | CPU % one core |
|---:|---:|---:|---:|
| 1 | 180.23 | 143.11 | 18.040 |
| 2 | 180.73 | 143.33 | 16.696 |
| 3 | 180.96 | 143.54 | 28.289 |

median 180.73 MiB RSS / 143.33 MiB PSS / 18.04% CPU (range 16.70–28.29%). The CPU cost is
full-window software Vulkan redraw at the 500 ms playback timer plus ALSA/Pulse output in this
VM; it is not a hardware-GPU or macOS measurement.

### Synthetic fixture paused, 5 s per trial (3 fresh processes)

| trial | RSS MiB end | PSS MiB end | CPU % one core |
|---:|---:|---:|---:|
| 1 | 179.13 | 141.79 | 1.358 |
| 2 | 179.92 | 142.56 | 1.745 |
| 3 | 179.83 | 142.51 | 1.546 |

median 179.92 MiB RSS / 142.51 MiB PSS / 1.546% CPU.

## Interpretation and limits

- RSS/PSS is dominated by `libwgpu_native.so` and software-Vulkan memory reservations, not
  catalog/artwork/audio content; the fixture-only payload is tiny (~3.8 MB WAVs, 2.2 KB JSON).
- Cold-start and idle are very small because this is a single native 1.65 MB ELF with no
  Chromium/Electron/network initialization; the playing CPU is higher than the Rust reference's
  published hardware/software numbers because this Blood prototype redraws the full window on a
  llvmpipe software Vulkan path every 500 ms. These are not apples-to-apples GPU measurements.
- **Rust comparison is N/A in this run**: `find /GitHub/YandexMusic ... -name yandexfast` and
  the parity work directory found no existing comparable Rust binary. We did not fabricate a
  comparison or claim any "Nx faster" ratio. The Rust reference's own historical `docs/benchmarks`
  figures were measured on different dates/workloads and are not same-run baselines.
- Binary size (release ELF) is reported separately from package size: binary 1,653,416 bytes;
  packaged `.tar.gz` includes the separate `libwgpu_native.so`, fixtures, docs and licenses
  (exact size/hash in the evidence report and package script output). Do not confuse the linked
  shared library with statically embedded Blood code.
- Energy/power measurement is `UNSUPPORTED` on this VM; no macOS/GPU values are inferred.
