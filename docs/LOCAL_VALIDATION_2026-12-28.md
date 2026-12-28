# LOCAL VALIDATION — owner clarification 2026-12-28

## Scope and verdict

This report is the local-machine validation required by `OWNER-LOCAL-VALIDATION-1228-0334`. It does **not** use GitHub Actions as evidence for local correctness: hosted CI is tracked separately after push and is not claimed as a local PASS here. All build, lint, test, source-audit, package-smoke, screenshot and end-to-end evidence below was produced on this Devin VM with loopback-only synthetic fixtures, generated non-musical WAVs and isolated config/cache directories.

Current verdict: **LOCAL GATES GREEN on the pre-commit candidate working tree** — full physical matrix 254 PASS / 6 BLOCKED / 2 UNSUPPORTED / 0 FAIL/PARTIAL, 147/147 tests, clippy/fmt/i18n/shell/Python/release build/package/playback/performance and clean-copy reproducible validation all PASS. Integration preconditions are recorded below; exact post-push SHA/zero-diff verification belongs in the PR description and final session report because a commit cannot self-reference its own SHA. Hosted CI is not used as a local gate.

## Exact source and binary identity

Validation was performed on the pre-commit working tree that is intended to be committed byte-for-byte as the candidate. Raw logs record the pre-existing base HEAD `fbff2fa293b8d9b9308f35719425e9fe30089440`; after commit, the candidate SHA and the zero-diff verification are recorded in the integration section below.

| Item | Value |
|---|---|
| repository | `/home/ubuntu/repos/YandexMusic` |
| branch | `devin/1798320000-second-polish` |
| base HEAD before local changes | `fbff2fa293b8d9b9308f35719425e9fe30089440` |
| final local release binary SHA-256 | `f323c785bda63ebd953d6df1e0aff3d2d0cfe2c009a829b6a554ee886db7574d` |
| final local release binary size | `68,746,864` bytes |
| build command | `cargo build --release --locked` |
| build result | PASS, exit 0, `1m20s` |

## zbus 5.19 transitive-chain reaudit

`zbus 5.x` cannot simply be deleted from this application graph. The exact reverse dependency tree for the locked candidate is preserved in `audit-evidence/local-validation-20261228/security/security-after-zbus5191.log`; required users include `accesskit_unix`/AT-SPI, `ashpd`/`oo7`, `ksni`/`tray-icon`, and `souvlaki`. The separate zbus 6 lineage is `notify-rust` and is locked to patched `6.9.0`.

A compatible patched 5.x release now exists: `zbus 5.19.1` and `zbus_macros 5.19.1`. The lockfile update was deliberately minimal: only those two versions/checksums and their internal dependency references changed; unrelated `windows-sys`/`getrandom` resolution-edge churn from the first broad update was reverted.

Independent upstream evidence:

- upstream tag `zbus-5.19.1` says the patch release exists specifically to fix `RUSTSEC-2026-0724` by ignoring unknown header fields and unknown flags;
- upstream diff `zbus-5.19.0..zbus-5.19.1` adds `FieldCode::Unknown`, spec-required skipping of unknown fields, unknown-flag handling, and regression tests;
- exact upstream command `cargo test -p zbus unknown --lib` passed **5/5** tests: unknown header fields, nested unknown fields, handles in unknown fields, unknown flags, and early-FD unknown-field handling;
- the actual crates.io copy used by this lockfile contains the same `Unknown`/skip logic (`zbus5191-registry-inspect.log`).

### Important transparency: scanner metadata lag

`cargo audit` still exits 1 in the preserved raw output because the RustSec advisory database entry at validation time listed only `>=6.9.0` as patched. The upstream zbus maintainer's advisory-db PR [#3841](https://github.com/rustsec/advisory-db/pull/3841), which adds `5.19.1` to patched versions, was still open/unmerged when checked. This report does **not** hide that output and does **not** claim `cargo audit` is green. The security-relevant distinction is:

- the vulnerable code path itself is patched in the actual locked `zbus 5.19.1` source and covered by upstream regression tests;
- the remaining red scanner result is stale advisory metadata, not evidence that the locked crate still lacks the fix;
- unmaintained-crate warnings remain documented separately and have no fixed upgrade available.

## Exact six previously BLOCKED controls — reaudit result

Focused physical reaudit on exact binary `f323c785bda63ebd953d6df1e0aff3d2d0cfe2c009a829b6a554ee886db7574d`: **13 PASS / 0 FAIL** (7 local loopback rows plus 6 honest external/hardware BLOCKED rows). Matrix, raw log, AT-SPI snapshots and screenshots are copied under `audit-evidence/local-validation-20261228/blocked-controls/`.

The reaudit deliberately splits local client wiring from protected external service/hardware outcomes:

| Original row | Local result now | Still blocked/unsupported portion |
|---|---|---|
| Rotor/Wave streaming | loopback-only session creation, start, refresh, feedback and queue wiring physically exercised | real Rotor/service streaming remains BLOCKED |
| Ctrl+T track radio | physical Ctrl+T creates loopback session seeded by current synthetic track | real service radio metadata/stream remains BLOCKED |
| protected lyrics | original synthetic LRC fetched only from loopback; mini lyrics, fullscreen synced-lyrics panel, accessible lines and ±0.5s offsets physically exercised | protected service lyrics remain BLOCKED |
| real catalog mutation | no real account mutation performed | real service mutation remains BLOCKED |
| protected streaming parity | generated local WAV only | protected commercial streaming remains BLOCKED |
| output-device loss/switch | not simulated | physical hardware remains BLOCKED because VM has no `/dev/snd`; only a virtual Pulse sink exists |

## Fixed verified defects in this local-validation round

1. **Synthetic lyric text was invisible to AT-SPI in Lyrics and fullscreen Now Playing.** AccessKit `Role::Label` uses value semantics, so static rows now expose `.aria_value(...)`; fullscreen rows also have stable IDs. Evidence: physical synthetic lyric lines are accessible in mini/fullscreen lyric flows. Source: `src/app.rs:28142`, `src/app.rs:29011`, `src/app.rs:28866`.
2. **The wave loopback test hook was tightened.** The test-only bypass now requires both `YANDEXFAST_TEST_WAVE_LOOPBACK` and the already validated explicit queue-fixture loopback API override; a malformed/non-loopback `YANDEXFAST_TEST_API_BASE` cannot accidentally select the real service path. Source: `src/api.rs:42`-`64`, `src/app.rs:13136`-`13138`; regression test at `src/api.rs:4036`.
3. **Hover-only physical click reliability in the harness.** The mouse helper can settle after pointer arrival before clicking hover-revealed controls. This is a test-harness correction, not a product behavior change.
4. **Long-run virtualized settings input reliability in the harness.** Failed monolithic runs are preserved: three external-link rows intermittently missed. Investigation separated facts from inference: the virtualized settings tree reports large off-window scroll-plane coordinates, eight scroll batches were sometimes insufficient to bring the lower rows into the real viewport, and the old harness incorrectly treated mere extent existence as visible. For the cache row, the exact same physical coordinates passed in isolated probes; the monolithic miss is consistent with smooth-scroll hit-test settling, not a reproduced application defect. The harness now requires center-in-viewport visibility, allows 18 scroll batches for external rows, re-reads object extents immediately before clicking, raises/activates the window before input, falls back to physical Page Up/Down keys when scrolling stalls, and adds a short settle before side-effect-proving external clicks. Focused settings evidence is 48/48 PASS; diagnostic logs are in `harness-diagnostics/`.

## Local gate matrix

| Gate | Command | Result / exit | Raw log |
|---|---|---|---|
| fmt | `cargo fmt --check` | PASS / 0 | `gates/fmt.log` |
| Python compile | `python3 -m py_compile ...` | PASS / 0 | `gates/python-compile.log` |
| i18n | `python3 scripts/check_i18n.py` | PASS / 0 — 412 translated strings, 504 KK, 504 UZ | `gates/i18n.log` |
| shell syntax | `bash -n scripts/*.sh` | PASS / 0 | `gates/bash-syntax.log` |
| tests | `cargo test --locked` | PASS / 0 — 147/147 | `gates/test.log` |
| clippy | `cargo clippy --locked --all-targets -- -D warnings` | PASS / 0 | `gates/clippy.log` |
| release build | `cargo build --release --locked` | PASS / 0 | `gates/release-build.log` |
| dependency audit | `cargo audit` | exit 1 due stale RustSec metadata; documented, not hidden | `security/security-after-zbus5191.log` |
| sensitive literal scan | scoped Python scan of non-doc diff | PASS / 0 findings | `sensitive-diff-scan.log` |

## Physical/end-to-end evidence

| End-to-end gate | Result | Evidence |
|---|---|---|
| focused blocked-control reaudit | 13/13 rows PASS, zero failures; external/hardware rows remain explicitly BLOCKED | `blocked-controls/` |
| full physical all-controls matrix | 254 PASS / 6 BLOCKED / 2 UNSUPPORTED / 0 FAIL/PARTIAL of 262, exit 0 on exact binary | `all-controls/` |
| playback malformed/reconnect recovery | 2/2 PASS — malformed local fixture reports truthful decode error; restored generated WAV recovers to position 2.09s | `playback-recovery/` |
| extracted package launch smoke | 2/2 PASS — exact binary SHA `f323c785…7574d`, real X11 mapped startup 1.221s, fixture shell reached | `package-launch/` |
| source/control inventory | zero dynamic/source-only gaps; control evidence 167 PASS / 3 BLOCKED / 1 UNSUPPORTED of 171; matrix 254/6/2 | `ui-inventory.md`, `ui-inventory.json` |
| clean-copy reproducible validation | rsync clean copy, non-doc diff exact; fmt/tests/clippy/i18n/bash/Python/release build all exit 0; 147/147 tests; fresh release build 3m18s | `gates/clean-copy-validation.log` |


## Bounded performance/resource probe

Exact release binary, synthetic non-musical fixtures, Linux software-rendered VM; capture latency is explicitly an upper bound and not host GPU evidence.

| Fixture | Startup to mapped window | Home idle RSS/PSS / CPU | Library scroll | Playing RSS/PSS / CPU | Paused CPU | 32-key volume burst |
|---|---:|---:|---:|---:|---:|---:|
| 1 track | 1.288s | 199.6/152.0 MiB, 0.60% one core | no scroll-change samples in one-row fixture; peak 204.3/155.2 MiB, 35.35% during input/capture loop | 207.3/158.2 MiB, 4.38% | 1.00% | dispatch 1099ms, terminal 100% observed at 1145ms |
| 1000 tracks | 1.225s | 200.4/153.1 MiB, 0.60% one core | 7 capture-influenced samples p50 210ms / p95 221ms; peak 223.8/174.8 MiB, 40.05% | 227.3/178.3 MiB, 4.59% | 0.99% | dispatch 1294ms, terminal 100% observed at 1342ms |

Raw JSON/logs: `performance/1-track/`, `performance/1000-track/`.

## Artifact integrity

- Release binary: SHA-256 `f323c785bda63ebd953d6df1e0aff3d2d0cfe2c009a829b6a554ee886db7574d`, size `68,746,864` bytes.
- Evidence tree: 387 hashed files in `audit-evidence/local-validation-20261228/SHA256SUMS`.
- `SHA256SUMS` file itself: `bbd7f4dd682041631ee209d4a8900d8f197ef8e9d3315f4a12137cf7c33a6957`.

## Environment and honest platform limits

Linux `devin-box 6.8.0-1060-aws x86_64`, Rust/Cargo `1.101.0`, X11 display `2560x1920`, no `/dev/dri`, no `/dev/snd`, virtual Pulse sink only, `dbus-daemon 1.12.20`, no `dbus-broker`. Because dbus-daemon before 1.13 can pass unknown fields, the zbus issue could not be dismissed environmentally; the code-level patched dependency was required and is now used.

Windows/macOS native GUI, physical multimedia keys, physical output-device loss/switch, tray tooltip, VoiceOver/Narrator and real hardware audio remain outside the Linux VM evidence. They are not extrapolated.

## Integration decision

Pre-commit decision: **eligible for normal fast-forward main integration only if the final rechecks still pass**. The former zbus code-level blocker is remediated by locked upstream-patched `5.19.1`; the remaining red `cargo audit` line is the documented stale RustSec metadata lag above, not a hidden advisory or ignored scanner result. The six formerly blocked controls were reaudited: local client wiring passes with loopback fixtures, while protected-service/hardware portions remain explicit BLOCKED/UNSUPPORTED rather than release failures.

A commit cannot literally contain its own final SHA or post-push remote verification. Those exact values are therefore recorded in the PR description and final session report after the normal push. Before any main integration, latest `origin/main`, ancestry, exact scoped diff, branch protection, deployment triggers, sensitive-file scan and zero-diff candidate identity must be rechecked. No force push, branch-protection bypass, production deployment, billing change or external publication is permitted.
