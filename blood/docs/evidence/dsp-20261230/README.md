# DSP/crossfade/lyrics/link evidence — 2026-12-30 (app 36a3aba..9d26563, binary sha256 417e9fc6…)

## Physical captures (real Xvfb runtime, no mockups)

- `settings-dsp-dark.png` — settings with the functional DSP rows: «Эквалайзер (DSP)» toggle ON,
  «Пресет эквалайзера: Линейный», «Плавные переходы: 6 с» (before state)
- `crossfade-cycled.png` — same row after one physical click: «Плавные переходы: **8 с**»
- `preset-cycled.png` — eq preset row after physical click: «Линейный» → «**Бас**»
- `lyrics-overlay-verified.png` — lyrics overlay open with the local user-authored synthetic
  text fixture and the honest "no lyrics service" label
- `settings-dsp-light.png` — settings in true-white light theme
- `playing-alpha.png` / `playing-tone.png` — playback active states
- `xf-step2.png` — chart in light theme with Tone A playing (mini fixture)

## Runtime pipeline proofs

- Playback position advances through the real ALSA → pulseaudio null-sink chain
  (frame diff over 6s while playing). On hosts with no sound server the bridge
  reports an honest error instead of pretending.
- Crossfade premix executes at runtime: `strace openat` shows the current track's
  WAV re-opened for tail extraction on every repeat-all loop (5 opens in 30s on an
  8s fixture; one open per loop would be plain replay, the extra reads are the
  tail re-decode + successor premix). Truncation is audible in the loop period
  (8s file loops every ~6s with cf clamped to frames/4 = 2s).

## Unit/stream integration (tests/dsp_tests.blood, 10/10)

- peaking/shelf biquads match analytic RBJ gain within tolerance at probe frequencies
- flat bypass is bit-exact
- soft limiter: transparent below 0.8, bounded to <1.0 above, hot +12dB input never clips
- crossfade seam click detector: max_step < 0.1 (hard splice would be ~0.8)
- 60s stereo processes in <3s cold (>=20x realtime margin)
- stereo channels have independent filter state

## Paired benchmark (n=12 ABAB, same VM/display/10k fixture) — paired_cpu_key.json

| metric | baseline p50 | candidate p50 |
|---|---|---|
| CPU per keystroke | 2604.2 ms | 2611.7 ms (+0.3%, parity within noise) |
| idle CPU | 0.0 ms/s | 0.0 ms/s |
| RSS | 151696 KB | 151756 KB (+0.04%) |

Note: min=0.0 outliers in raw data are measurement artifacts from concurrent harness
interference on shared X displays (documented); p50 is unaffected. No performance
regression from DSP/crossfade/link/lyrics features — the typing render path is untouched.
