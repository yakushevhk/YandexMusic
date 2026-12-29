# Screen-by-screen visual parity (0.2.0 baseline same-run Blood vs Rust)

> **0.3.0 note:** the full 68-pair same-run capture was not rerun before the owner-directed
> stop; metrics below are the preserved 0.2.0 baseline. Sampled 0.3.0 visual sanity checks vs
> that baseline showed dark-page MAE 0.038 (settings 0.117 from honest EQ/About text changes),
> light 0.107, and pixel-identical dark pages after hinted Inter subsetting (pixel diff 0).
> Playlist/queue/collection controls gained real handlers and exact-strip backgrounds keep the
> same geometry/palette; no full 0.3.0 parity score is claimed.

## Method and environment

Both apps were run on the **same synthetic fixture** (7 generated tracks, 1 playlist, identical
cover PNGs served over loopback only for Rust) on the same host, Xvfb `1600x1000x24` display,
X11 with openbox + a minimal `scripts/dummy_compositor.c` selector advertising
`_GTK_FRAME_EXTENTS` (same client-decorated path as the reference capture environment), Mesa
lavapipe software Vulkan (`VK_ICD_FILENAMES=lvp_icd.json`), and a private PulseAudio null sink
with an active monitor reader. Captures use ImageMagick `import -window` on the app window,
same-style synthetic data, same sizes (`600x520`, `1024x800`, `1280x800`, `1440x900`), both
themes, and the same interaction flow/coordinates (tracked from `xwininfo` absolute origin).

- 136 PNG screenshots = 68 pairs: 7 screens (`home`, `wave`, `library`, `search`, `settings`,
  `chart`, `stations`) × 4 sizes + 6 extra states at 1024×800 (`nonmusic`, `playlist-detail`,
  `artist-detail`, `player`, `queue`, `paused`) × 2 themes × 2 apps.
- 68 side-by-side PNGs + 68 amplified diff heatmaps in `comparisons/`.
- Metrics: RGB mean absolute error (MAE, 0–255) and fraction of sampled pixels within max
  per-channel delta ≤24/≤8 (`comparison-metrics.json` / `.csv`).
- Rust reference: freshly built clean commit `3d1bf99a0bf937ef8fe3f4c7909e4a5da4a53c25`
  binary 68,425,752 B (`736901ea…4297`). Blood 0.2.0 baseline binary: 1,966,888 B
  (`f95ac890…eb32`); 0.3.0 optimized binary is 1,449,032 B (`f09fd44a…013d`).

## Aggregate result (same-run, 68 pairs)

| Scope | n | Mean RGB MAE | Median near-match (tol 24) |
|---|---:|---:|---:|
| All pairs | 68 | **8.402** | **92.49%** |
| Dark | 34 | 8.461 | 91.56% |
| Light | 34 | 8.343 | 93.14% |
| 600×520 | 14 | 9.930 | 91.82% |
| 1024×800 | 26 | 9.474 | 90.88% |
| 1280×800 | 14 | 6.587 | 93.95% |
| 1440×900 | 14 | 6.698 | 94.69% |

Per state (mean over sizes/themes where applicable; detail states n=2 at 1024×800 light+dark):

| State | n | Mean MAE | Median near-right tol24 | Main residual differences |
|---|---:|---:|---:|---|
| Search | 8 | 4.165 | 96.91% | minor button/text metrics; empty-focus state |
| Settings | 8 | 4.932 | 95.43% | smaller inner control differences; static sections |
| Chart | 8 | 5.896 | 95.37% | card/row iconography |
| Library | 8 | 6.995 | 93.69% | hero/card micro-spacing, cover placeholder lacks embedded cover text, carousel arrows omitted |
| NonMusic | 2 | 8.928 | 89.12% | footer spacing/card gradient detail |
| Home | 8 | 9.226 | 81.06% | procedural static flame vs Rust animated SVG aura; sidebar/footer match |
| Stations | 8 | 9.628 | 91.30% | card gradient/icon detail, compact vertical clipping |
| Paused | 2 | 10.236 | 89.88% | same detail/player row micro-differences |
| Player | 2 | 11.252 | 86.69% | cover placeholder label, queue/row icon styling; playing state matches |
| Artist detail | 2 | 11.257 | 90.47% | detail action icon spacing/sidebar toggle |
| Queue | 2 | 12.299 | 89.18% | NowPlaying poster/queue vertical offsets, drag/row micro-icons, cover label |
| Playlist detail | 2 | 13.148 | 87.14% | action/row iconography and vertical whitespace (structure now matches) |
| Wave | 8 | 13.797 | 65.10% | largest residual: smooth procedural gradient vs Rust's structured animated aura swirl |

Exact per-file metrics and side-by-sides: evidence `comparison-metrics.csv`,
`comparisons/<theme>__<size>-<state>.png` and `-diff.png`.

## Honest mismatch list

1. **Wave/Home flame**: Blood draws a static 16×16 Gouraud mesh (smooth zoomed gradient,
   fixed arrays, ≤512 tris via `View.tris`). Rust renders an animated multi-lobe SVG aura with
   visible swirl structure and different hues at each frame. Wave is the largest per-state MAE;
   Home is close except the central warm/pink lobe positions. Both remain synthetic clean-room
   procedural art (no artwork copied).
2. **Title bar controls**: this sandbox has no XDG desktop portal to provide a GNOME button
   layout, so Rust's GPUI title bar draws minimize/maximize/close while Blood draws the
   reference-style single close `×`. All other frame/inset/rounding geometry matches.
3. **Cover placeholders**: Blood draws deterministic clean-room vector cover placeholders;
   Rust fixture covers are generated PNGs served from loopback (include small text label).
4. **Typography/logo**: both use bundled Inter; Blood's wordmark is split/letter-spaced text to
   approximate the stretched SVG `<text>` width; a few glyph/color-antialias edge pixels differ.
5. **Detail/menu controls**: Blood implements the visible playlist/artist/album action rows,
   filter rows and row icons. Local in-memory playlist controls are functional (Play all, row
   play, rename incl. empty error, description apply, cover path validation, private/pin/like
   toggles, add-current with duplicate error, delete protected single playlist, export visible
   blocked notice, Create playlist, artist Like/Pin/More mock notices, nonmusic cards play).
   In 0.3.0 these controls are wired (library filter/sort, playlist row like/reorder/remove +
   filter, queue reorder/like/remove/clear, honest Equalizer/About overlays) and covered by
   model/UI tests; pointer-drag reordering remains **UNSUPPORTED** (explicit ↑/↓ buttons
   reorder), and import/export-to-file, lyrics and search suggestions remain **BLOCKED**.
   Carousel arrows at section headers and some hover-revealed sidebar toggles are omitted or
   simplified.
6. **Rust-only/unsupported**: real Yandex data, live OAuth/login, streaming, lyrics, full settings
   persistence, playlist import/export/edit backend, context menus, full keyboard traversal.
   The account overlay provides only the documented local mock auth boundary (no network, no
   real activation code, no tokens/secrets), and live provider auth remains blocked. These are
   intentionally out of scope for the synthetic Blood prototype; see `INTEGRATION.md`.
7. **Environment chrome**: both apps are captured under the same openbox + dummy-compositor
   sandbox; screenshots are genuine native X11 window captures, not mockups.

## Behavioural evidence

- Real audio: `audio-manifest.json` passes for both apps via PulseAudio monitor capture
  (playing generated 440 Hz tone; paused RMS 0.0 both; exact final raw stats recorded in
  `audio-manifest.json`).
- Real-click interaction audit (not visual diffs only): `interaction-audit/inventory.json` /
  `.csv` + per-step screenshots at `interaction-audit/screenshots/` covers all pages, buttons,
  menus, keyboard shortcuts, themes, responsive sizes, queue, search states, settings, import/
  export/lyrics boundaries, errors/empty states and mock auth/logout states with PASS/FAIL/
  BLOCKED: **181 checks — 168 PASS, 8 FAIL, 5 BLOCKED** (exact failing/blocked controls and
  reasons listed in evidence `REPORT.md`). Genuine gaps are left FAIL/BLOCKED rather than
  filtering them out.
- Same-run audio/screenshot/bench logs and exact fixture/cover scripts are reproducible with
  `scripts/evidence_followup.py` (see README).
