# Upstream verification and pinned versions

Verified on 2026-12-29 on Ubuntu 26.04.1 LTS x86_64. Paths below are the paths used in this
session; reproducible scripts do not depend on them.

## Blood toolchain

| Item | Verified value |
|---|---|
| Repository | <https://github.com/anomalyco/blood> |
| Pinned release | `v0.0.26` |
| Release source commit | `5e39bf1df33b6f948a10ad29dc8060682bf0233d` |
| Compiler self-report | `blood 0.0.26 (#9278c48e, store vintage #33f2e756)` |
| Archive | `blood-0.0.26-linux-x86_64.tar.gz`, 144,212,448 bytes |
| Archive SHA-256 | `48d8559540831112ae35d5699db990eec5176566eee8e3ac29505fd34e62c1e6` |
| Published `SHA256SUMS.txt` SHA-256 | `52d9e93dadad7a858957e3ec37fc831cbd6251f8b777c04eb5026dcd41285f61` |
| License | MIT (`LICENSES/Blood-LICENSE.txt`) |

`scripts/setup_toolchain.sh` downloads the archive and checksum file directly, verifies both
hashes, rejects unsafe archive members, and extracts into a caller-selected private directory.
It does not use `curl | sh`, root, credentials, or global installation. `package.lock` pins the
11 first-party Blood packages to the release commit above.

## wgpu-native

| Item | Verified value |
|---|---|
| Repository | <https://github.com/gfx-rs/wgpu-native> |
| Release | `v29.0.1.1` |
| Official asset | `wgpu-linux-x86_64-release.zip`, 15,962,605 bytes |
| Asset SHA-256 | `95a4d90c071005a98d03eab348beaa6b07e16eb00d1dcdb9f8348f75eb97ec5a` |
| Official library | 9,330,952 bytes, SHA-256 `be0d8270dd9d78e1039eeb413ee21be8a89776a752e56d6b0f57eefbbc2d749c` |
| Rebuilt bundled library | 7,675,712 bytes, SHA-256 `547f4f8b7b050f53b01519688992a8ab32bedcc69cee86990b196e3fabb6419b` |
| License | MIT OR Apache-2.0 |

The bundled library is a from-source build of the same pinned tag with the upstream-documented
`MemoryHints::MemoryUsage` device hint (`scripts/wgpu-native-memory-usage.patch`) and stripped
symbols. Headers remain the verified official v29.0.1.1 headers. `scripts/build_linux.sh` and
`scripts/test_linux.sh` bind that private prefix into a private mount namespace as
`/usr/local/{include,lib}` and run compilation as unprivileged `nobody`; host `/usr/local` is
not modified.

## Fonts

The package ships hinted subsets of the four Inter faces (Regular/Medium/SemiBold/Bold),
667,524 bytes total. Subsets cover Latin, Cyrillic, punctuation and symbol ranges used by the
application while preserving layout features/hinting. Inter is SIL OFL 1.1; the license is in
`fonts/` and `LICENSES/`. `scripts/subset_fonts.py` reproduces the subsets.

## Rust reference status

The Rust implementation was read-only throughout this task. Main was verified at
`3d5abdc075c45dccc1349c5a7cb4a020f6b8467c`; the earlier reference commit in the repository
history is `3d1bf99a0bf937ef8fe3f4c7909e4a5da4a53c25`.

Exact unmodified current Rust main could not be compiled on the tested free toolchains because
its `gpui-pre` dependency simultaneously uses removed/unstable standard-library APIs. Exact
attempt logs are in `docs/evidence/live-parity-20261229/reference/rust-build-logs/` and the
machine-readable summary is `reference/rust-main-build-blockers.json`.

As a deviation, the owner-provided Linux release v1.0.3 binary was used for static/reference
comparison:

| Item | Value |
|---|---|
| Binary | 68,985,456 bytes |
| SHA-256 | `3fc66d92452528e7acc6c2934e078e0b61c6be1cbcfdbcf64bb386f0f2bb0cda` |
| Package tar.gz | 26,384,654 bytes |
| Package SHA-256 | `231455f9523af9a7b2111b7c075d9d23ea4efc60c36993f1d439e9ee9758d56f` |

That release process stays alive and maps a depth-32 X11 window on this host, but renders a
uniform transparent/blank frame in the same Xvfb/lavapipe harness and on the host X11 display.
Therefore fresh Rust visual/runtime measurements are **BLOCKED**, not treated as failures or
passes. Evidence: `reference/rust-release-render-blocker/`. Existing repository reference
screenshots under `../../docs/screenshots/v1/` are used only as a prior authorized synthetic visual
reference fallback; they are not same-fixture fresh measurements.

## Blood binaries in this audit

| Build | Bytes | SHA-256 |
|---|---:|---|
| Exact main Blood baseline | 1,467,848 | `dc05028ee0fc53d2e8842c5a48f3bfb08e1aea1c5d99d777ebef269f6aaa4f02` |
| Final Blood build | 1,667,208 | `178d541f443d335027a6eb28aafd5d5e4b0abd899e15b266aef99e38763de9d1` |

The final binary is larger than the exact baseline because it contains the added feature
surface (context menus, drag reorder, import/export, persistence, palette, miniplayer, auth
states, localization, validation, cached bounded search indexing, bounded paging, accessible slider controls, hardened atomic persistence, bounded back/forward navigation state with global Alt+Left/Alt+Right bindings, bounded text inputs, Linux gapless PCM handoff and repeat-one-correct manual skip semantics). Size/performance trade-offs are measured in
`docs/BENCHMARKS.md`; no feature was deleted to improve numbers.

## Evidence environment

UI evidence uses private Xvfb `1600x1000x24`, openbox, `scripts/dummy_compositor.c`, Mesa
lavapipe software Vulkan, the bundled Inter fontconfig, and a private PulseAudio null sink with
an active monitor reader. Audio fixtures are generated non-musical PCM tones. No protected
music, lyrics, artwork, real account identifiers, or credentials are present in evidence.
