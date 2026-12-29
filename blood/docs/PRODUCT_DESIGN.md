# Product design — lean Blood player with Rust-reference parity

## Goals

1. **Visual and functional parity** with the Rust YandexFast reference for the local synthetic
   product surface, while keeping Blood's own lean native architecture (single state + pure
   update + declarative `ui.View` draw + small platform audio bridge).
2. **Truthful local-only scope**: synthetic tones/silence and synthetic metadata only; clean-room
   vector icons/covers/brand mark derived from this repo's own SVG paths; bundling Inter OFL
   fonts copied from the repo. Live service/auth is honestly blocked behind documented mock and
   config-shape boundaries.
3. **Lean runtime**: small shipped binary/package, fast mapped startup, low idle CPU/RSS/PSS,
   responsive interactions, no idle timers, no telemetry/network code.
4. **Usable accessibility/keyboard/mouse**: keyboard shortcuts with typing/focus guard, accessible
   labels for buttons/rows/covers, modal overlay input blocking, dark/light contrast checks.

## Design choices

- **Shell geometry**: matches Rust's 20px frame inset, rounded 12px frame, 36px title bar,
  204px sidebar (72px rail under 768px), 80px player strip, 32px content padding (16px dense
  height <620px), Rust palette values.
- **Typography**: bundled Inter Regular/Medium/SemiBold/Bold via fontconfig template;
  13pt body, 32pt page titles, 24pt sections, 40pt hero/artist titles, compact 12pt tabs.
- **Responsive rules copied from Rust**: sidebar collapse <768px; library compact tabs <1080px
  with tab row under title, wide header single row ≥1080px with right-aligned tabs; two-column
  library preview ≥1120px; card width formula `clamp(170, 210)` with 1240/1400/1690 breakpoints;
  station card width formula with 302px column heuristic; station heading inline ≥1100px.
- **Screens**: Home, Wave, Library 8 tabs, Search, Settings, Chart, Stations, Books & Podcasts,
  Playlist/Artist/Album detail, Now Playing/Queue, Paused + auth/help/wave overlays.
- **Interaction**: liked hero switch/play, library collection filter + sort controls,
  playlist play-all/rows, playlist local mock mutations (rename/empty-error, description,
  cover path validation, private/pin/like toggles, add-current with duplicate error, delete
  blocked on single playlist, export visible blocked error, per-row like/unlike, up/down
  reorder, remove, playlist filter), create empty synthetic playlist, artist like/pin/more
  mock toggles/notices, nonmusic cards start synthetic playback, queue row jump/reorder/
  like/remove/clear, transport controls/sliders, search debounce/error retry, theme/language
  toggles, provider mode display, honest Equalizer unsupported-DSP overlay and About info
  overlay, mock auth account overlay (start/approve/deny/expire/invalid scope/refresh/fail/
  logout/live-blocked/close), miniplayer, command palette (including Ctrl+K while a field is
  focused and Unicode-insensitive filtering), track/queue/playlist context menus, pointer
  drag reorder plus clickable ↑/↓ controls, playlist JSON/CSV/TXT export/import roundtrip,
  validated local WAV import, playback-rate resampling and restart persistence in the local
  non-secret state directory. Foreign/read-only playlists can be browsed/played/exported but
  reject mutation.
- **Performance choices**: fixed-size 16×16 flame mesh via `View.tris` (512 tris, no heap alloc
  per frame) instead of exceeding the 128-tri canvas cap; static canvas icons/covers memoized;
  playing UI progress invalidation only at 1 Hz while the 1 s timer still handles end/error/input
  promptly; no timer when idle/paused; search debounce 550ms; minimal deps; exact background
  strips plus four tiny rounded-corner backing marks replace full-window/transparent-ring under-layers; bundled wgpu-native built
  from pinned source with the upstream `MemoryHints::MemoryUsage` hint and stripped; hinted
  Inter subset; `--opt=z` ELF; documented perf wins, negative experiments and residual
  software-rasterizer floor in `docs/BENCHMARKS.md`.
- **Platform separation**: only `ym_audio_*` C bridge differs by OS; Linux ALSA verified,
  macOS AudioQueue source present and blocked here.
- **Provider/auth boundary**: local fixture + mock; gateway auth/config validation only; no
  network implementation until verified official contract + owner entitlement/registered OAuth
  app exist; credentials in OS keychain/isolated secure storage only in any future live phase.

## Known debt / accepted gaps (audited honestly)

- Procedural gradient flame differs from Rust's animated aura (accepted visual residual).
- Lyrics/protected streams, live provider import and true DSP/time-stretch/crossfade remain
  blocked by the service/platform boundary. Equalizer is an honest unsupported-DSP panel,
  not a fake DSP implementation. KK/UZ localization covers core chrome with English fallback
  rather than every string. Large lists use bounded pagination/result caps rather than a
  fully viewport-recycling virtual list.
- Local non-secret state now persists across restart (theme/language/sidebar/volume/queue/
  playlists/imported synthetic WAV metadata/playback rate); it intentionally contains no
  credential fields. Physical evidence covers restart restore and fixed-path import security.
- Verify macOS ARM64 build/audio on real Apple hardware; validate live auth/music provider only
  if/when official authorized contracts and owner credentials exist.
