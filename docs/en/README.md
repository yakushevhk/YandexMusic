# YandexFast — English overview

YandexFast is an unofficial, independent, open-source desktop client for Yandex Music written in Rust + GPUI. It is **not affiliated with, endorsed by, or supported by Yandex**. Yandex Music, the service, trademarks and content belong to their respective owners. The project is distributed as-is under the MIT license.

The primary documentation is the Russian root `README.md`. This page is a concise English summary for contributors.

## v1.0.3 scope

Version 1.0.3 is a transport correctness patch on the strict v1.0.x desktop UI-parity milestone. Duplicate or stale seek release events no longer create a second backend seek, pending seeks do not time out before actual backend dispatch, monotonic seek revisions protect the latest target/end-of-track/crossfade decisions from stale backend events, and prepare errors discard stale targets before retry. The project follows the legal clean-room desktop reference without an arbitrary redesign. The saturated yellow/red/magenta My Vibe flame is intentional reference appearance and is not dimmed or palette-shifted.

The 2026-12-26 parity-closure patch additionally fixes Chart data merging with canonical home, release-note version selection, fullscreen queue flex sizing, playback keyboard-focus restoration, and Linux AT-SPI exposure for track rows/settings/transport toggle state. The second manual polish pass corrects System theme selection, context-menu focus restoration, nested queue/playlist control propagation, exact sleep-timer selection state, deterministic fixture detail routes/local fixture mutations and broader AT-SPI selected/toggled exposure. The focused night-closure follow-up fixes stale search result/error cancellation, debounce navigation, deep-link completion guards, filter-specific localized empty states and deterministic loopback metadata scenarios. A second scoped follow-up binds suggestion chips to their originating query/generation/account epoch and replaces false pre-request empty results with explicit accessible input states. Fresh closure evidence is in `docs/screenshots/parity-closure-20261226/` and `docs/audit-evidence/parity-closure-20261226/`; second-polish evidence is in `docs/screenshots/second-polish-20261226/` and `docs/audit-evidence/second-polish-20261226/`.

Implemented and locally verified areas include:

- canonical `204/72px` sidebar and five-item desktop navigation;
- full-width bottom player with a single canonical timeline/seek — no duplicate waveform progress;
- subtle full-height progress wash, hidden `4px` hover/focus seek strip, yellow played fill, `12px` thumb and elapsed/duration popovers;
- mouse and keyboard seek, transport controls, queue, volume and sound settings, including rapid pause/seek during delayed loading and shared desktop/Wave/mini position state;
- canonical right-side Wave settings and sound/EQ sheets;
- Home/My Vibe hero, Collection overview, fullscreen player, mini player and empty/error surfaces;
- RU/EN/KK/UZ UI chrome, dark/light themes, responsive layouts and high-DPI spot checks.

Fresh evidence and strict status rows are in [`docs/UI_PARITY_AUDIT.md`](../UI_PARITY_AUDIT.md). Current UI parity count after the 2026-12-26 closure audit: **53 PASS / 3 BLOCKED / 2 UNSUPPORTED / 2 PARTIAL** across 60 rows. The broader engineering matrix remains in [`docs/READY_MATRIX.md`](../READY_MATRIX.md): **174 PASS / 19 BLOCKED / 19 UNSUPPORTED / 7 PARTIAL / 0 FAIL** across 219 rows. The separate second physical click/keyboard manual matrix is documented in [`docs/PARITY_POLISH_2026-12-26.md`](../PARITY_POLISH_2026-12-26.md): **145 PASS / 6 PARTIAL / 6 BLOCKED / 5 UNSUPPORTED / 0 FAIL** across 162 rows. The focused night-closure matrices add **25 PASS / 2 PARTIAL / 1 UNSUPPORTED / 0 FAIL** across 28 deterministic shell rows and **17 PASS / 1 PARTIAL / 0 FAIL** across 18 search/deep-link rows and **22 PASS / 1 PARTIAL / 0 FAIL** across 23 search input-state rows.

## Important limitations

- Synthetic non-musical fixtures prove only local UI/transport/storage/error handling. They do **not** prove service playback.
- Protected service playback, lyrics, downloads and account mutations remain outside verified parity. Catalog/search/Rotor metadata was reachable read-only in the closure probe, but only aggregate counts are published; availability can still vary by account/region/rights.
- Protected audio, DRM or geo bypass, real account mutations and private account details are out of scope.
- Track downloading/offline audio copies are intentionally unsupported. Streaming bytes are memory-only; the audio cache directory should remain empty.
- macOS artifacts are universal and ad-hoc signed but not notarized. Full interactive macOS/Windows runtime claims require native machines.

## Build and verify

```bash
cargo fmt --check
python3 scripts/check_i18n.py
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings
cargo build --release --locked
```

See the root `README.md` for downloads, install notes and the complete verification instructions.
