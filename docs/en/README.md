# YandexFast — English overview

> The primary project documentation is Russian and lives in the repository root. This English document is a supplementary summary for contributors and users who do not read Russian.

YandexFast is an unofficial, independent, open-source desktop client for Yandex Music written in Rust + GPUI. It is **not affiliated with, endorsed by, or supported by Yandex**. The project is distributed as-is under the MIT license; questions and bugs should be reported through the repository owner's GitHub Issues.

## Main features

- Progressive HQ/Lossless streaming. Audio is decoded in memory only; track downloading and offline audio files are intentionally not implemented.
- My Wave with Rotor feedback, mood/genre/activity stations, cover-derived baked backgrounds, synchronized karaoke lines and a clean Focus mode.
- Home discovery: continue-listening cards, forgotten liked tracks, new releases from loved artists, and a Discovery mix built from the server-side similar-tracks API.
- Library: liked tracks, playlists, albums, artists, podcasts, listening history, daily statistics, top artists and top tracks.
- Playlist management, including creating, renaming, deleting, reordering tracks, scrolling the complete sidebar list and pinning important playlists.
- Audiobooks and podcasts: chapters/episodes, collection progress, continue buttons, playback speed, ±15 second controls and local bookmarks.
- Player controls: DSP EQ, configurable crossfade, prefetch modes, output-device selection, stream recovery, live quality/codec/bitrate indicator and progressive buffering display.
- Desktop integration where supported: media keys/Now Playing metadata, tray controls, global hotkeys, mini-player, trackpad gestures and command palette.
- GitHub Releases auto-update with SHA-256 verification and an in-app changelog after updating.

## Privacy and safety boundaries

- The OAuth token is stored locally in the user configuration directory and is never included in diagnostics.
- No telemetry or analytics are sent to third parties.
- Cover and waveform caches are images/visual assets only; the audio cache directory should remain empty.
- Streaming bytes may exist in memory for playback and prefetching, but persistent track downloads are out of scope by design.

## Documentation map

- `README.md` — primary Russian documentation.
- `docs/installation.md` — installation and platform notes.
- `docs/authentication.md` — OAuth Device Flow.
- `docs/architecture.md` — implementation architecture.
- `docs/verification.md` — platform verification status and known limits.
- `docs/troubleshooting.md` — diagnostics and common failures.
- `CHANGELOG.md` — release history.
