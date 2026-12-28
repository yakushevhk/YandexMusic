# FINAL RELEASE AUDIT — YandexFast v1.0.3 candidate, 2026-12-28

## Вердикт

Кандидат прошёл bounded end-to-end release audit на Linux X11 с реальными physical mouse/keyboard interactions, synthetic loopback metadata/audio fixtures, generated non-musical media и isolated config/cache. В supported release scope нет unresolved `FAIL`; inventory больше не содержит `DYNAMIC-REVIEW`, `SOURCE-ONLY` или `PARTIAL` control rows.

**Main integration не выполняется в этой ревизии** из-за explicit owner stop condition: unresolved security advisory `RUSTSEC-2026-0724` в transitive `zbus 5.19.0`. Это не скрытый test failure и не functional regression; точная dependency chain и доступные remediation проверены ниже. Safe branch содержит весь audited candidate; force-push/deploy/publication не выполнялись.

> **Superseding local-validation update, 2026-12-28:** zbus `5.19.0` был заменён на upstream-patched `5.19.1`, exact six BLOCKED controls были re-audited, and current integration status is reported in [LOCAL_VALIDATION_2026-12-28.md](LOCAL_VALIDATION_2026-12-28.md). Этот файл сохраняет исходный audit snapshot; не используйте его dependency-blocker verdict без более нового local-validation report.

## Exact source and ancestry state

Проверка выполнялась в `/home/ubuntu/repos/YandexMusic`, branch `devin/1798320000-second-polish`.

- latest fetched `origin/main`: `4afbcc87286ccef0fb9e37e9c7bed7a129d4b078`
- prerequisite closure branch tip: `2f4aa8701afeb27e78615d2a1c59b4d97966ae73`
- pre-final public PR #15 tip: `326ce5d0132d9836e07770ee03f153679ee5f5a8`
- merge-base с main: `4afbcc87286ccef0fb9e37e9c7bed7a129d4b078`; candidate был `0 behind`, то есть integration conflict отсутствовал на момент проверки
- main и closure tip являются ancestors candidate; stack не был переписан
- PR #14 добавляет 5 prerequisite commits; PR #15 до final audit добавлял 16 commits
- audited implementation/evidence commit: `720e5af02435d27ccb05c82cee0e795685287cb6`; exact final branch SHA after the docs-only clean-clone follow-up is reported in the PR description and owner summary

`git diff origin/main...HEAD` перед final audit содержал 1698 paths: 1684 additions/14 modifications; 1371 binary evidence files; 1635 docs paths. Non-doc scope: `.gitignore`, `README.md`, `CHANGELOG.md`, 16 audit scripts и 5 Rust source files. После final audit commit `720e5af` scoped full diff составляет 2241 paths / `+150841/-702`: 2224 additions, 17 modifications; 2209 paths under `docs/` (1837 PNG, 269 JSON, 56 Markdown plus logs/checksums), 19 script paths, 5 Rust source files, workflow/package/licensing/docs metadata. Non-doc paths: 32. Это большой evidence-heavy stack, но не unrelated main work; generated release binaries, real credentials и protected service media в diff отсутствуют.

## Product capability/control inventory

Generated inventory: [ui-inventory.md](audit-evidence/final-release-20261228/ui-inventory.md), machine-readable [ui-inventory.json](audit-evidence/final-release-20261228/ui-inventory.json).

| Inventory dimension | Count |
|---|---:|
| pages/routes | 16 |
| keyboard actions | 44 |
| button-like source sites | 171 |
| input states | 10 |
| slider states | 3 |

Control evidence reconciliation:

| Status | Count |
|---|---:|
| PASS | 163 |
| BLOCKED | 7 |
| UNSUPPORTED | 1 |
| PARTIAL | 0 |
| DYNAMIC-REVIEW / SOURCE-ONLY | 0 |

The seven `BLOCKED` rows are explicit protected-service/account/network/audio-host limitations rather than hidden local UI gaps; the one `UNSUPPORTED` row is a platform/host capability limitation. They are listed row-by-row in the inventory instead of being folded into PASS.

Key runtime entrypoint references:

- route enum and navigation state: `src/app.rs:520`, `src/app.rs:546`
- root keyboard/focus actions: `src/app.rs:31335`–`31581`
- page dispatch: `src/app.rs:31277`, `src/app.rs:31469`
- settings body/advanced controls: `src/app.rs:29041`, `src/app.rs:29077`, `src/app.rs:29217`
- token removal retry logic/control: `src/app.rs:15535`, `src/app.rs:30280`
- updater checksum/max-size/platform-guard constants: `src/updater.rs:13`–`19`
- private token cap/write/load: `src/api.rs:3341`–`3408`
- bounded local store atomic private write: `src/local.rs:18`, `src/local.rs:353`–`396`
- player command/event capacities and coalescing: `src/player.rs:968`–`1183`
- command dispatch API/rejection semantics: `src/player.rs:1202`–`1331`
- output recovery loop and command consumption: `src/player.rs:1568`–`1964`
- progressive memory bound: `src/player.rs:28`
- loopback test API override restricted to explicit fixture + localhost: `src/api.rs:41`–`64`

## Acceptance matrix

Fresh exact-final Linux release binary evidence is under [docs/audit-evidence/final-release-20261228/](audit-evidence/final-release-20261228/). No protected music/lyrics/artwork, real account mutation, external provider write or network service was used.

| Gate | PASS | PARTIAL | FAIL | BLOCKED | UNSUPPORTED | Total / note |
|---|---:|---:|---:|---:|---:|---|
| full physical all-controls matrix | 254 | 0 | 0 | 6 | 2 | 262 rows |
| dynamic local controls matrix | 33 | 0 | 0 | 0 | 0 | 33 rows |
| token-removal retry matrix | 3 | 0 | 0 | 0 | 0 | isolated filesystem failure/recovery |
| locale visual matrix RU/EN/KK/UZ × dark/light | 112 | 0 | 0 | 0 | 0 | 112 rows, widths 900/1120/1280/1440 |
| geometry/reference matrix dark/light | 82 | 0 | 0 | 0 | 0 | 82 rows, widths 600/1024/1280/1440 |
| playback malformed/reconnect recovery | 2 | 0 | 0 | 0 | 0 | truthful malformed error + resumed generated WAV |
| extracted package launch | 2 | 0 | 0 | 0 | 0 | real X11 launch of validation tar binary |
| performance probe tracks=1 | 1 | 0 | 0 | 0 | 0 | PASS manifest |
| performance probe tracks=1000 | 1 | 0 | 0 | 0 | 0 | PASS manifest |
| Rust unit tests | 146 | 0 | 0 | 0 | 0 | `cargo test --locked` |
| fmt / clippy / i18n / shell / Python compile | 5 | 0 | 0 | 0 | 0 | all PASS |
| release build | 1 | 0 | 0 | 0 | 0 | `cargo build --release --locked` |
| dependency vulnerability audit | 0 | 0 | 0 | 1 | 0 | `zbus 5.19.0` RUSTSEC-2026-0724 unresolved upstream |

The all-controls matrix is exact-final because no runtime behavior changed after it except accessibility labels already present in that binary; the token-removal probe, locale, geometry, package, recovery and performance evidence were rerun/validated on the same final binary. Linux GUI evidence is real. Windows/macOS rows mean hosted build/lint/test validation only unless explicitly marked otherwise; native GUI/screen-reader/hardware-audio behavior is not extrapolated.

## Fixed defects in final audit

### 1. Unnamed vertical sliders in accessibility tree

Before: a direct AT-SPI probe found 13 slider nodes and 12 unnamed nodes when Equalizer was expanded; only a generic slider name existed. Screen-reader users could not distinguish volume, preamp, or the ten EQ bands.

After: exact final source exposes localized names for:

- ten frequency sliders: `src/app.rs:16724`–`16761`
- preamp slider: `src/app.rs:16782`–`16787`
- volume slider: `src/app.rs:31196`

Before/after evidence:

- before log: `audit-evidence/final-release-20261228/accessibility-sliders/names-before.log`
- after log: `audit-evidence/final-release-20261228/accessibility-sliders/names-after.log`
- physical vertical drag proof: 12/12 sliders changed values; final capture `audit-evidence/final-release-20261228/accessibility-sliders/drag/eq-slider-drag-final.png`
- RU/EN/KK/UZ localized volume-name proof: 4/4 PASS in `audit-evidence/final-release-20261228/accessibility-sliders/locales.log`

### 2. Token-removal retry evidence gap closed without changing runtime behavior

The remaining inventory `PARTIAL` was not a runtime defect; it lacked direct interactive proof. Final probe creates a directory where the isolated fixture token file should be, performs real Account→Logout mouse activation, proves the warning-only Retry control appears, uses keyboard focus+Enter while removal is still impossible, removes the directory, then uses mouse Retry and verifies both the control/warning state disappears and no token path remains.

Evidence: `audit-evidence/final-release-20261228/token-removal-retry/`, matrix **3/3 PASS**. This closes the last inventory `PARTIAL` without pretending that a filesystem error succeeded.

## Performance and bounded scale — exact final binary

Linux X11 software-rendering VM, generated non-musical fixture, one logical core CPU accounting. Capture/navigation timings are upper bounds because measurement overhead is included; they are not claims of production hardware speed.

| Metric | tracks=1 | tracks=1000 |
|---|---:|---:|
| startup-to-mapped-window | 1.224 s | 1.236 s |
| Home idle RSS/PSS | 201.6 / 155.6 MiB | 200.8 / 154.8 MiB |
| Home idle CPU | 0.6% | 0.8% |
| Ctrl+3/Ctrl+5 navigation AT-SPI upper bound | p50 117.8 ms, p95 159.3 ms | p50 167.9 ms, p95 190.8 ms |
| library scroll input+capture upper bound | no rows to scroll | p50 221 ms, p95 228 ms |
| fixture playing RSS/PSS/CPU | 209.9 / 162.2 MiB, 4.37% | 228.4 / 180.8 MiB, 5.16% |
| fixture paused RSS/PSS/CPU | 209.9 / 162.2 MiB, 1.19% | 228.4 / 180.8 MiB, 1.20% |
| 32 Ctrl+Up dispatch / terminal settle | 1499 / 1558 ms | 1484 / 1571 ms |
| terminal volume after burst | 100% | 100% |

The 32-key figure is dominated by scripted separate xdotool process dispatch cadence, as established in the prior profiling gate; it is not represented as app-side latency. No performance speed win is claimed in this final gate. Memory remains bounded across 1 vs 1000 rows and progressive playback is memory-capped by source design (`src/player.rs:28`).

## Failure and recovery evidence

- malformed local fixture produces a truthful error and does not crash: PASS
- generated WAV playback resumes after error recovery; restored position was `2.214999961853027 s`: PASS
- progressive stream/truncated EOF/empty range/range restart/memory cap covered by unit tests: 11/11 relevant tests PASS within full 146/146 suite
- command queue latest-wins, bounded queue and stale seek acknowledgements covered: 3/3 relevant tests PASS
- output device loss on physical hardware remains `BLOCKED` because VM has no `/dev/snd`; no fake hardware claim is made

## Security, privacy, and data ownership review

Positive controls verified in source:

- token file is bounded to 8 KiB, UTF-8/non-empty validated and atomically written private `0600`; config directory is `0700` on Unix (`src/api.rs:3341`–`3408`)
- environment token can override file explicitly; logout/removal warns truthfully if environment token still reactivates sign-in
- local stores are schema-versioned, capped at 2 MiB, atomically written private `0600`, and corrupt files are preserved in private backups (`src/local.rs`)
- no offline audio file cache is written by normal playback; streaming bytes remain memory-backed in the audited path
- fixture API override requires `YANDEXFAST_TEST_QUEUE_FIXTURE` and a localhost/127.0.0.1 base URL (`src/api.rs:41`–`64`)
- updater uses release checksum asset, explicit environment override and 150 MiB download cap (`src/updater.rs:13`–`19`)
- diagnostics do not include token/history/track/account personal identifiers by design; screenshots/evidence use synthetic fixtures
- source/scripts scan found no real OAuth token, cookie, private key, production credential or account identifier; fixture token strings are synthetic and not real credentials

### Hard dependency blocker

`cargo audit` result:

- 898 crate dependencies scanned
- 1 vulnerability: `RUSTSEC-2026-0724`, `zbus 5.19.0`, severity 5.5 medium
- patched solution: `zbus >= 6.9.0`
- 8 unmaintained warnings, no fixed upgrade available for those advisories

Directly resolvable `zbus 6.6.0` lock entry was updated to patched `zbus 6.9.0`. The remaining vulnerable copy is `zbus 5.19.0`, required through upstream chains including:

- `gpui-kit 0.13.0 → gpui-pre-platform/linux → accesskit_unix 0.24.2 → zbus 5.19.0`
- `tray-icon 0.28.0 → ksni 0.3.9 → zbus 5.19.0`
- `souvlaki 0.9.3 → zbus 5.19.0`
- additional upstream `ashpd/oo7/atspi` chains also resolve to zbus 5.x

Crates.io inspection found no patched `zbus 5.x`; `accesskit_unix 0.24.2` is already the latest 0.x line inspected and still depends on zbus 5. A scratch dependency resolution against even the newer `gpui-kit 1.1.0` still resolves zbus 5.19 through `gpui_platform_linux 0.3.0/accesskit_unix`; latest `tray-icon 0.29.0` still uses `ksni ^0.3.9`, and `souvlaki 0.9.3` is newest. Migrating those upstream stacks is outside the scoped final release patch and would not by itself remove zbus 5 today. Because the owner explicitly said not to integrate with an unresolved security advisory, main integration is **BLOCKED** even though local gates are green.

## Licensing and asset review

- project license: MIT (`Cargo.toml`, `LICENSE`)
- third-party notices generated with `cargo-about` into `THIRD_PARTY_LICENSES.html`
- artifact size 1022 KiB; SHA-256 `2fff29f1cb89345ed98e7c41b7411b5f72e461affc98ffb90a5372a0fd44c04a`
- cargo-about model output covers 792 crates; final notice overview contains 13 permissive license texts: Apache-2.0, BSD-2-Clause, BSD-3-Clause, 0BSD, BSL-1.0, CDLA-Permissive-2.0, CC0-1.0, ISC, MIT, MPL-2.0, Unicode-3.0, Unlicense, Zlib
- SPDX expressions in a few crates include copyleft alternatives only as `OR` alternatives; generated notices resolve to accepted permissive licenses and contain no GPL/LGPL license text requirement
- release packaging now includes the notice file in Linux, macOS and Windows archives and validates its presence in archive structure checks (`.github/workflows/release.yml:99`, `:107`, `:209`–`:221`; `scripts/package-macos.sh:96`)
- visual/audio fixture provenance is clean-room/generated: concert-stage welcome scene, geometric nonmusic illustrations, split-heart generated artwork and procedural Wave sprite are documented in `docs/verification.md`/`CHANGELOG.md`; no protected cover art/audio assets are included as evidence

## UX/reference evidence

Geometry/reference matrix uses canonical measured references: expanded sidebar width 204 px, nav row 192×48 px, compact sidebar 72 px, player strip 80 px, home hero desktop 56vh/min500 and compact 42vh clamp 180–280. Matrix rows cover Home, Wave, Library, Search, Chart, Settings, Stations, player local tone, play queue, onboarding, keyboard focus, dark/light and 600/1024/1280/1440 widths. Locale matrix covers RU/EN/KK/UZ dark/light at 900/1120/1280/1440.

Live official-client visual comparison remains region-blocked on this VM. No exact live visual parity claim is made; comparison uses public/clean-room reference facts and honest geometry measurements. Regional unavailability was not bypassed.

## Package/artifact hashes

| Artifact | SHA-256 | Result |
|---|---|---|
| `target/release/yandexfast` exact audited binary | `49e5d2ffa9a8bed1de45630be6088223b521a09387809b63039928ba813f1dbe` | built and exercised locally |
| validation tar `/tmp/yf-final2-validation.tar.gz` | `ce3e88b46f22456a4c56c59673b1d546aa3565da46196a66a0bdec94905e9924` | extracted binary hash equals audited binary; X11 launch PASS |
| `THIRD_PARTY_LICENSES.html` | `2fff29f1cb89345ed98e7c41b7411b5f72e461affc98ffb90a5372a0fd44c04a` | generated and included in package workflow |

Per-file evidence checksums: [SHA256SUMS.txt](audit-evidence/final-release-20261228/SHA256SUMS.txt), 535 entries; checksum-list SHA-256 `1afcef3db077e84c918b1b2d311a15f2f36495072daa495afc788328d0abb705`. The validation tar itself is not committed because it is a generated binary package; source evidence and hashes are committed.

## Reproducibility checks

Commands run on the candidate before commit:

```bash
cargo fmt --all -- --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
python3 scripts/check_i18n.py
bash -n scripts/*.sh
python3 -m py_compile scripts/*.py
cargo build --release --locked --bin yandexfast
cargo audit
cargo about generate --locked --config about.toml licenses.hbs -o THIRD_PARTY_LICENSES.html
```

Results before final commit: fmt PASS; tests 146/146 PASS; clippy PASS; i18n PASS (`412` strings, `504` Kazakh entries, `504` Uzbek entries); shell/Python compile PASS; release build PASS; `cargo audit` intentionally nonzero because of the one documented zbus advisory.

Clean-clone reproducible result: PASS on exact commit `720e5af02435d27ccb05c82cee0e795685287cb6` in `/tmp/yf-clean-clone`; fmt PASS, tests 146/146 PASS, clippy PASS, i18n PASS, shell syntax PASS, Python compile PASS, fresh release build PASS in 3m29s; full clone/checkout/validation wall time was about 6m04s. Log: `audit-evidence/final-release-20261228/clean-clone.log`. Runtime content is unchanged by this docs-only follow-up.

## Remaining honest limitations

- `BLOCKED`: protected streaming/lyrics/catalog mutation/service playback parity; never exercised or claimed
- `BLOCKED`: physical output-device loss/switch on real audio hardware; VM has no `/dev/snd`
- `UNSUPPORTED`: physical OS media-key/tray tooltip validation in headless Linux VM; platform hooks exist but native certification is not claimed
- `BLOCKED`: live official client comparison; region-blocked, no bypass
- `BLOCKED`: Windows/macOS native GUI, VoiceOver/Narrator, hardware media keys and hardware audio behavior; hosted CI validates build/test/lint only
- `BLOCKED FOR MAIN INTEGRATION`: `RUSTSEC-2026-0724` in transitive `zbus 5.19.0` until upstream patched chain or owner-approved risk acceptance exists
- synthetic fixture evidence does not prove commercial Yandex service behavior; it proves local UI/transport/storage/error handling only

## Main-target integration readiness

- PR #14 (`devin/1798316204-parity-closure → main`) is open, mergeable/no-conflict at `2f4aa8701afeb27e78615d2a1c59b4d97966ae73`; its hosted CI is 3/3 PASS (`ubuntu-latest`, `windows-latest`, `macos-15-intel`).
- PR #15 is stacked on PR #14, open and mergeable/no-conflict. The candidate contains both PR #14 and PR #15 commits linearly; latest `origin/main` is merge-base and candidate is 0 behind.
- Required integration order, if the security blocker is ever cleared, is the normal reviewed stack: integrate PR #14 first or retarget/merge the stack only after re-fetching latest main, revalidating exact candidate CI, and confirming no unrelated concurrent changes. Directly pushing the whole evidence-heavy stack around PR review would not be appropriate.
- No production deployment workflow is triggered by ordinary branch push; release workflow is tag/manual-gated. Main push triggers CI/cache warm only. This was verified from workflow YAML, not by performing integration.

## Integration decision

Do not integrate this commit to main while `cargo audit` still reports `RUSTSEC-2026-0724`. The safe branch/PR contains the audited candidate and exact evidence. If upstream publishes a patched compatible chain, update the dependency lock, rerun release build/tests/audit/CI, then re-check latest `origin/main` ancestry before any normal integration. No force-push, branch-protection bypass, manual deployment, external publication, production setting change or paid resource is part of this gate.
