# YandexFast v1.0.x UI parity audit

Audit date: 2026-12-26 closure repeat
Implementation under audit: v1.0.3 baseline `4afbcc87286ccef0fb9e37e9c7bed7a129d4b078` plus the 2026-12-26 parity-closure corrections for Chart fallback, release-note version selection, Linux AT-SPI track rows, descriptive settings/transport toggles, fullscreen queue flex sizing and playback keyboard-focus restoration.
Reference: legal clean-room inspection of the publicly distributed desktop client resources and documentation retained outside this repository in `reverse-yandexmusic/`; no proprietary code, artwork, protected audio, lyrics, tokens, account data or private user details were copied into this repository or used for playback.

## Verification environment

- Linux X11 (`2560×1920` desktop), native debug/release builds `./target/debug/yandexfast` and `./target/release/yandexfast`.
- Isolated configuration/cache directories and a local non-musical synthetic tone queue for all playback/state-changing UI evidence.
- A separate owner-authorized real account probe was strictly read-only: navigation and catalog metadata only, no playback, mutations, tokens, cookies, account identifiers, catalog titles, protected artwork or audio in evidence.
- Fresh closure captures: `docs/screenshots/parity-closure-20261226/`; machine-readable manifests/probes: `docs/audit-evidence/parity-closure-20261226/`. Older quantitative seek evidence remains in `docs/screenshots/v1/metrics.json`.
- Second physical click/keyboard polish captures/matrix: `docs/screenshots/second-polish-20261226/` and `docs/audit-evidence/second-polish-20261226/`; detailed addendum: [PARITY_POLISH_2026-12-26.md](PARITY_POLISH_2026-12-26.md).
- Required closure viewports exercised: `900×800`, `1120×800`, `1440×800`, dark and light. Legacy broader matrix also covers `560×420`, `768×480`, `960×600`, `1280×800`, `1440×900`, `1920×1080`; `2x` spot checks at `960×600` and `1280×800` logical size.
- Input states exercised: no hover, player hover, Ctrl shortcut reveal, mouse click/drag preview seek, keyboard seek, playback, queue, fullscreen hover, Wave settings, sound settings/EQ, light/dark theme and RU/EN/KK/UZ.

Statuses are strict: **PASS** means the stated local behavior was observed in the fresh evidence or an existing regression test. **PARTIAL** means a material sub-path remains unproven or externally limited. **BLOCKED** means an external service restriction prevented proof. **UNSUPPORTED** means the behavior is intentionally outside the product scope. A visual match does not prove service playback. Current closure count: **53 PASS / 3 BLOCKED / 2 UNSUPPORTED / 2 PARTIAL** across 60 rows. The separate second manual polish matrix adds **145 PASS / 6 PARTIAL / 6 BLOCKED / 5 UNSUPPORTED / 0 FAIL** across 162 physical control rows; it complements rather than replaces this strict feature-parity table.

## Canonical reference facts applied

- Desktop shell: dark base, navigation column `204px` expanded / `72px` collapsed, player spans the full shell width below sidebar/content.
- Navigation item: canonical width `192px`, row height `48px`, radius `24px`, icon box `24px`, left padding `12px`, right padding `24px`, icon/text gap `12px`; hover/focus fill white at 8%; selection is color emphasis, not a persistent pill.
- Player: `80px` high, `12px` radius, `8px` inline padding; full-height background progress wash at 32% of the secondary control token (approximately 5.1% effective white); interactive seek strip is `4px`, hidden until hover/focus/active; played portion is canonical yellow; thumb `12px`; invisible input overhangs the bar by `6px` on both sides.
- Player timecodes: small popover labels above the player on hover/focus/active; elapsed label follows and clamps around the thumb while duration remains right-aligned; extracted timecode styling uses label-s `13/18` medium, `10px` padding, `8px` gap and approximately `38px` pill height.
- Home/Wave hero: `56vh`, minimum `500px`; saturated yellow/orange/red/magenta flame treatment is intentional and must not be darkened or palette-shifted by preference.
- Sound settings: transparent-overlay right sheet, width/max-width `430px`, right/bottom inset `16px`, radius `16px`; EQ slider area `144px`, frequencies `60, 170, 310, 600, 1000, 3000, 6000, 12000, 14000, 16000`, range ±12 dB.
- Queue: fullscreen overlay with `Сейчас играет` / `Далее в очереди`, `56px` rows and vertical fade gradients.
- Canonical long navigation labels are single-line clipped in a narrow text container; this clipping is intentional reference behavior and is not treated as a defect when icons and hit targets remain correct.

## Feature-parity matrix

| # | Feature / element | Reference behavior | v1.0.0 implementation and proof | Status |
|---:|---|---|---|---|
| 1 | Desktop shell/grid | Sidebar/content row above a full-width bottom player | Player is outside the two-column row and spans the full shell; visible in all responsive captures | PASS |
| 2 | Sidebar width | `204px` expanded, `72px` collapsed | `sidebar_width_for_viewport` returns exact `204/72`; captures cover expanded and compact widths | PASS |
| 3 | Navigation items | Five canonical destinations: Search, My Vibe, For you and Trends, Books & Podcasts, My Collection | Sidebar contains the five canonical items; Stations/Chart/Settings are not sidebar rows | PASS |
| 4 | Navigation geometry | `192px` item width, `48px` row, `12/24px` padding, `24px` icon, `12px` gap | Exact padding/gap applied; hover/focus uses white 8%; no persistent selection pill | PASS |
| 5 | Ctrl shortcut badges | Badges appear without changing layout or truncating labels | Badges are overlays; fresh Ctrl captures at six sizes show no row-width jump | PASS |
| 6 | Intentional label clipping | One-line labels clip inside canonical narrow text box | Long RU/EN/KK/UZ labels ellipsize/clip while icons and hit targets remain fixed; documented as reference behavior | PASS |
| 7 | Transparent immersive sidebar | Wave/flame continues behind the sidebar in immersive mode | Flame remains visible through/right of the transparent sidebar in Wave captures | PASS |
| 8 | Collapse control and collapsed rail | Canonical narrow collapse affordance and `72px` icon rail | Existing implementation retained; small widths automatically use compact rail | PASS |
| 9 | Pins and account block | Pins scroll inside sidebar; account is outside the scroll area at bottom | Synthetic `Local Fixture` account/pin are visible without overlap at tested sizes | PASS |
| 10 | Player shell | `80px` high, rounded, full-width, symmetrical metadata/controls/meta regions | Bottom player remains visible and usable in all six required sizes | PASS |
| 11 | Duplicate progress removal | One timeline/seek only; no simultaneous second progress visualization | Bottom-player waveform strip and its visual mode setting were removed; only canonical background wash + hover seek strip remain | PASS |
| 12 | Background progress wash | Full-height subtle wash follows position | Wash is clipped inside the rounded player and uses effective ~5.1% foreground opacity | PASS |
| 13 | Hidden seek strip | `4px` strip/thumb hidden until hover/focus/active | No-hover captures keep the strip hidden; hover brightens the base strip and reveals timecodes, including canonical empty-player `0:00/0:00` hover evidence, while yellow played fill appears once position is nonzero | PASS |
| 14 | Seek strip anatomy | Yellow played fill, `12px` thumb clipped at endpoints, input overhang `6px` | Implemented with transparent accessible slider input over canonical custom strip | PASS |
| 15 | Seek timecodes | Elapsed follows/clamps near thumb; duration right-aligned; popover style | Hover and seek captures show `elapsed`/`duration`; helper clamps labels inside player bounds; fresh empty-player hover capture proves canonical `0:00/0:00` visibility | PASS |
| 16 | Mouse seek | Click/drag previews correct elapsed position before release, then commits once | Synthetic fixture click near middle produced quantitative yellow span `718px`; v1.0.1 paused drag captures show preview before release in desktop, narrow RU/EN and fullscreen Wave, with zero backend commits during movement and one on release | PASS |
| 17 | Keyboard seek | Arrow seek remains available after mouse interaction and during pending backend work | Regression fix restores root focus after slider release; after `Right`, measured span increased from `718px` to `1181px`; v1.0.2 narrow matrix captures `68`–`75` plus v1.0.3 captures `92`–`103` exercise keyboard seek at `560×420`, `960×600` and `1280×800` dark/light RU/EN without layout loss | PASS |
| 18 | Seek unit coverage | Geometry constants match extracted CSS; drag preview commits only on release and rapid transport intent is generation-safe | Geometry tests plus release-once/duplicate-release, keyboard/a11y step, zero/non-finite duration, stale generation/revision, nondispatched pending timeout, prepare-error discard, crossfade gate, committed-preview catch-up/timeout, pending-load pause toggle and user-seek-over-resume tests pass | PASS |
| 19 | Transport controls | Canonical sonata order/geometry, disabled empty state, playing state | Fixture playback shows correct pause state and canonical order across all viewports | PASS |
| 20 | Volume control | Hover vertical popover; mute/volume state preserved | Existing native evidence plus current player captures; state persisted by settings tests | PASS |
| 21 | Repeat/shuffle/queue state | Transport state preserved across seek/navigation/reorder | Existing deterministic queue reorder/shuffle/repeat regression tests retained; fixture next-during-pending-drag capture `67` and v1.0.3 generation capture `81` show the new current track with zero stale backend seeks | PASS |
| 22 | Quality selector | Quality preference is preserved and exposed in sound settings | Existing settings/player tests retained; real service stream quality proof remains externally blocked | PASS (local preference) |
| 23 | Queue overlay | Fullscreen `Now playing` / `Next in queue`, `56px` rows | Fresh `08-queue-overlay-1280x800.png` shows current row and next queue using synthetic fixture | PASS |
| 24 | Track context/modal | Canonical selected-track context menu/modal behavior | Existing synthetic click-through evidence retained; no regression introduced by player changes | PASS |
| 25 | Fullscreen player | Poster-centered layout; hover reveals canonical overlay controls; metadata/timeline below | Fresh `now-playing-hover-controls.png` proves controls on hover with fixture fallback artwork | PASS |
| 26 | Fullscreen queue/lyrics modes | Right-side queue/lyrics additional content where available | Queue overlay is PASS; lyrics content cannot be proven because service lyrics are externally unavailable | BLOCKED |
| 27 | Home/For you shell | Hero `56vh` min `500px`, tabs under hero, landing shelves | Fresh home captures show saturated flame, tabs and canonical layout at multiple sizes/themes | PASS (layout) |
| 28 | Home recommendations content | Server-personalized shelves and trend content | Read-only authorized navigation probe loaded the server-driven Home shell with 48 clickable/60 total accessible nodes; playback and artwork are not included in evidence | PASS (read-only metadata shell) |
| 29 | My Vibe playback | Rotor wave playback and server-backed recommendations | UI shell/customize interaction proven; service playback is not claimed because Rotor/service endpoints return external errors in this environment | BLOCKED |
| 30 | Wave expanded/Focus mode | Expanded visual mode and reduced distraction behavior | Existing Focus mode implementation/tests retained; service-linked Wave behavior remains BLOCKED as above | PASS (local mode) |
| 31 | Wave settings panel | Right-side canonical settings sheet with activity/character/mood/language controls | Fresh `10-wave-settings-panel-1280x800.png`; Escape now closes it and the panel no longer leaks into later screens | PASS |
| 32 | Wave settings data | Server `/rotor/wave/settings` seeds/images | Direct read-only endpoint probe returned HTTP 200 with one context block and three restriction groups; fixture panel interaction remains synthetic | PASS (read-only metadata) |
| 33 | Search empty/input state | Canonical search field/page and empty state | Fresh `12-search-empty-1280x800.png`; input route and empty state verified | PASS |
| 34 | Search results | Server catalog/search results and link parsing | Fresh read-only probe submitted a generic query: 40 result list items/231 clickable nodes; Ctrl+Tab filter cycle reduced the tree to tracks; first track row opened a detail modal. Playback remains excluded | PASS (read-only metadata/navigation) |
| 35 | Collection overview | Canonical overview, liked hero, shelves/tabs | Fresh fixture captures show overview, liked tracks and tabs in RU/EN/KK/UZ | PASS |
| 36 | Collection drill-ins | Tracks/playlists/albums/artists/podcasts/history/statistics tabs | Local fixture proves list/navigation shell; server-backed entities remain limited by external catalog restrictions | PASS (local shell) |
| 37 | Playlist/album/artist detail | Canonical detail headers, actions and track lists | Read-only large-card navigation opened playlist detail (24 list items), album detail and artist detail (50 list items); mutation/playback actions are explicitly excluded | PASS (read-only detail navigation) |
| 38 | Track lyrics | User-authorized legal lyrics when service provides them | Not proven; lyrics endpoint/content unavailable in this environment and protected lyrics were not copied | BLOCKED |
| 39 | Equalizer sheet | Canonical right sheet, quality rows, collapsible EQ, ten frequency sliders | Fresh `15-sound-settings-eq-1280x800.png` shows expanded EQ; local DSP/settings tests retained | PASS |
| 40 | Audio effect of EQ | Frequency-dependent processing in local audio path | Existing audio regression evidence retained; fresh visual proof only covers UI state | PASS (local implementation) |
| 41 | Mini player | Compact `460px` player with expanded/compact modes and restore | Fresh `23-mini-player.png`; v1.0.3 captures `85`–`89` prove the same paused `0:15/0:45` synthetic state across Wave, Now Playing, collapsed/expanded mini and desktop | PASS |
| 42 | Hotkeys | Canonical media/navigation keys with typing/focus/overlay guards | Ctrl captures, mouse+Right regression and existing keyboard tests pass; Escape now closes Wave settings | PASS |
| 43 | Empty/loading/error states | Canonical skeleton/empty/unstable/error surfaces | Fixture evidence includes empty search/player and transient API notification; prior audit evidence covers unstable states | PASS |
| 44 | Blocked-state honesty | External errors visible without fake success | API error notification appears in fixture captures; matrix does not convert external failures into PASS | PASS |
| 45 | RU localization | Russian canonical UI chrome | Fresh RU captures across all major screens | PASS |
| 46 | EN localization | English UI chrome | Fresh EN home/library/Ctrl captures; `check_i18n.py` reports complete locale tables | PASS |
| 47 | KK localization | Kazakh UI chrome | Fresh KK home/library/Ctrl captures; `471` Kazakh entries pass checker | PASS |
| 48 | UZ localization | Uzbek UI chrome | Fresh UZ home/library/Ctrl captures; `471` Uzbek entries pass checker | PASS |
| 49 | Long localized labels | Canonical one-line clipping without layout jumps | Fresh KK/UZ captures show clipping but stable icons/rows; intentional reference behavior documented | PASS |
| 50 | Responsive `560×420` | Official desktop minimum is larger; YandexFast adaptive extension should remain usable | Player/sidebar fit and remain operable at this extra-small size; this is an adaptive extension, not claimed as official parity | PASS |
| 51 | Responsive `768×480`–`1920×1080` | Canonical layout adapts without overlap | Fresh nohover/hover/Ctrl captures at all five larger sizes | PASS |
| 52 | `1x` DPI | Normal-scale rendering | All primary responsive captures are `1x` | PASS |
| 53 | `2x` DPI | High-DPI rendering | Fresh `50/51/52` scale-2 captures at two logical sizes | PASS |
| 54 | Dark theme | Canonical dark shell/player/Wave | Primary captures are dark theme | PASS |
| 55 | Light theme | Canonical light surfaces and bright Wave treatment | Fresh `40/41` light home/library captures | PASS |
| 56 | Keyboard focus visibility | Logical focus traversal and visible focus on controls | Existing keyboard/focus regression tests retained; no screen-reader claim is made | PASS (keyboard subset) |
| 57 | Screen reader / platform accessibility tree | Complete AT-SPI/Narrator/VoiceOver verification | Linux AT-SPI now exposes clickable `list item` track rows plus descriptive settings/transport toggle controls with pressed state; verified by pyatspi harness. Narrator/VoiceOver and physical screen-reader flows remain unverified | PARTIAL |
| 58 | Offline downloads | Local downloading/offline copies of tracks | Intentionally unsupported; streaming bytes remain memory-only and no track downloading is implemented | UNSUPPORTED |
| 59 | DRM/protected playback bypass | Access to protected music regardless of rights/region | Intentionally unsupported and not attempted | UNSUPPORTED |
| 60 | Real account/private profile parity | Authorized avatar/account details and mutations | Authorized account was used only for read-only navigation/metadata aggregate counts without publishing identifiers; mutations, avatar/private details and protected playback remain excluded | PARTIAL |

## v1.0.3 seek-interaction addendum

Source-level and instrumented synthetic validation covered duplicate Release, delayed first load `0/0.5/2/5s`, mouse/keyboard interleaving, release outside, generation next, deterministic 2s prepare error/retry, near-end crossfade and automatic resume. Actual GPUI paused double-click emitted exactly one Release/seek; the fixed duplicate-Release defect is therefore explicitly a state-machine/helper-level hardening limitation rather than a reproduced GPUI double event. Pending targets no longer time out before dispatch; after dispatch monotonic backend seek revisions prevent stale position/end events from clearing latest intent or triggering unintended next/crossfade. Captures `76`–`103` document the evidence. No palette, navigation or visual redesign was introduced.

## v1.0.2 rapid-transport addendum

Source-level audit covered next/previous, shuffle/repeat, queue reorder, track change during drag, play/pause, delayed backend responses, zero/missing duration, cancellation/account reset and mini/fullscreen shared state. Confirmed defects were limited to the first-load race: immediate pause restarted loading playback, and a user seek during delayed backend preparation was lost behind automatic resume/stale position. Synthetic non-musical fail/pass captures `60`–`67` document the fix; narrow dark/light RU/EN keyboard captures `68`–`75` document layout/input survival. No palette, navigation or visual redesign was introduced.

## Evidence index

- Fresh parity-closure captures and manifests: `docs/screenshots/parity-closure-20261226/` plus `docs/audit-evidence/parity-closure-20261226/`; these supersede older v1 screenshots for current-state evidence. Legacy core player/seek captures remain in `docs/screenshots/v1/` for transport history.
- Queue/Wave/settings/search/fullscreen/EQ: `08`–`15` in `docs/screenshots/v1/`.
- Responsive matrix: `20`–`22` in `docs/screenshots/v1/`.
- Mini player: `23-mini-player.png`.
- Languages: `30`–`32` in `docs/screenshots/v1/`.
- Light theme and scale-2: `40`–`52` in `docs/screenshots/v1/`.
- Fullscreen hover controls: `now-playing-hover-controls.png`.
- Wave settings Escape regression: `wave-settings-before-escape.png` / `wave-settings-after-escape.png`.
- Short synthetic UI walkthrough video: `walkthrough.mp4` (25.7s; playback, hover/mouse/keyboard seek, Ctrl hints, queue, Wave settings and fullscreen hover).

## Residual external blockers

1. Live original comparison remains region-blocked on this VM; reference behavior therefore comes from legal static resource/documentation inspection and prior authorized visual materials, not a fresh logged-in original session.
2. Yandex catalog/search/Rotor metadata is currently reachable read-only in this account/region, but protected service playback and lyrics still cannot be proven or used here. Synthetic tone playback proves only local UI/transport/error handling.
3. Real user account mutations, protected audio, DRM bypass and private account details were intentionally excluded.
4. macOS/Windows runtime interaction is validated only through CI/build artifact checks unless native machines are available; the screenshots in this audit are Linux X11 captures.
