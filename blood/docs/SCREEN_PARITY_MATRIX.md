# Screen-by-screen visual parity status

Audit date: 2026-12-29. This document intentionally does **not** reuse the old 0.2.0 MAE score
as a final result.

## Fresh-reference blocker

A fresh same-fixture Rust pixel comparison could not be produced on this host:

1. Exact unmodified Rust main does not compile with the tested free toolchains (`reference/rust-main-build-blockers.json`).
2. The owner-provided release v1.0.3 binary starts and maps a window, but that window remains a uniform transparent/blank frame in the same Xvfb/lavapipe harness and on the host X11 display (`reference/rust-release-render-blocker/`).
3. Compositors (`xcompmgr`/`picom`) and root-window/descendant capture variants did not make its content appear.

Therefore any fresh numeric MAE/near-match percentage against that blank window would measure a harness/reference failure, not Blood visual parity. The first automatically generated comparison set that made this mistake was removed rather than presented as evidence.

## Evidence that is valid

- Final Blood native captures: `docs/evidence/live-parity-20261229/after/visual-final/blood/`
  - 7 primary screens at logical 600×520, 1024×640, 1024×800, 1280×800 and 1440×900
  - dark and light themes
  - extra 1024×800 states: Books/Podcasts, playlist detail, artist detail, player, queue, paused
- Prior authorized synthetic Rust reference screenshots: `../../docs/screenshots/v1/` (reference #2 fallback, not fresh same-fixture data)
- Contact sheets: `visual-final/reference-sheets/dark-reference-contact-sheet.png` and `light-reference-contact-sheet.png`
- Physical control evidence: `after/targeted-next/final/interaction-audit/interaction-audit/` (220 rows with before/after screenshots on exact final binary `178d541f…`); checkpoint-era audit preserved at `after/runtime-final7/interaction-audit/`

Both sides represent the logical application surface. The reference screenshots include a 20px shadow/frame band and are cropped during contact-sheet composition. Blood draws that frame inside its own window, so the capture harness windows were sized 40px larger and the 20px frame was cropped from every final Blood screenshot. They use synthetic/redacted data only.

## Screen comparison summary (prior reference fallback)

| Screen | Geometry/state comparison | Residual differences |
|---|---|---|
| Home / For you | Same sidebar, centered flame, title/play/control hierarchy, bottom tabs and player strip | Blood flame is a static 16×16 Gouraud mesh; Rust reference has animated multi-lobe aura structure. Fixture tab labels/content differ. |
| Wave | Same full-panel flame and centered title/play treatment | Largest visual residual: static smooth mesh vs animated structured swirl. |
| Collection overview | Same title/subtitle, 8-tab header, liked hero and two-column preview structure | Blood has richer current fixture rows/placeholders; exact card micro-spacing and carousel arrows differ. Playback state differs in the fallback reference capture. |
| Search empty | Search field, helper/empty state, sidebar and player geometry are close | Minor field-height/text-metric differences; fallback reference includes a service-unavailable toast from its environment. |
| Settings | Same section rows, toggles, chevrons and spacing | Blood adds honest playback-rate/crossfade/help rows and has slightly different section ordering/text. |
| Chart | Same synthetic chart surface and row/card hierarchy | Iconography and row density differ; no fresh same-fixture reference available. |
| Stations | Same genre cards/responsive grid concept | Gradient/noise/detail differ; compact heights can clip differently. |
| Books & Podcasts | Same continue-listening/cards concept | Card art is procedural placeholder, footer spacing differs. |
| Playlist/artist/album detail | Same headers/actions/filter/rows model | Action icon geometry and vertical whitespace differ; Blood now includes working context menus/drag grips. |
| Now playing/queue/paused | Same poster/transport/queue structure | Cover placeholders lack embedded generated-cover text; poster/queue offsets and row micro-icons differ. |
| Miniplayer | Blood compact in-window miniplayer implemented | Fallback reference has separate mini-player captures but no fresh same-state comparison; treat as partial. |

## Theme and responsive evidence

- Dark and light palettes are implemented with semantic tokens and contrast tests.
- The first visual capture pass mislabeled restored dark state as light because persisted state was reused across theme passes. That harness bug was fixed by resetting the non-secret state before each canonical theme capture; invalid light comparisons are not used.
- Physical audit verifies light theme at 600×520 and 1440×900 by actual background pixels; `responsive-1024x640` adds exact 1024×640 physical sidebar/search/theme/collapse checks.
- Tested logical sizes: 600×520, 1024×640, 1024×800, 1280×800, 1440×900. True fractional-scale HiDPI is blocked by the scale=1 Xvfb environment.

## Honest mismatch list

1. Procedural static flame vs animated Rust aura (largest residual).
2. Title-bar chrome: Blood draws the reference-style single close control; prior Rust captures may show minimize/maximize/close depending on desktop portal availability.
3. Cover artwork: deterministic clean-room vector placeholders vs generated reference PNG covers; no protected artwork in either evidence set.
4. Typography/icon antialiasing and small spacing differences.
5. Fixture versions differ between current Blood evidence and prior reference screenshots, so they are design references, not exact pixel fixtures. The earlier black triangular rounded-corner artifact in light theme was fixed and is absent from the final captures.
6. No numeric final MAE is claimed. Fresh same-fixture numeric comparison remains blocked until the Rust GPUI window renders in the harness or an authorized working reference environment is supplied.
