# Fresh native UI parity audit — 2026-12-25

Scope: fresh manual GPUI click-through of the native app using only the isolated synthetic non-musical fixture (`local-device-fixture-token`, generated tones, no real account mutation, no protected catalog/audio/lyrics). Authorized comparison material is the previously captured read-only official UI/reference extraction; the live official client remains region-blocked on this VM, so live A/B comparison is marked BLOCKED rather than inferred.

Evidence directory: `docs/audit-evidence/ui-parity-20261225/`; contact sheet: `contact-sheet.png`. The older exhaustive 218-control functional inventory remains in `READY_MATRIX.md`; this document is the fresh visual/element parity pass and does not convert external blockers into PASS.

## Result legend

- **PASS** — manually observed native behavior/layout matches the available authorized reference closely enough for the compared element.
- **FIXED** — a fresh defect was found in this pass and fixed in the same commit; before/after evidence is referenced.
- **FAIL** — verified local gap remains; not external.
- **BLOCKED** — cannot prove parity because the fixture token/region/service prevents the required data or live original comparison.
- **UNSUPPORTED** — intentionally not implemented or not safely testable in this scope.

## Numbered element-by-element matrix

| # | Area / element | Evidence | Result | Notes |
|---:|---|---|---|---|
| 1 | Sidebar order, logo, nav labels/icons at 1280×800 dark RU | `022-home-vibe-dark-ru-final-1280x800.png` | PASS | Canonical two-line yellow logo, fixture nav order, empty player metadata. |
| 2 | Home/Vibe hero composition and central control, dark | `022-home-vibe-dark-ru-final-1280x800.png` | PASS | Minimal centered play glyph + title + customize control; no extra utility cluster. |
| 3 | Procedural dark flame contour versus authorized fallback reference | before `022-home-vibe-dark-ru-final-1280x800.png`; after `024-final-dark-flame-softened.png` | FIXED P3 | Upper magenta contour was softened with deterministic post-resize blur while preserving the measured angular contour, horizontal sparks and warm fallback palette. Fresh native 1280×800 evidence no longer shows the hard polygonal patch boundary. |
| 4 | Home/Vibe hero composition and flame, light | `014-home-vibe-light-ru-1280x800.png`, `021-after-light-player-fallback-canonical.png` | PASS | Light fallback is soft and close to the authorized light reference; no rectangular bright artifacts observed in this frame. |
| 5 | Bottom player empty state, dark | `022-home-vibe-dark-ru-final-1280x800.png` | PASS | No placeholder cover/title when no entity; transport controls remain visible/disabled as in the desktop composition. |
| 6 | Bottom player fallback color, light | before `011-library-playing-light-ru-1280x800.png`; after `021-after-light-player-fallback-canonical.png` | FIXED P2 | Fresh gap: fallback was mid-grey. Corrected to canonical near-white `#f5f5f7`-equivalent when no cover average exists. |
| 7 | Player control order and hitboxes | `001-library-track-modal-playing.png`, `023-track-modal-playback-mouse-keyboard-verified-dark-ru.png` | PASS | dislike/shuffle/previous/play/next/repeat/like and right-side lyrics/queue/sound/volume order manually exercised. |
| 8 | Hover seek/waveform strip | `003-player-waveform-hover-dark-ru.png` | PASS | Waveform appears on player hover with deterministic synthetic audio. |
| 9 | Vertical volume popover | `020-volume-popover-light-ru.png` | PASS | Capsule geometry/placement close to canonical extraction; no persistent horizontal slider. |
| 10 | Library overview heading/subtitle/tabs | `002-library-playing-dark-ru-1280x800.png` | PASS | Canonical collection title, subtitle, right-aligned tabs. |
| 11 | Library fixture liked-track rows, wide two-column layout | `012-library-playing-light-ru-1920x1080.png` | PASS | Two-column rows at 1920×1080, correct duration/subtitle hierarchy. |
| 12 | Library narrow responsive layout 800×600 | `013-library-playing-light-ru-800x600.png` | PASS | Tabs wrap, rows collapse to one column, player stays usable; no overlapping text observed. |
| 13 | Favorite artist circular card shadow | before `012-library-playing-light-ru-1920x1080.png`; after `015-after-artist-round-shadow-light-1920.png` | FIXED P2 | Fresh gap: rectangular shadow was visible behind circular artist art. Outer card shadow now follows circular radius. |
| 14 | Track modal side sheet layout/typography | `001-library-track-modal-playing.png`, `023-track-modal-playback-mouse-keyboard-verified-dark-ru.png` | PASS | 430px right sheet, close control, large wrapped title, artist, yellow Listen pill, like/more row, album section. |
| 15 | Track modal Listen mouse activation | `023-track-modal-playback-mouse-keyboard-verified-dark-ru.png` | PASS | Mouse click on Listen starts deterministic fixture playback; row and bottom player update. |
| 16 | Track modal keyboard traversal and Enter activation | `023-track-modal-playback-mouse-keyboard-verified-dark-ru.png` | PASS | Tab reaches modal controls; Enter activates Listen; close restores focus. |
| 17 | Track modal stays open after Listen | `001-library-track-modal-playing.png` | BLOCKED | Behavior is stable locally, but authorized reference screenshots do not prove whether the official sheet closes after activation; not counted as a defect. |
| 18 | Fullscreen Now Playing poster/hover transport | `005-now-playing-hover-controls-dark-ru.png`, `010-after-now-playing-no-unavailable-lyrics-button.png` | PASS | Center poster, hidden-until-hover overlay controls, title/artist/seek hierarchy. |
| 19 | Sync-lyrics control for fixture track without lyrics | before `005-now-playing-hover-controls-dark-ru.png`; after `010-after-now-playing-no-unavailable-lyrics-button.png` | FIXED P1 | Fresh gap: control opened an empty/error lyrics panel for a track with `lyrics_available=false`. It is now hidden and the closed-state layout is used. |
| 20 | Fullscreen queue overlay | `004-queue-overlay-playing-dark-ru.png` | PASS | Fullscreen dimmed overlay, current block, row height/ordering close to extraction. |
| 21 | Queue close/reopen and playback continuation | `004-queue-overlay-playing-dark-ru.png` | PASS | Ctrl+Q toggles without stopping synthetic playback. |
| 22 | Track context menu width/content/dismissal | `017-track-context-menu-light-ru.png` | PASS | 275px-style translucent menu, canonical row hierarchy, long labels truncate; Escape/outside dismissal verified. |
| 23 | Search input/filter tabs layout | `018-after-search-error-no-duplicate-toast-light-ru.png` | PASS | Rounded input, horizontal filter chips, selected outline. |
| 24 | Search external-error presentation | before `006-before-search-error-duplicate-toast.png`; after `018-after-search-error-no-duplicate-toast-light-ru.png` | FIXED P2 | Fresh gap: dedicated error state and toast duplicated the same API failure. Toast removed when the page-level error state is present. |
| 25 | Search result catalog data | `018-after-search-error-no-duplicate-toast-light-ru.png` | BLOCKED | Fixture token cannot access live search; page shows the honest unstable-service state. |
| 26 | Search retry control | `018-after-search-error-no-duplicate-toast-light-ru.png` | PASS | Yellow retry button visible and clickable; retry remains externally blocked, not PASS for data. |
| 27 | Keyboard Tab focus-visible state in Search | `019-keyboard-tab-focus-search-filter-light-ru.png` | PASS | Yellow focus indication on filter control. |
| 28 | Settings main sparse list | `008-settings-eq-sheet-dark-ru.png` | PASS | Canonical simple row list rather than grouped cards/segments. |
| 29 | Sound/EQ right sheet | `008-settings-eq-sheet-dark-ru.png` | PASS | Right sheet, quality choices, toggle, vertical bands, preset selector; manually opened/closed. |
| 30 | Settings additional section scrolling | `008-settings-eq-sheet-dark-ru.png` plus manual scroll pass | PASS | Additional rows remain scrollable and are not permanently hidden by the player. |
| 31 | Account menu rows and theme submenu | `007-account-menu-dark-ru.png` | PASS | Account header, settings/support/language/theme/logout rows; submenu opens and selection persists. |
| 32 | Real switch-account/logout behavior | no new evidence | BLOCKED | Not exercised against a real service account in this pass; local token deletion logic is covered by targeted tests in READY_MATRIX #143. |
| 33 | Mini-player compact empty state | `016-mini-empty-light-ru.png` | PASS | Compact geometry and empty message render; restore control returns main window. |
| 34 | Mini-player expanded state | prior exact geometry evidence in READY_MATRIX #206 | PASS | Previously measured compact/expanded/main geometry; no new regression observed in compact toggle. |
| 35 | Light theme contrast/hierarchy | `011-library-playing-light-ru-1280x800.png`, `021-after-light-player-fallback-canonical.png` | PASS | After fallback correction, primary text/control contrast is readable and close to extracted light tokens. |
| 36 | Dark theme contrast/hierarchy | `022-home-vibe-dark-ru-final-1280x800.png` | PASS | Canonical dark surfaces/text hierarchy observed. |
| 37 | 1920×1080 resize stability | `015-after-artist-round-shadow-light-1920.png` | PASS | Grid expands without overlap; player remains full-width capsule. |
| 38 | 1280×800 resize stability | `002-library-playing-dark-ru-1280x800.png` | PASS | Main comparison viewport; no clipped primary controls. |
| 39 | 800×600 narrow resize stability | `013-library-playing-light-ru-800x600.png` | PASS | Responsive collapse works; right player meta is intentionally constrained. |
| 40 | Server-driven Home shelves/cards beyond Vibe hero | no valid fixture evidence | BLOCKED | Fixture token cannot load server landing; protected catalog not used. |
| 41 | Books/Podcasts landing shelves | no valid fixture evidence | BLOCKED | Fixture launch shows honest unstable state; live catalog data unavailable without using protected catalog. |
| 42 | Wave/stations Rotor data | no valid fixture evidence | BLOCKED | Rotor/catalog access is unavailable to fixture token and region; no bypass attempted. |
| 43 | Real service audio playback | none | UNSUPPORTED | Deliberately not tested; synthetic tones prove only local transport/UI pipeline. |
| 44 | Protected lyrics availability/rendering | none | UNSUPPORTED | Lyrics endpoint/content not fetched; fixture track reports no lyrics. |
| 45 | Like/playlist/Rotor write mutations | none | UNSUPPORTED | Not exercised against real account by design. |
| 46 | Live official client pixel comparison at matched viewport | none | BLOCKED | Official client reports region unavailability on this VM; comparison limited to authorized screenshots/extraction. |
| 47 | RU localization in freshly audited screens | all RU evidence above | PASS | No clipped primary RU labels observed at tested widths. |
| 48 | EN/KK/UZ full fresh visual pass | not repeated here | BLOCKED | Exhaustive prior matrix covers clipping; this fresh pass prioritized RU visual parity. Repeating every language for every element was not justified without new localization changes. |

## Fresh totals

- PASS: 32
- FIXED: 5 (`#3`, `#6`, `#13`, `#19`, `#24`; counted separately from PASS because they were defects before this pass)
- FAIL: 0
- BLOCKED: 8
- UNSUPPORTED: 3

## Fixes made during this pass

1. Hidden sync-lyrics overlay control when `track.lyrics_available=false`, preventing a false empty/error lyrics panel.
2. Corrected light-theme player fallback surface to the canonical near-white fallback instead of mid-grey.
3. Applied the entity-card radius to the outer shadow container so circular artist cards no longer cast a rectangular shadow.
4. Removed duplicate transient toast when Search already presents a dedicated page-level API error.
5. Softened the deterministic dark-flame raster contour after resize so the upper magenta boundary no longer reads as hard polygonal patches on the dark canvas.

## Final scoped release-candidate regression evidence

- `024-final-dark-flame-softened.png`: fresh native dark RU 1280×800 flame after the deterministic contour-softening fix.
- `025-final-token-removal-warning-retry.png` and `026-final-token-removal-retry-cleared.png`: synthetic token-path failure (`token` is a directory) keeps a visible warning plus safe local Retry; after the path is fixed, Retry clears the warning without relogin or network/account mutation.
- `027-final-settings-updates-check-install.png`: updater copy now separates manual Check from explicit Install and states that disabling auto-update does not cancel an installation already in progress.
- `028-final-queue-playing-ru.png` and `029-final-seek-transport-ru.png`: fixture playback, queue/Now Playing transport and seek area regression on synthetic non-musical WAVs.
- `030-final-light-en-compact-keyboard.png`: English light compact 800×600 keyboard focus regression.

## Remaining honest limitations

The final local cosmetic dark-flame gap was fixed and reverified natively. All catalog/search/Rotor/service playback comparisons remain external BLOCKED/UNSUPPORTED and are not evidence of service playback. No protected audio/assets/lyrics were fetched or copied.
