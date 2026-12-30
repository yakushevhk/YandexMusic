# P0–P3 before/after repair matrix

Baseline evidence: `../../baseline/runtime/interaction-audit/inventory.json` (197 rows — 188 PASS, 4 FAIL, 5 BLOCKED, generated before the schema-2 fixture transition). Final evidence: `../runtime-final7/interaction-audit/inventory-corrected.json` (216 rows — 214 PASS, 0 FAIL, 1 BLOCKED, 1 PARTIAL), plus error/security/audio/benchmark matrices. Rows explicitly blocked by service/platform boundaries are not counted as fixed.

| Priority | Baseline defect/gap | Final result | Fresh evidence |
|---|---|---|---|
| P0 | Playlist row heart/reorder/remove clicks missed because decorative icons had no real hit target (baseline rows 124/126/128 FAIL) | Fixed with nested fixed hit-target buttons and drag grips | final rows 123–130 PASS |
| P0 | Playlist export showed a visible blocked error and wrote nothing (baseline rows 123/189) | Implemented JSON/CSV/TXT export with atomic writes | final rows 131/207 PASS; persisted file assertions in audit |
| P0 | Playlist import control/file roundtrip absent (baseline row 188) | Implemented validated JSON import roundtrip and safe fixture-file picking | final rows 132–134 PASS; security matrix 6/6 |
| P0 | No restart persistence of user/player/playlist state | Implemented capped atomic non-secret local state restore; corrupt/non-regular state visibly rejected | final state-persistence rows 214–216 PASS |
| P0 | Local WAV import absent/unsafe | Implemented validated regular-file WAV import, generated `state:` leaves, path/symlink/oversize/invalid rejection | security matrix 6/6; final import row PASS |
| P0 | Ctrl+K command palette was unreachable while a text field had focus | Fixed root-level masked key routing without breaking normal text input | final keyboard rows and focused-field regression test PASS |
| P1 | No right-click/context menu actions on track/queue/playlist rows | Implemented `on_right_click` menus with play next/add queue/like/reorder/remove/close | final playlist/queue rows PASS |
| P1 | Queue/playlist pointer drag reorder absent | Implemented `on_drag` with row threshold plus click/keyboard-accessible ↑/↓ alternatives | final rows PASS; drag verifier checks exact adjacent swap |
| P1 | Foreign/read-only playlist permissions absent | Implemented schema-2 `readonly` enforcement: browse/play/export allowed, mutation rejected | model tests + final physical rows PASS |
| P1 | Delete playlist lacked confirmation/undo semantics | Implemented explicit confirmation and undoable local delete where fixture ownership permits | final playlist-detail rows PASS |
| P1 | Command palette filtering was ASCII/case fragile | Implemented Unicode lowercase matching; Cyrillic `чарт` physically filters to `Чарт` | final-keyboard evidence and ui test PASS |
| P1 | Miniplayer/now-playing compact surface incomplete | Implemented compact in-window miniplayer with working transport and close/restore | final shell/player rows PASS |
| P2 | Search had no real suggestion surface coverage in earlier audit | Implemented deterministic fixture suggestions with latest-response guard and physical coverage | final search rows PASS except URL/import link PARTIAL |
| P2 | Playback speed absent | Implemented 0.75×/1×/1.25×/1.5× local PCM resampling and persistence | settings/player rows PASS |
| P2 | Equalizer/crossfade controls risked being fake | Exposed honest unsupported states instead of fake sliders/toggle DSP | final settings rows PASS; parity matrix marks unsupported |
| P2 | Light theme had black triangular artifacts outside rounded panel/player corners | Fixed with four tiny `paint_rect` backing marks, avoiding a full-panel overdraw layer | final visual captures after correction |
| P2 | KK/UZ absent | Implemented core-chrome KK/UZ with English fallback, physically smoke-tested | final locale rows PASS; full localization remains partial |
| P3 | Search/filter long strings and compact layouts fragile | Long-query, 600×520 rail, 1024/1280/1440 responsive rows pass | final responsive/search rows PASS |
| P3 | Benchmark methodology initially measured empty baseline/suggestions | Corrected schema-1 baseline conversion and debounced-result template; invalid pass explicitly superseded | benchmark-final raw/summary |
| P3 | Playing CPU origin unclear | Thread profiled: dominated by lavapipe full-frame rasterization, not audio spin | benchmark/playback-thread-profile.json |

## Still not fixed because external contracts/platforms are missing

- Protected lyrics/streams and live Yandex Music catalog: BLOCKED, no unauthorized endpoint replay or protected content.
- Official original visual reference: BLOCKED by regional unavailability screen.
- Fresh Rust runtime/pixel comparison: BLOCKED because exact main does not compile here and release v1.0.3 renders blank.
- True DSP equalizer/crossfade/time-stretch, media-key integration, macOS/Windows validation, fractional-scale HiDPI, viewport-recycling virtualization.
