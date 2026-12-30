# Render cost analysis — search keystroke latency (2026-12-30, exact binary ux5 `2656d908…`)

Method: CPU time (utime+stime across all threads) of the real app process on Xvfb,
per xdotool keystroke, 10k-track synthetic fixture. perf record (206K samples) for attribution.

## Decomposition per keystroke

| probe | CPU/key | meaning |
|---|---|---|
| F15 (no-op key) | **0.0 ms** | zero spurious invalidations; no background render loop when idle |
| Right arrow in field (caret move) | **2.0 ms** | a small-damage repaint is nearly free — pipeline does NOT pay full-frame cost for small damage |
| content key (`e` / BackSpace at 10k) | **~4000 ms** | large-damage repaint + multi-frame updates dominate everything |
| idle home / focused idle | 0.0 ms/s | caret blink does not repaint; idle is clean |

## Attribution (perf, 24 keystrokes)

- `libvulkan_lvp.so` llvmpipe-0..7 threads: ~65%+ of samples, concentrated in JIT-compiled
  fragment shader code — software rasterization of damaged regions across 8 threads
- app binary encode/filter: visible but minority; filter is indexed + incremental
  (narrowing reuses cached match set; pre-lowercased haystacks built once at load)

## Conclusions — honest toolkit boundary

1. The toolkit/wgpu/llvmpipe pipeline already handles small damage cheaply (2ms),
   so the cost is not "full-frame refresh per keystroke" — it scales with damaged
   region and the number of frames driven by content change (list re-layout,
   result rows, motion springs).
2. A further −30% CPU/key is NOT available in app code: the app already emits
   exactly one message per keystroke, caches the filter incrementally, virtualizes
   result lists, and invalidates once per change. The remaining cost lives inside
   the shared ui/wgpu/llvmpipe render path (fragment shading of damaged regions
   on CPU). On macOS the same scene renders through Metal on GPU and this cost
   class does not exist — no software-renderer numbers are claimed as Mac GPU numbers.
3. What would actually move it (toolkit-level, out of scope for app PR):
   dirty-region aware presentation (skip undamaged tiles), reduced motion spring
   frame counts for list updates, glyph-atlas reuse across frames.

## Raw artifacts

- `scripts/bench_cpu_per_key.py` — cumulative CPU per keystroke harness
- `scripts/bench_search_precise.py` — single-keystroke dispatch→visible latency
- perf capture: llvmpipe threads llvmpipe-0..7 at ~6% each of 206K task-clock samples
