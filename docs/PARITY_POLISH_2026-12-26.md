# YandexFast second manual polish audit — 2026-12-26

Документ фиксирует отдельный polish-pass `YANDEXMUSIC-SECOND-POLISH-DELAYED-0020` после завершения нормальных gates PR #14. Это не заявление о сервисном parity: protected streaming, lyrics, subscriptions, DRM, real-account mutations и live authorized official-client comparison остаются честно `BLOCKED`/`UNSUPPORTED`/`PARTIAL`.

## 1. Scope и compliance boundary

- Начальная точка: PR #14 уже прошёл обычные CI gates без bypass; этот pass выполнен на отдельной ветке `devin/1798320000-second-polish` обычными дополнительными коммитами, без force-push.
- Интерактивные проверки выполнялись в реально запущенном native Rust/GPUI приложении через physical X11 mouse/keyboard input (`xdotool`) и Linux AT-SPI state assertions (`pyatspi`). Статические mockup screenshots не использовались.
- Все state-changing player/playlist операции выполнялись только в isolated synthetic fixture: generated non-musical WAV tones, generated PNG artwork, local HTTP cover server, isolated config/cache и fixture-only token string. Эта строка не credential.
- Owner-authorized account credential оставался только в protected local store и не выводился, не копировался и не переносился. Real account не использовался для mutations или protected playback.
- Publication evidence содержит synthetic metadata/artwork или redacted auth surfaces; protected music, cover art, account identifiers, tokens и cookies не публикуются.

## 2. Manual matrix result

`python3 scripts/ui_polish_audit.py --phase all` прошёл финально без FAIL:

| Status | Count |
|---|---:|
| PASS | 145 |
| PARTIAL | 6 |
| BLOCKED | 6 |
| UNSUPPORTED | 5 |
| FAIL | 0 |
| Total | 162 |

Machine-readable matrix: [`manual/polish-matrix.json`](screenshots/second-polish-20261226/manual/polish-matrix.json) и [`manual/polish-matrix.md`](screenshots/second-polish-20261226/manual/polish-matrix.md). Каждая строка содержит screen, control, expected/observed, status и capture path.

Coverage по фазам:

| Phase | Фактический scope |
|---|---|
| shell | sidebar entries/dimensions, collapse/expand, все navigation entries, Chart/Stations keyboard entries, account menu, appearance light/dark luminance, command palette open/filter/activation, deterministic search error/retry/loading/offline-restored simulation, resizes `900/1120/1440×800`, tooltip limitation |
| library | все tabs, sort/filter empty/restore, podcast shelf filters, deterministic album/artist/podcast/playlist detail routes, back/forward, detail filter, inline rename, track modal, row/modal context menus, row focus/movement, Ctrl/Shift+Enter queue actions, fixture-local move/remove, real mutation boundary |
| player | synthetic playback start/pause/resume, physical drag seek, previous/next, shuffle/repeat/like/dislike pressed states, volume/mute, more/quality/EQ sheets, queue overlay, queue move/remove/context, fullscreen open/close/hover, mini player, Linux MPRIS, protected streaming/network buffering boundaries |
| settings | scrollable settings surface, EQ expansion/sliders, hotkeys/about dialogs, canonical switches, animation/quality/speed/EQ/crossfade/prefetch/UI-scale/audio-device/sleep choices, cache/history/diagnostics/update/release-notes actions, external-action boundaries, synthetic logout |
| keyboard | Ctrl+1…6, Ctrl+F, Ctrl+Tab, Space/K, arrows, volume variants, shuffle/repeat/mute/like, N/P, Ctrl+Q, W, Ctrl+Shift+M, row focus/context/queue shortcuts, service-dependent hotkey boundaries, Tab-order limitation |


## 2A. Night-closure focused follow-up — 2026-12-27

Focused follow-up `NIGHT-CLOSURE-yandexmusic-c23b946f` intentionally did not repeat the completed generic polish. It addressed only reproducible residual search/deep-link/fixture/navigation defects on the same PR branch. New deterministic evidence is stored in [`night-closure/`](audit-evidence/second-polish-20261226/night-closure/) with captures in [`night-closure/`](screenshots/second-polish-20261226/night-closure/).

Focused matrices:

| Matrix | PASS | PARTIAL | BLOCKED | UNSUPPORTED | FAIL | Total |
|---|---:|---:|---:|---:|---:|---:|
| deterministic shell refresh | 25 | 2 | 0 | 1 | 0 | 28 |
| focused search/deep-link closure | 17 | 1 | 0 | 0 | 0 | 18 |

Fixed residual defects:

| # | Defect | Fix and proof |
|---|---|---|
| N-D1 | Query edits invalidated generations but left old `search_error`/results visible after clear or one-character input | input changes now clear prior results/error/loading immediately; captures `search-03`/`search-04` PASS |
| N-D2 | Delayed query A could overwrite newer query B | query completion now requires generation + account epoch + exact query equality; delayed-A/newer-B capture PASS |
| N-D3 | A pending `550ms` debounce could force navigation back to Search after the user left | debounce additionally requires current `Page::Search`; navigate-away capture PASS and fake transport recorded no request |
| N-D4 | Suggestions completion ignored account epoch/query identity | suggestions use the same explicit completion predicate; synthetic logout/reconnect captures PASS |
| N-D5 | Track deep-link completion was unguarded and could clear newer loading or trigger playback after navigation/account switch | completion now requires generation + account epoch + navigation epoch; stale capture proves no playback, current capture proves explicit link still uses only local nonmusical fixture audio |
| N-D6 | Empty state tested all result types globally, leaving blank selected filters when only another type matched | filter-specific counts and localized empty states added for All/Tracks/Albums/Artists/Playlists/Books; Tracks/Albums keyboard-cycle captures PASS |
| N-D7 | Search error/retry/loading/offline rows depended on real external metadata failure | loopback-only `FakeMetadataServer` injects deterministic latency/error/empty/recovery/offline states and is gated behind explicit fixture env vars; shell rows are now PASS without external traffic |
| N-D8 | Bookmark/speed hotkeys could not be deterministically proven in the prior fixture | Ctrl+B bookmark and Ctrl+[/Ctrl+] speed are PASS on local synthetic podcast playback after explicit root focus. Automatic focus restoration after mouse-clicking a control remains PARTIAL and is not overclaimed |

The loopback override is accepted only when `YANDEXFAST_TEST_QUEUE_FIXTURE` is configured and `YANDEXFAST_TEST_API_BASE` is `127.0.0.1`/`localhost`; a normal user launch does not read this fixture path. No external metadata traffic, credentials, protected audio/artwork, real-account mutation or streaming was used.


## 2B. Search input-state follow-up — 2026-12-27

Second tightly scoped follow-up `NIGHT-CLOSURE-yandexmusic-53dcec5` verified and closed the two remaining acceptance gaps in the same search UI without general redesign. Evidence is in [`search-state/`](screenshots/second-polish-20261226/night-closure/search-state/) and machine-readable rows in [`search-state/`](audit-evidence/second-polish-20261226/night-closure/search-state/).

| Matrix | PASS | PARTIAL | BLOCKED | UNSUPPORTED | FAIL | Total |
|---|---:|---:|---:|---:|---:|---:|
| focused search input-state regression | 22 | 1 | 0 | 0 | 0 | 23 |

Residual fixes:

- Suggestions are cleared immediately when normalized input changes and are also bound to the originating query, suggestion generation and account epoch. Rendered chips and click handlers both reject stale ownership, so an old chip cannot overwrite a newer query even if a completion/click race occurs.
- Search now models empty, one-character, debouncing and paused/no-owner states explicitly. Before a debounced request fires, the UI shows an accessible debouncing state instead of the false `Nothing found` empty result; clear and one-character input show their own accessible states. Actual filter-specific empty states are still reserved for completed responses.
- Deterministic fake transport proved populated A chips, immediate A→B transition, delayed B success, delayed failure/retry without stale chips, clear/short-query states, navigate-away cancellation and synthetic account transition. The only remaining PARTIAL row is the previously documented GPUI focus-restoration limitation after mouse-clicking playback controls.

Fresh focused gates: `cargo fmt --check` PASS, i18n `399` strings/`487` KK/`487` UZ PASS, `cargo test --locked` `127/127` PASS, clippy `-D warnings` PASS, release build PASS.

## 3. Дефекты, найденные именно вторым polish-pass

| # | Дефект | Воспроизведение | Исправление | Repeat evidence |
|---|---|---|---|---|
| P-D1 | Appearance choice «Как в системе» инвертировал system light/dark state в controlled fixture | shell appearance submenu дал неправильную luminance/theme state | `appearance_light_for_target` теперь использует `target.unwrap_or(!system_dark)`; choices получили localized labels/`pressed` | unit test `system_appearance_choice_follows_system_darkness`; shell light/dark captures |
| P-D2 | После deferred close context-menu focus оставался на удалённом control; последующие `Ctrl+K`/global shortcuts терялись | shell harness после выбора theme не открывал command palette | render hook `restore_focus_after_context_menu` возвращает focus в root после close | shell command-palette rows PASS; player context-menu/fullscreen flow PASS |
| P-D3 | Nested queue/playlist move/drag controls propagated clicks into the parent row, из-за чего открывался accidental track modal/нарушался fullscreen flow | player/library harness: move control менял порядок, но дополнительно открывал modal | `cx.stop_propagation()` добавлен queue/playlist drag/move/remove и album-link handlers | before/after composite `before-after-context-menu-fullscreen.png`; queue/playlist move rows PASS |
| P-D4 | Synthetic fixture не имел deterministic object detail routes/pins/correct ownership/counts/covers, поэтому глубокие detail controls нельзя было проверить | album/artist/podcast cards вели к network error/loading или отсутствовали в fixture | добавлены local deterministic album/artist/podcast/playlist detail helpers, generated covers, uid `0`, pins и correct track counts | `library-detail-01/02/03` captures PASS |
| P-D5 | Fixture playlist rename/reorder/remove/like/dislike уходили в network rollback/error вместо local deterministic mutation | harness получал error toast и stale rows в isolated fixture | fixture-token branches выполняют local mutation/update revisions/counts без real API | rename/move/remove rows PASS |
| P-D6 | Многие selected/toggled states отсутствовали в AT-SPI, хотя visual state менялся | pyatspi не видел `pressed` у filters/transport/settings choices | `.toggled`/`.aria_toggled` добавлены для library/podcast/search/appearance/transport/detail/pin/settings controls; rows получили `aria_selected` | settings/keyboard matrices проверяют exact `pressed=False->True` / `True->False` |
| P-D7 | Hotkey dialog rows были пустыми/нечитаемыми для AT-SPI | snapshot содержал role/name without useful label | rows стали named `Role::ListItem` | settings hotkeys dialog PASS |
| P-D8 | Library back/forward controls исчезали после возврата на Collection, хотя history/forward stack существовал | detail Back возвращал Collection без forward control | navigation controls render for Library when history/forward nonempty | library back/forward rows PASS |
| P-D9 | Sleep timer selected state выводился из approximate remaining time и не различал exact choices надёжно | 15/30/60 choices не имели stable selected truth | app хранит exact `sleep_timer_minutes` и сбрасывает его при expiry/end-of-track | settings choices `15 мин`, `30 мин`, `60 мин`, `Без таймера` PASS |
| P-D10 | Synthetic fixture metadata incorrectly классифицировал music tones как nonempty content type `music`, из-за чего album detail filtering/counts были пустыми | diagnostic click открывал skeleton/loading album detail, `fixture_album_detail` не находил music tracks | harness теперь записывает empty content type для music и nonempty only для podcast/audiobook | final library album/artist/podcast detail rows PASS |

## 4. Что остаётся PARTIAL/BLOCKED/UNSUPPORTED

| Row/control | Status | Причина |
|---|---|---|
| Chart/Stations keyboard navigation | PARTIAL | pages expose accessible nodes/explicit state, но full upstream service navigation не доказана в fixture |
| Tooltips | UNSUPPORTED | Linux GPUI/AT-SPI exposes no tooltip nodes except tray; tray unsupported in headless VM |
| Real catalog mutation | BLOCKED | real account mutations explicitly forbidden; fixture mutations tested locally |
| Protected streaming parity | BLOCKED | protected streaming/downloading forbidden |
| Network buffering | BLOCKED | memory-backed local fixture starts too quickly; no network throttle control and no protected stream use |
| External file/browser actions | UNSUPPORTED in evidence run | clicking would leave controlled fixture; presence verified in accessibility tree |
| Ctrl+T radio | BLOCKED | no authorized radio session in fixture; protected streaming forbidden |
| Physical OS media keys | UNSUPPORTED | headless VM cannot inject hardware multimedia keys; Linux MPRIS PlayPause tested separately |
| Focus restoration after mouse-clicking controls | PARTIAL | deterministic bookmark/speed hotkeys pass after explicit root refocus, but GPUI focus remains on the clicked control and automatic global-hotkey focus restoration is not yet complete |
| Tab traversal | PARTIAL | representative focus paths verified; exhaustive every-control tab order remains manual visual PARTIAL |

## 5. Fresh evidence inventory

Current second-pass evidence lives in `docs/screenshots/second-polish-20261226/`:

- `manual/` — physical click/keyboard matrix captures by phase plus machine-readable matrix.
- `auth/` — redacted device-login fixture captures.
- `responsive-dark/` and `responsive-light/` — fresh `900/1120/1440×800` captures for home/wave/search/library/chart/stations/nonmusic/playlist-detail/queue/now-playing/settings in both supported themes.
- `before-after-context-menu-fullscreen.png` — matched before/after composite for the context-menu/focus/fullscreen defect.
- `night-closure/` — deterministic shell/search/deep-link/filter-empty/bookmark/speed captures from the focused follow-up.

Machine-readable evidence lives in `docs/audit-evidence/second-polish-20261226/`: per-phase harness manifests, core/auth/responsive manifests, final matrix JSON/Markdown and `night-closure/` focused matrices/package check.

## 6. Verification gates

| Gate | Result |
|---|---|
| `cargo fmt --check` | PASS |
| `python3 scripts/check_i18n.py` | PASS — `399` translated UI strings, `487` Kazakh entries, `487` Uzbek entries |
| `cargo test --locked` | PASS — `127 passed / 0 failed` |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo build --release --locked --bin yandexfast` | PASS |
| `git diff --check` | PASS |
| `bash -n scripts/*.sh` | PASS |
| Synthetic core UI/AT-SPI E2E | PASS — `17/17` checks |
| Synthetic auth UI E2E | PASS — `4/4` checks, redacted fixture-only captures |
| Responsive dark/light UI E2E | PASS — playback startup and width completion checks pass in both themes at `900/1120/1440×800` |
| Second physical manual polish matrix | PASS — `145 PASS / 6 PARTIAL / 6 BLOCKED / 5 UNSUPPORTED / 0 FAIL` across 162 rows |
| Night-closure deterministic shell matrix | PASS — `25 PASS / 2 PARTIAL / 1 UNSUPPORTED / 0 FAIL` across 28 rows |
| Night-closure focused search/deep-link matrix | PASS — `17 PASS / 1 PARTIAL / 0 FAIL` across 18 rows |
| Night-closure search input-state matrix | PASS — `22 PASS / 1 PARTIAL / 0 FAIL` across 23 rows |
| Linux package structure + SHA256 | PASS — archive `26,385,456` bytes, SHA256 `939761e7a7651c4682f58f066d484fc8f3916569631bcfc497fac56cb1c4e8e9` |
| `cargo audit` | PASS — exit `0`, no vulnerability findings, 8 unmaintained-dependency warnings across 898 locked crates |


## 7. Performance and package artifact

Fresh release-binary probe (`target/release/yandexfast`, synthetic non-musical fixture, Linux X11 software VM) passed. Machine-readable output: [`performance-manifest.json`](audit-evidence/second-polish-20261226/performance-manifest.json).

| Scenario | Result |
|---|---:|
| Startup to mapped X11 window | `1.257` seconds |
| Home idle | `206.1` MiB RSS / `159.2` MiB PSS / `1.20%` CPU of one core over 5 seconds |
| Library scroll burst | `220 ms` input-to-first-changed-capture upper bound; `207.3` MiB RSS / `160.3` MiB PSS / `52.41%` CPU of one core |
| Fixture playing | `217.2` MiB RSS / `168.5` MiB PSS / `5.57%` CPU of one core over 5 seconds |
| Fixture paused | `217.2` MiB RSS / `168.5` MiB PSS / `1.39%` CPU of one core over 5 seconds |

Linux validation archive was rebuilt from the same release binary. It contains `./yandexfast`, `./README.md`, `./LICENSE` and `./Inter-LICENSE.txt`; archive size `26,385,456` bytes, SHA256 `939761e7a7651c4682f58f066d484fc8f3916569631bcfc497fac56cb1c4e8e9`; binary size `68,976,624` bytes. This is a validation artifact, not a newly published release tag. `cargo audit` exited `0` with no vulnerability findings and 8 unmaintained-dependency warnings across 898 locked crates.


## 8. Visual comparison against official client

Live authorized official-client comparison remains **BLOCKED** on this VM: the legitimate official Linux client launches only to regional unavailability, and transferring owner credentials/cookies into it would violate the audit boundary. Therefore this pass does not fake pixel parity. Visual comparison uses legal clean-room/reference facts already documented in `UI_PARITY_AUDIT.md` plus matched synthetic captures of the real native app at `900/1120/1440×800` in dark/light. Differences that remain platform- or service-dependent are explicitly marked rather than hidden.

## 9. Exact limitations of evidence

- Synthetic non-musical fixtures prove local transport, queue, UI state, focus, accessibility and error surfaces only. They do not prove Yandex protected streaming.
- Linux X11 software rendering is the measured platform. macOS/Windows native interactive behavior and energy use are not inferred from these results.
- AT-SPI evidence is a Linux accessibility subset, not a complete Narrator/VoiceOver certification.
- Regional/service availability can change; read-only metadata success in the first closure probe is not a permanent service guarantee.
