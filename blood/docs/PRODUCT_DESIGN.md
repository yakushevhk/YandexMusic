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
- **Interaction**: liked hero switch/play, playlist play-all/rows, playlist local mock
  mutations (rename/empty-error, description, cover path validation, private/pin/like toggles,
  add-current with duplicate error, delete blocked on single playlist, export visible blocked
  error), create empty synthetic playlist, artist like/pin/more mock toggles/notices, nonmusic
  cards start synthetic playback, queue row jump, transport controls/sliders, search
  debounce/error retry, theme/language toggles, provider mode display, mock auth account
  overlay (start/approve/deny/expire/invalid scope/refresh/fail/logout/live-blocked/close).
- **Performance choices**: fixed-size 16×16 flame mesh via `View.tris` (512 tris, no heap alloc
  per frame) instead of exceeding the 128-tri canvas cap; static canvas icons/covers memoized;
  playing UI progress invalidation only at 1 Hz while the 1 s timer still handles end/error/input
  promptly; no timer when idle/paused; search debounce 550ms; minimal deps; removed redundant
  full-frame clear/style quads (documented perf wins and residual software-rasterizer cost).
- **Platform separation**: only `ym_audio_*` C bridge differs by OS; Linux ALSA verified,
  macOS AudioQueue source present and blocked here.
- **Provider/auth boundary**: local fixture + mock; gateway auth/config validation only; no
  network implementation until verified official contract + owner entitlement/registered OAuth
  app exist; credentials in OS keychain/isolated secure storage only in any future live phase.

## Known debt / accepted gaps (audited honestly)

- Procedural gradient flame differs from Rust's animated aura (accepted visual residual).
- Playlist row sub-icons (drag/reorder/remove/heart) and queue remove/clear/reorder remain
  visual/jump-only; library filter/sort row and settings equalizer/about rows are still static
  Noops; playlist import/export-to-file, lyrics fetch and search suggestions/import link are
  blocked by the synthetic/local boundary. These are recorded as FAIL/BLOCKED in the real-click
  interaction inventory rather than hidden.
- Complete full keyboard focus traversal/context menus and a fuller accessibility tree audit.
- Verify macOS ARM64 build/audio on real Apple hardware; validate live auth/music provider only
  if/when official authorized contracts and owner credentials exist.
