# Visual edge audit — 2026-12-27

## Scope and verified starting point

This is the bounded `MUSIC-SOURCE-VISUAL-EDGE-1227` follow-up to the DAY audit. Before editing, the working tree was verified as branch `devin/1798320000-second-polish`, local and remote HEAD `e0cf9e96b84a4037a7afc3ce7852e3e25adef8e5`; only the visual-edge files listed below were uncommitted. No reset, force-push, merge, deploy, real-account mutation, external metadata call, protected media, credential, cookie, or third-party artwork was used. All evidence below is from the real Linux X11 GPUI application using deterministic loopback metadata, generated non-musical WAV fixtures, and generated generic PNG artwork.

## Defects fixed and regression evidence

| Priority | Exact source area | Defect before | Fix after | Proof |
|---|---|---|---|---|
| P0 | `src/app.rs:31739-31891` | error/notice banners used a hardcoded dark translucent surface, fixed 500 px center offset, low-context close affordance, and no alert/status accessibility exposure | theme surface/foreground, responsive content-region width, 32 px localized close buttons, accessible `Alert`/`Status` names, no sidebar/player occlusion | physical RU/EN/KK/UZ dark+light simultaneous long error+notice matrix rows V007-V026, all PASS |
| P0 | `src/app.rs:18596-18672`, `src/app.rs:31914-31916` | intentionally narrow canonical 204 px sidebar truncated long nav labels with no full-label hover/focus equivalent | root-level accessible tooltip overlay, unclipped over content, tooltip hidden on hover exit | pixel diff width 156-157 px and AT-SPI count 1→2 in rows V005-V006 |
| P0 | `src/app.rs:7822-7828`, `src/app.rs:21795` | home hero `56vh/min500` consumed almost the entire 480-620 px fold | compact heights use `42vh` clamped to 180-280 px; desktop retains `56vh/min500` | exact 600×480, 900×620 and 1280×800 captures in both themes, rows V001-V004 |
| P1 | `src/app.rs:7798-7819`, `src/app.rs:11713-11767` | playlist rename empty-error and success notice were Russian-only | localized RU/EN/KK/UZ feedback, including long generated titles | physical locale rows V007-V026 and unit regression `playlist_rename_feedback_is_localized_and_wraps_long_titles` |
| P1 | `src/app.rs:26996-27601`, `src/app.rs:4111-4119` | narrow playlist detail clipped/wasted horizontal space around fixed cover/input group | adaptive 120/168/204 px detail cover and wrapping 150/190 px rename input | narrow notification captures retain visible detail controls; unit regression `detail_cover_size_adapts_only_for_compact_viewports` |
| P1 | `src/app.rs:6675-6737`, `src/app.rs:10259-10265`; `scripts/ui_fixture_audit.py` | generated covers were visually indistinguishable blank/error states in fixture mode; slow valid images could time out at the boundary | explicit cached/loading/error state selection, loopback-only fixture cover prefetch, deterministic 7 s slow fixture | rows V027-V030: slow valid crop changed 1474/1478 px after resolution; missing-error crop changed 0 px |
| P2 | `scripts/ui_polish_audit.py:531-548` | shell matrix still treated every tooltip as unsupported after in-app nav tooltip implementation | nav tooltip now physically hover-tested; only the separate tray/OS tooltip remains `UNSUPPORTED` | updated all-controls harness row for subsequent full matrix |

## Gates and binary identity

- `cargo fmt --check`: PASS
- `python3 scripts/check_i18n.py`: PASS — 410 translated UI strings, 502 Kazakh entries, 502 Uzbek entries
- `cargo test --locked -q`: PASS — 145/145
- `cargo clippy --all-targets --locked -- -D warnings`: PASS
- `bash -n scripts/*.sh` and `git diff --check`: PASS
- release binary used for the final visual matrix: SHA256 `8ff2de1dc100c780a269420bd5e89f489cd19f2129958f5f8bd91247b248a01d`, size `69,160,816` bytes

## Focused visual matrix result

Focused matrix: **30 PASS / 0 PARTIAL / 0 FAIL / 0 BLOCKED / 0 UNSUPPORTED** out of 30 rows. Raw per-action expected/observed evidence is in `docs/audit-evidence/visual-edge-20261227/visual-edge-matrix.md` and machine-readable JSON beside it.

Highlights:

- hero captures are exactly 600×480, 900×620 and 1280×800 in both themes; every physical `Customize` click opened the wave settings sheet;
- nav tooltip captures show the complete label outside the clipped sidebar, with 713/702 changed pixels and tooltip width 156/157 px in dark/light;
- long localized error+notice pairs were simultaneously visible in RU/EN/KK/UZ dark/light at wide and narrow widths; both close-button extents were inside the narrow window and each physical close click reduced close-target count 2→1;
- notification text/panel contrast from exact theme colors is 13.879:1 dark and 15.970:1 light, above the required 4.5:1;
- cover evidence distinguishes spinner/loading, genuine missing/error fallback, and resolved generated art using only loopback-generated PNGs.

## Important limitations

- This is not a claim of full live parity with the official client. The authorized official Linux reference remains region-blocked in this VM at its unauthenticated regional-unavailability screen; no geo bypass was attempted.
- Windows/macOS interactive GUI verification remains unavailable on this Linux VM and is not inferred from CI builds.
- Physical OS media keys and tray/system tooltip behavior remain platform/headless limitations; the in-app nav tooltip is separately proven.
- Protected commercial music playback, lyrics, downloads, real-account writes and external service mutations remain deliberately untested/prohibited.
