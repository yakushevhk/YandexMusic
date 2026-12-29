# Benchmarks — corrected final pass

Measured on 2026-12-29 in this repository. Raw machine-readable data:

- `docs/evidence/live-parity-20261229/after/benchmark-final/benchmark/summary.json`
- `docs/evidence/live-parity-20261229/after/benchmark-final/benchmark/raw.csv`
- `docs/evidence/live-parity-20261229/after/benchmark-final/benchmark/raw.json`
- `docs/evidence/live-parity-20261229/after/benchmark-final/benchmark/environment.json`
- `docs/evidence/live-parity-20261229/after/benchmark-final/benchmark/playback-thread-profile.json`

Do not use the older subset numbers as final results. `after/benchmark-superseded-schema2/` is preserved only as harness-debugging evidence: it accidentally fed schema-2 fixtures to the exact schema-1 baseline, so the baseline rendered its empty-fixture fallback. It also matched suggestions rather than debounced result content. Both defects were corrected before the final pass above.

## Harness

- Same Xvfb display, openbox, Mesa lavapipe software Vulkan, PulseAudio null sink, and synthetic non-musical fixture.
- 5 interleaved trials for startup/usage/search/scroll; 30 samples total for repeated page navigation.
- Input-to-visible latencies are conservative upper bounds: xdotool typing/key delivery and ImageMagick capture time are included.
- Exact baseline binary: 1,467,848 bytes, sha256 `dc05028ee0fc53d2e8842c5a48f3bfb08e1aea1c5d99d777ebef269f6aaa4f02`; it correctly requires fixture schema 1.
- Final binary: 1,653,496 bytes, sha256 `f0d600b2f7145a1666a9fe33930050ded66b63e6c15fa7b45d4396223e7ea0d6`; it accepts schema 2 and includes the added interaction/persistence/security features plus the paint-only rounded-corner repair.
- Final wgpu-native library: 7,675,712 bytes, sha256 `547f4f8b7b050f53b01519688992a8ab32bedcc69cee86990b196e3fabb6419b`; original unmodified release library: 9,330,952 bytes.
- Rust release v1.0.3 binary: 68,985,456 bytes, sha256 `3fc66d92452528e7acc6c2934e078e0b61c6be1cbcfdbcf64bb386f0f2bb0cda`; release-like tar.gz: 26,384,654 bytes.

## Binary/package size

Note: the `opt_package_tar_gz` value embedded inside `benchmark-final/benchmark/summary.json` was the pre-docs-freeze archive available when the runtime benchmark started. It is superseded for packaging by the final archive below; runtime measurements do not depend on the archive bytes.

| Artifact | Bytes | Note |
|---|---:|---|
| exact Blood baseline ELF | 1,467,848 | schema-1 exact 0.3.0 baseline |
| final Blood ELF | 1,653,496 | +185,648 bytes for added features/tests-facing behavior |
| original wgpu-native release `.so` | 9,330,952 | unmodified v29.0.1.1 |
| rebuilt/stripped MemoryUsage-hint `.so` | 7,675,712 | −1,655,240 bytes vs original release artifact |
| Rust release v1.0.3 ELF | 68,985,456 | reference only; not built or modified in this task |
| final tar.gz | recorded externally | exact bytes/sha256 in `after/package-final/SIZES.txt`; extracted-stage size also external; clean-extract launch PASS |

## Startup and repeated navigation

| Metric | Baseline median | Final median | Delta |
|---|---:|---:|---:|
| startup to mapped window | 0.1604 s | 0.1478 s | −7.9% |
| startup to visible first frame | 0.6706 s | 0.6419 s | −4.3% |
| repeated page navigation input-to-visible | 179.4 ms | 154.8 ms | −13.7% |
| repeated page navigation p95 | 582.9 ms | 558.6 ms | −4.2% |

Input-to-visible values include input delivery and screenshot capture, so they are conservative upper bounds rather than pure frame times.

## Memory, CPU, threads and wakeups

Median end-of-window values over 5 s per trial:

| State | Metric | Baseline | Final | Delta |
|---|---|---:|---:|---:|
| home idle | RSS | 140.215 MiB | 136.340 MiB | −3.875 MiB |
| home idle | PSS | 89.216 MiB | 85.457 MiB | −3.759 MiB |
| home idle | CPU | 0.0% | 0.0% | 0 |
| home idle | threads | 36 | 36 | 0 |
| home idle | voluntary context switches/s | 4.959 | 4.985 | noise |
| tracks playing | RSS | 149.465 MiB | 148.023 MiB | −1.442 MiB |
| tracks playing | PSS | 94.676 MiB | 93.179 MiB | −1.497 MiB |
| tracks playing | CPU | 24.646% | 26.018% | +1.372 points |
| tracks playing | threads | 38 | 38 | 0 |
| tracks playing | voluntary context switches/s | 16.110 | 16.373 | noise |
| tracks paused | RSS | 149.434 MiB | 147.957 MiB | −1.477 MiB |
| tracks paused | PSS | 94.610 MiB | 93.221 MiB | −1.389 MiB |
| tracks paused | CPU | 0.0% | 0.0% | 0 |
| tracks paused | threads | 38 | 38 | 0 |
| tracks paused | voluntary context switches/s | 7.495 | 7.485 | noise |

CPU is percent of one logical core summed across threads. RSS/PSS are dominated by lavapipe/wgpu/font/render infrastructure in this software-only environment; binary size is far smaller than resident memory.

### Playing-CPU investigation

A manual thread profile (`playback-thread-profile.json`) shows almost all playing CPU in eight `llvmpipe-*` rasterizer threads. Pulse/audio threads are near zero, and paused CPU is zero. The once-per-second visible elapsed-time frame causes a full software Vulkan frame; there is no partial-frame/swapchain-damage path exposed by the current Linux ui/wgpu host. Therefore ~24–26% playing CPU is a software-rasterizer floor in this harness, not an audio decode/write spin. The final build's small median increase is reported honestly; tiny paint-only corner backing cannot explain it architecturally, and five samples are not enough to isolate it from scheduler/rasterizer noise.

## 15-minute playback soak

Raw samples: `docs/evidence/live-parity-20261229/after/soak-final/perf/soak-15min.csv`; corrected summary: `soak-15min-corrected.json`.

The process stayed alive for all 60 samples (about 15.8 minutes), threads stayed 38 → 38, end audio remained audible at 523.21 Hz RMS 0.062912, median CPU was 29.512% of one core and p95 was 37.134%. Raw RSS stepped from 153.406 to 162.383 MiB during the first playback of the seven unique 45 s synthetic tracks, then plateaued. The corrected leak criterion therefore starts after the first full rotation: post-warmup RSS slope −0.0007 MiB/min, delta −0.008 MiB and span 0.063 MiB over 40 samples. This is evidence of first-use allocator/decoder warm-up, not a continuing leak; raw samples are preserved unchanged.

## Search input-to-visible latency (ms)

The corrected harness waits through the real 550 ms debounce and requires actual result content, not the instant suggestion popup.

| Tracks | Baseline median | Baseline p95 | Final median | Final p95 | Median delta |
|---:|---:|---:|---:|---:|---:|
| 100 | 736.8 | 815.5 | 715.6 | 905.7 | −21.2 ms |
| 1,000 | 742.4 | 759.8 | 689.9 | 709.7 | −52.6 ms |
| 10,000 | 686.2 | 720.1 | 704.5 | 788.4 | +18.3 ms |

Results are mixed at 10k and should be read as measured run results, not universal hardware-independent constants. The final build renders richer rows/suggestions and more persisted state than the exact baseline.

## Scroll input-to-visible latency (ms)

| Tracks | Baseline median | Baseline p95 | Final median | Final p95 | Median delta |
|---:|---:|---:|---:|---:|---:|
| 100 | 210.8 | 224.5 | 201.8 | 221.2 | −9.1 ms |
| 1,000 | 216.7 | 348.1 | 219.8 | 243.0 | +3.1 ms |
| 10,000 | 219.0 | 231.5 | 205.8 | 335.4 | −13.2 ms |

Scroll uses bounded pagination/result caps rather than viewport-recycling virtualization, so these numbers do not prove asymptotic unlimited-list behavior. They are the measured behavior of the shipped interaction model.

## Rust comparison status

Fresh Rust runtime comparison is **BLOCKED**, not zero and not a pass. The release v1.0.3 process maps an X11 window in the same harness but renders a uniform blank/transparent frame. Exact unmodified Rust main also does not compile with the free toolchains tested (evidence under `docs/evidence/live-parity-20261229/reference/`). The benchmark therefore reports Rust static artifact sizes only and never converts the blank window into CPU/startup/visual parity numbers.

## Optimization verdict

Measured final-vs-exact-baseline improvements without deleting features:

- idle RSS −3.875 MiB and idle PSS −3.759 MiB;
- startup-to-mapped median −12.6 ms and startup-to-visible median −28.7 ms;
- navigation median −24.7 ms and p95 −24.3 ms;
- search median improved at 100/1k and regressed at 10k; scroll median improved at 100/10k and was essentially flat at 1k;
- final binary grew by 185.6 KiB because substantial features were added; stripped wgpu-native is still 1.66 MiB smaller than the original release runtime.

No claim is made that the playing software-rendering CPU is near Rust in this harness: Rust runtime measurement is blocked, and Blood’s measured playing CPU is dominated by lavapipe full-frame rasterization.
