# Benchmarks — corrected final pass

Measured on 2026-12-29 in this repository. Raw machine-readable data:

- `docs/evidence/live-parity-20261229/after/benchmark-final/benchmark/summary.json`
- `docs/evidence/live-parity-20261229/after/benchmark-final/benchmark/raw.csv`
- `docs/evidence/live-parity-20261229/after/benchmark-final/benchmark/raw.json`
- `docs/evidence/live-parity-20261229/after/benchmark-final/benchmark/environment.json`
- `docs/evidence/live-parity-20261229/after/benchmark-final/benchmark/playback-thread-profile.json`
- next-stage raw/summary: `docs/evidence/live-parity-20261229/after/targeted-next/final/targeted-benchmark/targeted-raw.json`, `targeted-raw.csv`, `targeted-summary.json`

Do not use the older subset numbers as final results. `after/benchmark-superseded-schema2/` is preserved only as harness-debugging evidence: it accidentally fed schema-2 fixtures to the exact schema-1 baseline, so the baseline rendered its empty-fixture fallback. It also matched suggestions rather than debounced result content. Both defects were corrected before the final pass above.

## Harness

- Same Xvfb display, openbox, Mesa lavapipe software Vulkan, PulseAudio null sink, and synthetic non-musical fixture.
- 5 interleaved trials for startup/usage/search/scroll; 30 samples total for repeated page navigation.
- Input-to-visible latencies are conservative upper bounds: xdotool typing/key delivery and ImageMagick capture time are included.
- Exact baseline binary: 1,467,848 bytes, sha256 `dc05028ee0fc53d2e8842c5a48f3bfb08e1aea1c5d99d777ebef269f6aaa4f02`; it correctly requires fixture schema 1.
- Checkpoint binary: 1,653,496 bytes, sha256 `f0d600b2f7145a1666a9fe33930050ded66b63e6c15fa7b45d4396223e7ea0d6`; it accepts schema 2 and includes the first interaction/persistence/security feature pass plus the paint-only rounded-corner repair.
- Virtualization-round final binary: 1,678,248 bytes, sha256 `74ba217226f02a4c03174997afc83a513782df85fa7fdd10f7367b2d55cd0ddd` (vlist6, wheel-scale calibration; the full 220-row physical audit ran on bitwise-similar vlist5 `6b5e038f…` differing only in the wheel-speed constant and track-header padding); it adds true `ui.VList` virtual scrolling for library Tracks and search results, incremental exact-order search scanning, and keyboard row selection. Previous next-stage binary: 1,667,208 bytes, sha256 `178d541f443d335027a6eb28aafd5d5e4b0abd899e15b266aef99e38763de9d1`; it added cached bounded Unicode search indexing, bounded sixty-row paging, coalesced atomic persistence, the accessible volume slider, bounded deferred next-track preloading for strict gapless automatic transitions at 1.0× speed, and bounded back/forward navigation with pagination/tab/filter/sort/detail-state restoration, global Alt+Left/Alt+Right navigation, bounded text-input state, and repeat-one-correct manual skip semantics (automatic advancement still honors repeat-one; explicit user skips always advance).
- Final wgpu-native library: 7,675,712 bytes, sha256 `547f4f8b7b050f53b01519688992a8ab32bedcc69cee86990b196e3fabb6419b`; original unmodified release library: 9,330,952 bytes.
- Rust release v1.0.3 binary: 68,985,456 bytes, sha256 `3fc66d92452528e7acc6c2934e078e0b61c6be1cbcfdbcf64bb386f0f2bb0cda`; release-like tar.gz: 26,384,654 bytes.

## Binary/package size

Note: the `opt_package_tar_gz` value embedded inside `benchmark-final/benchmark/summary.json` was the pre-docs-freeze archive available when the runtime benchmark started. It is superseded for packaging by the final archive below; runtime measurements do not depend on the archive bytes.

| Artifact | Bytes | Note |
|---|---:|---|
| exact Blood baseline ELF | 1,467,848 | schema-1 exact 0.3.0 baseline |
| checkpoint Blood ELF | 1,653,496 | +185,648 bytes vs exact baseline for added features/tests-facing behavior |
| next-stage final Blood ELF | 1,667,208 | +199,360 bytes vs exact baseline; +13,712 bytes vs checkpoint |
| original wgpu-native release `.so` | 9,330,952 | unmodified v29.0.1.1 |
| rebuilt/stripped MemoryUsage-hint `.so` | 7,675,712 | −1,655,240 bytes vs original release artifact |
| Rust release v1.0.3 ELF | 68,985,456 | reference only; not built or modified in this task |
| final tar.gz | 4,209,564 | sha256 `24c1712aa1caf26bcb12a6570854a56fa0c59e61466db8f6f859c256e9031c88`; exact bytes/sha256 in `after/targeted-next/final/package/`; extracted stage 17,136,988 bytes including wgpu runtime, fonts and resources; clean-extract launch PASS |

## Startup and repeated navigation

The exact-baseline tables below compare exact baseline with checkpoint `f0d600…` (the pre-next-stage feature checkpoint). They are intentionally not relabeled as measurements of the newest `178d54…` binary; the checkpoint-to-newest deltas are measured separately in the targeted section.

| Metric | Baseline median | Checkpoint median | Delta |
|---|---:|---:|---:|
| startup to mapped window | 0.1604 s | 0.1478 s | −7.9% |
| startup to visible first frame | 0.6706 s | 0.6419 s | −4.3% |
| repeated page navigation input-to-visible | 179.4 ms | 154.8 ms | −13.7% |
| repeated page navigation p95 | 582.9 ms | 558.6 ms | −4.2% |

Input-to-visible values include input delivery and screenshot capture, so they are conservative upper bounds rather than pure frame times.

## Memory, CPU, threads and wakeups

Median end-of-window values over 5 s per trial:

| State | Metric | Baseline | Checkpoint | Delta |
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

A manual thread profile (`playback-thread-profile.json`) shows almost all playing CPU in eight `llvmpipe-*` rasterizer threads. Pulse/audio threads are near zero, and paused CPU is zero. The once-per-second visible elapsed-time frame causes a full software Vulkan frame; there is no partial-frame/swapchain-damage path exposed by the current Linux ui/wgpu host. Therefore ~24–26% playing CPU is a software-rasterizer floor in this harness, not an audio decode/write spin. The checkpoint build's small median increase is reported honestly; tiny paint-only corner backing cannot explain it architecturally, and five samples are not enough to isolate it from scheduler/rasterizer noise.

## 15-minute playback soak

Raw final samples: `docs/evidence/live-parity-20261229/after/targeted-next/final/soak/perf/soak-15min.csv`; summary: `soak-15min.json` in the same directory. This is the exact `178d54…` final binary, not the earlier checkpoint soak.

The process stayed alive for all 60 samples (952.9 s elapsed because each 15 s measurement window includes sampling overhead), threads stayed 38 → 38, end audio remained audible at 523.88 Hz RMS 0.067925, median CPU was 31.018% of one core and p95 was 37.314%. Raw RSS stepped from 153.141 to 162.973 MiB during the first playback of the seven unique 45 s synthetic tracks, then plateaued. The corrected leak criterion starts after the first full rotation: post-warmup RSS slope 0.0856 MiB/min and total delta 0.664 MiB across the final 40 samples. This is evidence of first-use allocator/decoder warm-up, not a continuing leak; raw samples are preserved unchanged.

## Search input-to-visible latency (ms)

The corrected harness waits through the real 550 ms debounce and requires actual result content, not the instant suggestion popup.

| Tracks | Baseline median | Baseline p95 | Final median | Final p95 | Median delta |
|---:|---:|---:|---:|---:|---:|
| 100 | 736.8 | 815.5 | 715.6 | 905.7 | −21.2 ms |
| 1,000 | 742.4 | 759.8 | 689.9 | 709.7 | −52.6 ms |
| 10,000 | 686.2 | 720.1 | 704.5 | 788.4 | +18.3 ms |

Results are mixed at 10k and should be read as measured run results, not universal hardware-independent constants. The checkpoint build renders richer rows/suggestions and more persisted state than the exact baseline.

## Scroll input-to-visible latency (ms)

| Tracks | Baseline median | Baseline p95 | Final median | Final p95 | Median delta |
|---:|---:|---:|---:|---:|---:|
| 100 | 210.8 | 224.5 | 201.8 | 221.2 | −9.1 ms |
| 1,000 | 216.7 | 348.1 | 219.8 | 243.0 | +3.1 ms |
| 10,000 | 219.0 | 231.5 | 205.8 | 335.4 | −13.2 ms |

Scroll uses bounded pagination/result caps rather than viewport-recycling virtualization, so these numbers do not prove asymptotic unlimited-list behavior. They are the measured behavior of the shipped interaction model.

## Next-stage checkpoint-vs-latest targeted pass

Raw data and scripts are committed under `docs/evidence/live-parity-20261229/after/targeted-next/`. This pass compares checkpoint `f0d600…` with final `178d54…` on the pinned harness; it does not mix them with the older exact-baseline table above. Exact-result assertions failed zero times at 100/1k/10k/50k tracks, and the stale-response check types `needle`, replaces it with `zzzzzz` before the 550 ms debounce, then verifies that no stale needle row appears.

### Exact committed search latency and memory

Committed values include xdotool typing, the real 550 ms debounce, rendering, and conservative screenshot capture. “Exact one” is a structural crop assertion: exactly one result row is visible; it is not a regex or suggestion match. Final exact assertions failed zero times at every size, and both stale-response cancellation checks passed.

| Tracks | Checkpoint median | Checkpoint p95 | Final median | Final p95 | Final RSS median after results |
|---:|---:|---:|---:|---:|---:|
| 100 | 746.3 ms | 981.2 ms | 681.0 ms | 734.4 ms | 136.726 MiB |
| 1,000 | 720.6 ms | 775.6 ms | 754.9 ms | 804.2 ms | 140.804 MiB |
| 10,000 | 697.1 ms | 756.0 ms | 743.0 ms | 867.0 ms | 143.285 MiB |
| 50,000 | 759.6 ms | 783.5 ms | 752.8 ms | 823.7 ms | 154.381 MiB |

Instant suggestions remain much faster than committed results (medians roughly 145–170 ms) because they are intentionally not debounced. The normalized per-track index removes repeated haystack construction and the committed phase can reuse an exact-query suggestion scan, but it costs memory: final 50k RSS is 4.928 MiB above checkpoint after results. Input latency remains dominated by full software-frame rasterization, so scan savings do not translate into a uniform wall-clock win; final median is better at 100/50k and worse at 1k/10k in this exact-hash run; all four p95 windows overlap heavily because the fixed 550 ms debounce dominates.

### Isolated 50k search CPU

`search-cpu/search-cpu-50k-summary.json` waits for the app to become idle before dispatch, so startup parse/index work is not counted. Across six interleaved trials on the exact final hash, app-process-tree CPU from query dispatch to exact visible result was 4,655 ms median (p95 4,860 ms) for checkpoint and 5,415 ms median (p95 5,630 ms) for final; wall time was 1,077.7 ms median (p95 1,198.4 ms) versus 1,110.8 ms median (p95 1,165.0 ms) and exact-result assertions failed zero times. This is a mixed result, not a hidden win: wall latency is essentially flat (within noise), CPU increased, and RSS delta during the measured search rose only from 0.035 to 0.043 MiB. Several typed characters each produce full-window lavapipe frames, so rasterization dwarfs metadata scanning. The bounded cache removes unbounded match-index allocations (retaining at most the 100 visible rows while preserving the exact total count), but it cannot remove the dominant full-frame input cost. No selective repaint/swapchain-damage path is exposed by the upstream Linux ui/wgpu host, so this is documented as a toolkit boundary rather than hidden.

### Broad 50k search-cache memory check

`broad-search-cache/broad-cache-50k-summary.json` uses the broad query `tone`, matching almost all 50k rows rather than the rare exact `needle` query. After committed results settle, checkpoint RSS/PSS medians are 157.701/106.183 MiB and final are 162.266/110.851 MiB; settled CPU median is 0% and threads remain 36 in both. The final +4.565 MiB RSS cost is reported honestly. It is bounded infrastructure/normalized-index plus visible-row/glyph-cache cost, not an unbounded 50k match-index vector: the implementation retains at most 100 visible row indices while `search_result_total` preserves the exact count.

### Virtualization round (vlist exact hash `6b5e038f…`, 1,678,232 bytes)

This round replaces bounded pagination with true continuous virtual scrolling through the
supported native `ui.VList` viewport API for the library Tracks tab and search results: only the
realized window of rows is materialized at any library size, the anchor is stable across
filter/like-count rebuilds and window resizes, wheel input feeds discrete X11 deltas back into the
list, and Ctrl+Up/Down/PageUp/PageDown/Home/End plus Shift+Enter drive a persistent selected row.
Queue/artist/album rows remain bounded non-virtualized lists (documented honestly in
`PARITY_MATRIX.md`). Evidence lives under
`docs/evidence/live-parity-20261229/after/vlist5-20261230/`.

**50k large-list, six interleaved trials vs checkpoint `f0d600…`** (`largelist-50k-v5` raw JSON):
opening Tracks 253.5 ms median vs 258.5 ms; scroll input-to-visible 222.2 ms vs 201.6 ms (p95
windows overlap heavily across both; scrolling a virtualized 50k-row list stays in the same
software-rasterization cost envelope as scrolling one bounded page); end RSS 164.6 vs 159.1 MiB,
threads 36 in both, CPU 0% when settled. Unlike the paginated build, scrolling is now continuous
through all 50k rows with no page boundaries, and the realized row count stays bounded (verified
under 40 rows in unit invariants at 1k/10k/50k).

**Isolated 50k search CPU, six interleaved trials** (`searchcpu-v5` raw JSON): checkpoint CPU
4,405 ms median (p95 4,630) / wall 1,127.8 ms median; vlist CPU 5,020 ms median / wall 1,094.0 ms
median. Exact-result assertions failed zero times; result order and counts are unit-verified
identical between full and incremental scans. The CPU overhead is not metadata scanning: per-thread
profiling in the previous round showed the main-thread app time drop (200 ms to 60 ms per input
burst) while llvmpipe software-rasterization threads absorb the difference, because a faster main
thread commits more full-window frames inside the measurement window. On GPU hardware these frames
do not cost CPU; no selective-repaint/damage path is exposed by the upstream Linux ui/wgpu host, so
this is documented as a software-renderer artifact of the CI host rather than hidden. RSS delta
during search is identical (0.035 MiB in both).

### 50k large-library pagination (superseded by virtualization round above)

`large-list/large-list-50k-summary.json` uses a valid schema-2 50k fixture and six interleaved trials. Opening the bounded Tracks tab was 252.8 ms median (p95 271.1 ms) for checkpoint and 259.2 ms median (p95 267.6 ms) for final; scroll input-to-visible was 240.1 ms (p95 300.5 ms) and 212.4 ms (p95 293.1 ms) respectively. End RSS was 158.987 vs 163.770 MiB, PSS 105.925 vs 110.690 MiB, CPU 0% when settled, and threads 36 in both. This demonstrates the intended behavior of bounded sixty-row pages; it is not viewport-recycling virtualization and does not prove asymptotic unlimited-list behavior.

### Persistence write amplification

`persistence-writes/persistence-writes.json` polls inode+mtime every 8 ms. Rapid identical Up/Down volume key bursts caused 26 atomic `state.json` write events in checkpoint and 3 coalesced write events in final on the exact final hash — an 8.7× write-amplification reduction. A physical volume-slider drag caused 2 writes in final (one initial/coalesced write and one final value generation). Final writes remain atomic and the shutdown path flushes dirty state once.

### Repeated navigation/theme/resize traces

`ui-repeated-ops/ui-repeated-ops-summary.json` captures process-tree CPU/RSS/PSS/threads at 100 ms intervals during repeated physical xdotool operations; these are noisy 3 s single traces, not interleaved medians. On the exact final hash, navigation instantaneous one-core CPU was 215% median/270% p95 in checkpoint versus 210%/240% in final — parity within noise; theme switching moved from 0% median/240% p95 to 155%/390% and resize from 210% median/440% p95 to 5%/670%. Resize RSS growth over the 3 s trace was +15.656 MiB checkpoint versus +18.161 MiB final. The honest reading is that these noisy single traces show no consistent navigation regression, theme switching costs more instantaneous rasterization in the richer final paint, and resize memory growth is slightly higher but bounded; threads stayed 36 in every mode and there is no evidence of unbounded memory growth.

### Synthetic-write network isolation

`no-network-writes/no-network-writes.json` uses `strace -ff -e trace=network` around representative synthetic writes (theme, volume/mute, like/dislike/queue keys). Final `178d54…` created `state.json` while producing zero `AF_INET`/`AF_INET6` syscall lines; expected AF_UNIX use for X11/PulseAudio is present. This passed on the exact final hash.

### Gapless synthetic queue transition and thread lifetime

`gapless-transition/gapless-transition.json` starts the first 45 s non-musical 440 Hz tone, physically presses Right twice (+30 s), and records 17 s of the PulseAudio null-sink monitor across the automatic transition. Final binary `178d54…` passes the strict check: early median 440 Hz, late median 524 Hz (expected 523 Hz fixture tone), transition at 14.5 s, no run of 10 ms RMS windows below threshold longer than 20 ms (measured maximum 0 ms), and threads 38 → 38 across the transition. This is real bounded double-buffered PCM handoff, not a UI claim: the Linux bridge swaps one preloaded successor buffer without closing/draining ALSA or spawning a per-track worker. The preload is deferred until fifteen seconds before the boundary to avoid carrying the second decoded buffer through the whole track. Non-1.0× speed-shifted playback remains the documented end/restart fallback.

### Startup and process-tree traces at 50k

Startup medians on the 1k-fixture startup workload were parity within noise: mapped 0.1423 vs 0.1483 s, first visible 0.6045 vs 0.6031 s, input-responsive 1.1803 vs 1.1905 s (checkpoint vs final, six interleaved trials each). Ten-hertz 50k-fixture process-tree traces show idle CPU 0%, 36 idle threads, 38 playing threads, and flat RSS over each 3 s trace. Instantaneous playing p95 spikes were 160.000% checkpoint and 230.000% final because the once-per-second elapsed-time frame is rasterized by multiple llvmpipe threads; median instantaneous CPU is 0 between those one-second frames. Playing RSS was 159.133 MiB checkpoint versus 163.246 MiB final; the increase is reported honestly and includes added bounded navigation/input state plus feature/runtime state rather than the deferred preload, which is absent during the early playback trace.

## Rust comparison status

Fresh Rust runtime comparison is **BLOCKED**, not zero and not a pass. The release v1.0.3 process maps an X11 window in the same harness but renders a uniform blank/transparent frame. Exact unmodified Rust main also does not compile with the free toolchains tested (evidence under `docs/evidence/live-parity-20261229/reference/`). The benchmark therefore reports Rust static artifact sizes only and never converts the blank window into CPU/startup/visual parity numbers.

## Optimization verdict

Measured final-vs-exact-baseline improvements without deleting features:

- idle RSS −3.875 MiB and idle PSS −3.759 MiB;
- startup-to-mapped median −12.6 ms and startup-to-visible median −28.7 ms;
- navigation median −24.7 ms and p95 −24.3 ms;
- search median improved at 100/1k and regressed at 10k; scroll median improved at 100/10k and was essentially flat at 1k;
- next-stage final binary grew by 194.5 KiB over exact baseline because substantial features were added; stripped wgpu-native is still 1.66 MiB smaller than the original release runtime.

No claim is made that the playing software-rendering CPU is near Rust in this harness: Rust runtime measurement is blocked, and Blood’s measured playing CPU is dominated by lavapipe full-frame rasterization.

## 2026-12-30 DSP/crossfade round (app 36a3aba+)

DSP pipeline cost is unit-benchmarked in `tests/dsp_tests.blood`: one minute of
stereo 44.1kHz PCM processes through the full 3-biquad + limiter chain in under
3000ms even in a cold test (>=20x realtime margin). Clipping protection is proven
on a 0.9-amplitude input with +12dB bands + 6dB preamp (output stays <= 1.0,
signal not squashed). Crossfade continuity is proven by the click detector
(`max_step` < 0.1 across the seam vs ~0.8 for a hard splice). Paired CPU-per-key
numbers baseline-vs-candidate are in `scripts/bench_paired_cpu_key.py` output
(`paired_cpu_key.json` in evidence when present). Runtime audio pipeline verified
on Linux through ALSA->pulseaudio-null-sink: playback position advances; on VMs
without any sound server the ALSA open fails honestly and playback reports an
error instead of pretending.
