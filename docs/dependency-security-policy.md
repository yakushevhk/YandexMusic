# Dependency security policy (remediation 2026-12-28)

## Current advisory status (verified offline against `/tmp/opencode/advisory-db`, commit `a2b2d223778c83426a56eee2f20ae3eb3127c50e`)

- `cargo audit --db <advisory-db> --no-fetch` exits **1**:
  - **RUSTSEC-2026-0724** — `zbus 5.19.1`, severity 5.5 (medium), “A message with an unknown header field can cut a program off from D-Bus”; solution: upgrade to `>=6.9.0`.
  - 8 unmaintained warnings (`chrono`, `instant`, `paste`, `rustls-pemfile`, `ttf-parser`, `zbus_names`, `zvariant`, `zvariant_derive`).
- `Cargo.lock` contains both `zbus 5.19.1` and `zbus 6.9.0`. The 5.x lineage is constrained by `souvlaki 0.9.3` (`zbus ^5.15`) and other desktop dependencies (`gpui`, `accesskit`, `ashpd`, `ksni` paths). An isolated offline upgrade attempt to 6.9.0 failed at resolution in the prior re-audit; no local cache cleanup or network was used here.
- **No suppression, ignore entry, advisory metadata edit, or false green is present or permitted.** `cargo audit` remains red until dependency constraints allow a supported upgrade or an explicit, documented owner risk acceptance exists.

## Required CI / release policy

1. Before any release tag, run `cargo audit --db <fresh advisory DB> --no-fetch` (or `cargo-deny` with the same advisory database) and preserve the raw output artifact. A red vulnerability finding blocks release unless an owner-approved, time-bounded exception is recorded in the release decision; unmaintained warnings are tracked separately.
2. Do not add `--ignore RUSTSEC-2026-0724`, a Cargo patch hiding the crate, or an advisory allow-list to make CI green.
3. Keep Dependabot major updates enabled (the blanket semver-major ignore was removed) so compatible upstream releases such as zbus 6 can surface; review security advisories manually since ignored/grouped updates do not substitute for advisory triage.
4. Re-run `cargo audit` and a full test/release build after any dependency change; a successful build alone is not dependency-security approval.
5. `.github/workflows/ci.yml` contains a `dependency-audit` job that installs pinned `cargo-audit 0.23.0` (`--locked`) and runs `cargo audit` without ignores or suppressions. It is intentionally expected to be **red until RUSTSEC-2026-0724 is resolved or explicitly accepted**; release validation requires the exact-SHA CI run to be green, so this blocker cannot be silently bypassed.
6. Current remediation validation ran locally under the exclusive build lock with the 10 GiB disk guard: `fmt`, `174/174` unit tests, `clippy -D warnings`, `check_i18n.py` (`440` translated strings / `546` KK / `546` UZ), shell/Python static checks, `git diff --check`, and a release build all passed. No dependency upgrade was attempted because the locked upstream graph still requires `zbus 5.x`; `cargo audit` remains **exit 1**.

## Exit criteria for RUSTSEC-2026-0724

- Upgrade `souvlaki` (or replace the Linux media-control backend) to a release that accepts `zbus >=6.9.0`, resolve the full lockfile offline/online with reviewed diffs, prove `zbus 5.19.1` is absent, re-run `cargo audit` (0 vulnerabilities), and complete synthetic/local regression + release CI.
- Until then, mark release builds as **not dependency-green** and retain this blocker in the audit evidence matrix.
