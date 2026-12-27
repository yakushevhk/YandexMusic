# Owner acceptance audit — 2026-12-27

Scope: `OWNER-FULL-AUDIT-YANDEXMUSIC-1227-1751`, executed after the completed DAY/manual-all-controls and visual-edge stages without resetting earlier work. This report distinguishes direct evidence from inherited historical claims and intentionally does not claim protected commercial music playback.

## Exact source/environment verification

- Branch: `devin/1798320000-second-polish` (`yakushevhk/YandexMusic`, PR #15).
- Verified pre-gate local/remote HEAD: `8d493566e3afa2f35ff01af6705cac91bd0a0251`; local and remote were equal before the owner-gate edits.
- Baseline before this gate at public PR15 `6ca9d5f`: 127/127 tests and CI 3/3 PASS (historical verified baseline, not reused as the result of this build).
- Owner-gate build under test: Linux x86_64 release binary SHA256 `8440e9ecc886159fb3c7149539db4c943a15b9130c0dc7911c7d133bc00d8f8c`, size `69,161,712` bytes.
- Host: Linux `devin-box 6.8.0-1060-aws x86_64`, X11 `:0`, Rust/Cargo `1.101.0`; no `/dev/snd` physical output device and no switchable physical output device.
- Validation package: tar SHA256 `cf744c9206bfd8798395b5644bbb49416309b5e790cc7c7d4892169f5b2b291c`, size `26,466,662` bytes. Extracted binary SHA256 matched the release binary above.

All interactive evidence used the real native GPUI application on X11 with physical mouse/keyboard injection and AT-SPI. Metadata, artwork and audio were deterministic local generated fixtures: non-musical WAV tones and generic generated covers. No real-account mutation, external protected playback/download/recording/reconstruction, credential copying, cookies, protected artwork/lyrics, geo bypass, deploy, merge, force-push or paid resource was used.

## P0/P1/P2 findings and before/after proof

| Priority | Item / file:line | Before | After / proof |
|---|---|---|---|
| P0 | Compact-resize focus restoration, `src/app.rs:2530`, `src/app.rs:8545`, `src/app.rs:31263-31272`, `src/app.rs:31369-31373` | Real defect: after compacting, keyboard navigation could stay stranded on a removed control; compact Chart/Settings remained on Home | `resize_focus_restore_pending` restores root focus only when the previously focused node is no longer rendered; before/after captures in `focus-resize-regression/` and final geometry/control matrices PASS |
| P0 | Bounded player command/event queues, `src/player.rs:968-969`, `src/player.rs:1006-1107` | Unbounded worker channels and ignored send failure could hide worker death or stale seek acknowledgements | capacity `64` commands / `128` events; latest-wins volume/seek coalescing preserves transport causality; terminal close refusals and worker join are explicit |
| P0 | Player transport regressions, `src/player.rs:2007-2095`, progressive tests `src/player.rs:2163-2585` | No direct regression proof for bursts, stale ack, range restart/truncation/memory cap | unit regressions cover latest-wins, closed-queue refusal/zero seek ack, prompt drop/join, event coalescing, range restart/recovery, stale-byte rejection, truncated EOF and memory cap |
| P0 | Playback error/reconnect | Malformed local audio had no dedicated physical UI proof in the earlier owner gate | `playback-recovery/`: malformed generated WAV surfaces truthful error `Не удалось декодировать аудио: The format of the data has not been recognized.`; restored WAV then reaches position `2.215s`; 2/2 PASS |
| P1 | UX geometry/reference comparison by screen | Earlier evidence was control-focused, not a same-scenario screen geometry matrix | `geometry/`: player, home, Wave/mixes-adjacent surface, library, search, artists, playlist, queue, onboarding, settings, chart/stations in dark/light at 1024/1440/compact; 64/64 PASS |
| P1 | Locale/responsive behavior | Prior locale matrix used 900/1120/1440 and weaker route assertions | `locale/`: RU/EN/KK/UZ × dark/light × compact 600/1024/1440, physical search/library clicks, localized placeholder/overview assertions; 88/88 PASS |
| P1 | Source-to-runtime inventory | Manual rows alone did not prove exhaustive source control mapping | `all-controls/ui-inventory.json/md`: 16 pages, 44 actions, 171 button-like sites, 10 input states, 3 slider states; 131 exact PASS mappings, dynamic/source-only rows explicitly reviewable |
| P1 | Performance/resource behavior | Needed fresh post-fix numbers rather than inherited DAY baseline | fresh 1-vs-1000-row probes on exact binary; raw values below |
| P2 | Real package launch | Build success alone is not package proof | extracted tar binary launched a real X11 window in `1.422s` and reached the synthetic fixture shell; 2/2 PASS |
| P2 | Docs/evidence reconciliation | READY_MATRIX and older reports contained historical statuses | README/READY_MATRIX/DAY audit now point to this owner matrix while preserving historical labels rather than rewriting them |

## Static gates on the tested source

Fresh owner-gate commands, not inherited baseline: `cargo fmt --check` PASS; `python3 scripts/check_i18n.py` PASS (`410` translated UI strings, `502` Kazakh entries, `502` Uzbek entries); `cargo test --locked` **145 passed / 0 failed**; `cargo clippy --all-targets --locked -- -D warnings` PASS; `cargo build --locked` PASS; `bash -n scripts/*.sh` PASS. Raw log: `docs/audit-evidence/owner-acceptance-20261227/static-gates-final.log`.

## Result summary

| Evidence set | Result | Scope |
|---|---:|---|
| Full physical all-controls matrix | **254 PASS / 6 BLOCKED / 2 UNSUPPORTED / 0 FAIL/PARTIAL** of 262 rows | shell, search, library, player, settings, keyboard, modals, menus, queue, resize, offline/connectivity fixtures |
| UX geometry/reference matrix | **64 PASS / 0 FAIL** of 64 rows | dark/light × 1024/1440/compact screen geometry and user journeys |
| Locale visual matrix | **88 PASS / 0 FAIL** of 88 rows | RU/EN/KK/UZ × dark/light × 600/1024/1440 physical route checks |
| Playback error/reconnect | **2 PASS / 0 FAIL** | malformed generated WAV error, restored generated WAV recovery |
| Package launch | **2 PASS / 0 FAIL** | extracted validation tar binary maps window and reaches fixture shell |
| Performance probes | **PASS** for 1-row and 1000-row scenarios | raw measurements below |

The source inventory is intentionally more nuanced than the row total: 131 controls have direct PASS row mappings; 31 are dynamic/source-only review entries; 7 are external BLOCKED mappings; 1 is platform UNSUPPORTED; 1 route-level PARTIAL remains. These are not silently converted into passes.

## Screen-level UX comparison

Reference provenance: canonical geometry/typography/color facts came from legal clean-room inspection of publicly distributed desktop resources/documentation and the existing public nonprotected reference notes in `docs/UI_PARITY_AUDIT.md`. A live authorized official-client visual comparison is still region-blocked on this host; no geo bypass was attempted. Therefore this is a canonical-reference conformance audit, **not** a claim of exact live visual parity.

| Surface | Canonical/reference facts checked | Owner evidence |
|---|---|---|
| Shell/navigation | sidebar `204px` expanded / `72px` collapsed; nav row `192×48`, radius/padding/icon spacing; intentional clipped long labels with tooltip/accessibility naming | exact geometry rows PASS; nav-tooltip evidence PASS |
| Player | `80px` full-width bottom player; one canonical timeline; elapsed/duration labels; focus/keyboard seek; compact/fullscreen/mini states | player geometry and physical transport rows PASS |
| Home/Wave/mixes-adjacent surface | desktop hero `56vh` minimum `500px`; compact adaptive height; flame/hero remains within viewport without consuming the whole fold | home/Wave captures PASS at 1024/1440/600; standalone commercial Mixes service is not claimed |
| Library/playlists | overview, tabs, filter/sort, deterministic album/artist/playlist detail, rename/reorder/remove, back/forward | library/playlist/artist/queue journeys PASS in full matrix and geometry matrix |
| Search | localized input, suggestions/results ownership, filter-specific empty/loading/error/offline states, keyboard routing | search rows PASS; immediate stale-chip and false-empty regressions already fixed and included in the final physical matrix |
| Queue | fullscreen overlay, `56px` rows, current/next grouping, selection/reorder/remove/clear/keyboard queue actions | queue rows PASS |
| Onboarding/settings | dialogs/modals, visible close controls, settings toggles/choices/sliders, cache/diagnostics harmless local fixture actions | geometry and settings rows PASS |
| Typography/color | label-s `13/18` reference facts, theme foreground/panel semantic colors, notification contrast | dark/light captures PASS; computed notification contrast dark `13.879:1`, light `15.970:1` |
| Focus/keyboard | Tab/Shift+Tab traversal, modifier hotkeys, arrows/editing separation, focus return after dialogs/menus/resize | keyboard rows PASS; compact-resize defect fixed and proven before/after |

Screens captured for the geometry pass include home, Wave, library, search, chart, settings, stations, local-tone player, play queue, playlist detail, artist detail and onboarding at `1024×800`, `1440×900`, and compact `600×520` in both themes. The locale pass additionally captures home/search/library at `600/1024/1440×800` for RU/EN/KK/UZ in both themes.

## Individual non-pass boundaries

These rows were checked individually in the final matrix rather than being hidden or marked as fake passes:

| Row | Status | Exact reason |
|---|---|---|
| P021 wave refresh Rotor streaming | BLOCKED | Rotor session/stream is external service behavior; only safe click/no-crash shell evidence is permitted |
| P046 tray tooltip | UNSUPPORTED | tray tooltip unavailable in this headless VM; in-app nav tooltip is separately PASS |
| P128 real catalog object mutation | BLOCKED | real-account mutation is forbidden; loopback synthetic writes were tested instead |
| P170 mini lyrics control | BLOCKED | synced lyrics require protected service content; control presence evidence exists, protected lyrics were not opened |
| P176 protected streaming parity | BLOCKED | protected music streaming/downloading is forbidden; deterministic synthetic WAV covers transport behavior |
| P180 physical output-device loss/switch | BLOCKED | Linux VM has no `/dev/snd` or switchable physical audio device; CI compile is not device evidence |
| P259 Ctrl+T track radio | BLOCKED | no authorized radio session; external protected streaming forbidden |
| P262 physical OS media keys | UNSUPPORTED | headless VM cannot inject physical multimedia keys; Linux MPRIS metadata/status/PlayPause separately PASS |

Route-level honest limitations remain: Wave/Stations are **PARTIAL** for service streaming depth even though their deterministic metadata/navigation surfaces pass; `ConcertDetail` remains **UNSUPPORTED** in the deterministic fixture harness; synced lyrics are **BLOCKED** by protected content. The subsequent bounded [OWNER_AUDIT_2030_2026-12-27.md](OWNER_AUDIT_2030_2026-12-27.md) directly closes the deterministic synthetic `/mixes` instance of `BlockEntities`; arbitrary non-fixture service block permutations are still not claimed.

## Fresh performance measurements

Method: Linux X11 software-rendering VM; synthetic non-musical fixture; `/proc` RSS/PSS sampled every 200 ms; CPU is percent of one logical core; input latency includes X11 capture/AT-SPI overhead and is an upper bound. These are not Windows/macOS or hardware-GPU numbers.

| Metric | 1 fixture row | 1000 fixture rows |
|---|---:|---:|
| startup to mapped window, s | 1.226 | 1.224 |
| home idle RSS/PSS, MiB | 199.7/153.6 | 201.4/155.4 |
| home idle CPU, % one core | 0.79 | 1.00 |
| navigation input latency p50/p95/max, ms | 93.5/154.7/154.7 | 151.1/242.8/242.8 |
| library scroll input-capture p50/p95/max, ms | n/a — one row is not scrollable | 214/219/219 |
| scroll CPU, % one core | 40.1 input/repaint cost | 45.8 |
| scroll peak RSS/PSS, MiB | 204.7/157.1 | 223.4/175.7 |
| playback position after start, s | 2.08 | 2.215 |
| playing RSS/PSS, MiB | 207.5/159.8 | 227.0/179.3 |
| playing CPU, % one core | 5.17 | 5.16 |
| paused CPU, % one core | 0.99 | 1.19 |
| 32-volume-key burst dispatch/settle, ms | 1664/1716 | 1748/1809 |
| burst final volume | 100.0 | 100.0 |
| peak observed RSS/PSS, MiB | 207.6/159.9 | 227.1/179.4 |

Interpretation is deliberately narrow: this fixture shows bounded local UI/transport behavior and an RSS increase of about 20 MiB from 1 to 1000 rows. It does not prove production service-scale memory/CPU because rows and artwork are synthetic local fixtures.

## Package validation

The extracted validation tar binary launched successfully with isolated fixture configuration:

- startup to mapped X11 window: `1.422s`;
- binary SHA256: `8440e9ecc886159fb3c7149539db4c943a15b9130c0dc7911c7d133bc00d8f8c`;
- package tar SHA256: `cf744c9206bfd8798395b5644bbb49416309b5e790cc7c7d4892169f5b2b291c`;
- result: 2/2 PASS.

The tar is a validation artifact, not a published release.

## Evidence index

- Full matrix and 247 captures: `docs/audit-evidence/owner-acceptance-20261227/all-controls/`
- Source/runtime inventory: `docs/audit-evidence/owner-acceptance-20261227/all-controls/ui-inventory.md`
- Geometry/reference matrix and captures: `docs/audit-evidence/owner-acceptance-20261227/geometry/`
- Compact focus before/after regression evidence: `docs/audit-evidence/owner-acceptance-20261227/focus-resize-regression/`
- Locale matrix and captures: `docs/audit-evidence/owner-acceptance-20261227/locale/locale-visual-matrix.md`
- Playback error/reconnect: `docs/audit-evidence/owner-acceptance-20261227/playback-recovery/playback-recovery-matrix.md`
- Performance raw JSON/logs: `docs/audit-evidence/owner-acceptance-20261227/performance-1/` and `performance-1000/`
- Package launch evidence/checksums: `docs/audit-evidence/owner-acceptance-20261227/package-launch/`
- Host/toolchain facts: `docs/audit-evidence/owner-acceptance-20261227/environment.txt`

## Remaining honest limitations

- No commercial/protected music playback, lyrics, downloading, streaming or reconstruction is claimed.
- No real-account mutation or service write was performed; write behavior is loopback-only synthetic fixture evidence.
- Live official-client comparison remains region-blocked; canonical public/clean-room reference facts were used instead and exact live parity is not claimed.
- Windows/macOS interactive GUI, VoiceOver/Narrator, physical media keys and physical audio-device switching remain unverified on this Linux VM; CI builds are not GUI evidence.
- Linux AT-SPI evidence is not a complete screen-reader certification.
- Performance numbers are Linux software-rendering fixture upper bounds, not production/hardware-GPU measurements.
