# YandexFast — English overview

YandexFast is an unofficial, independent, open-source desktop client for Yandex Music written in Rust + GPUI. It is **not affiliated with, endorsed by, or supported by Yandex**. Yandex Music, the service, trademarks and content belong to their respective owners. The project is distributed as-is under the MIT license.

The primary documentation is the Russian root `README.md`. This page is a concise English summary for contributors.

## v1.0.3 scope

Version 1.0.3 is a transport correctness patch on the strict v1.0.x desktop UI-parity milestone. Duplicate or stale seek release events no longer create a second backend seek, pending seeks do not time out before actual backend dispatch, monotonic seek revisions protect the latest target/end-of-track/crossfade decisions from stale backend events, and prepare errors discard stale targets before retry. The project follows the legal clean-room desktop reference without an arbitrary redesign. The saturated yellow/red/magenta My Vibe flame is intentional reference appearance and is not dimmed or palette-shifted.

Implemented and locally verified areas include:

- canonical `204/72px` sidebar and five-item desktop navigation;
- full-width bottom player with a single canonical timeline/seek — no duplicate waveform progress;
- subtle full-height progress wash, hidden `4px` hover/focus seek strip, yellow played fill, `12px` thumb and elapsed/duration popovers;
- mouse and keyboard seek, transport controls, queue, volume and sound settings, including rapid pause/seek during delayed loading and shared desktop/Wave/mini position state;
- canonical right-side Wave settings and sound/EQ sheets;
- Home/My Vibe hero, Collection overview, fullscreen player, mini player and empty/error surfaces;
- RU/EN/KK/UZ UI chrome, dark/light themes, responsive layouts and high-DPI spot checks.

Fresh evidence and strict status rows are in [`docs/UI_PARITY_AUDIT.md`](../UI_PARITY_AUDIT.md). Current UI parity count: **49 PASS / 9 BLOCKED / 2 UNSUPPORTED** across 60 rows. The broader engineering matrix remains in [`docs/READY_MATRIX.md`](../READY_MATRIX.md).

## Important limitations

- Synthetic non-musical fixtures prove only local UI/transport/storage/error handling. They do **not** prove service playback.
- Catalog/search/Rotor/service playback/lyrics may be externally unavailable because of region or rights errors; those rows are documented as `BLOCKED`, not claimed as working.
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
