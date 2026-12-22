# YandexFast — English overview

> The primary project documentation is Russian and lives in the repository root. This English document is a supplementary summary for contributors and users who do not read Russian.

YandexFast is an unofficial, independent, open-source desktop client for Yandex Music written in Rust + GPUI. It is **not affiliated with, endorsed by, or supported by Yandex**. The project is distributed as-is under the MIT license; questions and bugs should be reported through the repository owner's GitHub Issues.

## Main features

- Progressive HQ/Lossless streaming. Playback starts without end-of-stream MP3 probing, while a seekable HTTP Range decoder is rebuilt lazily only when the user actually seeks. The first My Wave batch is prepared after login. Smart prefetch prepares the next track in Balanced mode or two upcoming tracks in Eager mode only in memory, invalidates stale queue branches and still never writes audio files, and track downloading/offline audio files are intentionally not implemented.
- My Wave was rebuilt as a dark immersive scene close to the official Yandex Music visual language: a large irregular vapor aura forms a soft Gaussian ring with a dark center and smoky edges rather than a geometrically exact circle. Expensive runtime vector blur is gone: four precomputed monochrome alpha textures are decoded once into the sprite atlas and then rotate/scale as scene sprites. Balanced targets up to 30 fps only while music is playing, Full up to 60 fps; pause, the inactive start screen and Eco are completely static instead of spending time on ambient motion. Live PCM analysis before audio output splits low/mid/high bands in roughly 100 ms windows and extracts an onset pulse: bass expands the ring, mids emphasize the wisps, attacks create short scale/brightness flashes, and hue/lightness shift with the spectrum. Cover palettes are decoded from actual JPEG/PNG content rather than the neutral cache-file extension, so the aura genuinely recolors across tracks; moods keep distinct predictable palettes, while Vapor/Neon/Cinema modes vary density, speed, softness and reactivity. Wide, narrow, and low windows use separate split/vertical/horizontal layouts; the progress capsule has click/drag seek and a readable moving edge, the next-track preview opens the queue, and compact synchronized karaoke plus Focus mode remain.
- Home discovery: continue-listening cards, forgotten liked tracks, new releases from loved artists, and a Discovery mix built from the server-side similar-tracks API.
- Library: liked tracks, playlists, albums, artists, podcasts, listening history, daily statistics, top artists/top tracks, collection filtering, Added/Title/Oldest-first sorting and pinned objects. Podcasts/audiobooks have colorful continue/shelf/discovery hero cards plus a separate shelf of loved collections with All/Podcasts/Audiobooks filters.
- The account card at the bottom of the sidebar shows the display name and Plus status; wide pages with a topbar also expose a compact account chip. Both open the same quick menu with settings, token-free diagnostics, the browser profile and logout.
- Playlist management includes public/private creation, renaming, deletion, description, PNG/JPEG cover upload, optimistic drag reorder with server commit/rollback, queue drag-and-drop, multi-select/bulk actions, metadata-only JSON export/import, the complete scrolling sidebar list, pinning and custom sidebar ordering. Right-click context menus on tracks/cards/playlists provide play, queue-next/queue-end, like, album/artist open, add-to-playlist, track/artist radio, pin, copy-title, copy-link, share and browser actions. Holding Cmd/Ctrl shows small inline key badges on the interface instead of a separate cheat-sheet popup; stations also have a direct Ctrl/Cmd+6 shortcut.
- Audiobooks and podcasts: chapters/episodes, wrapped long collection titles, collection progress, continue buttons, playback speed, ±15 second controls and local bookmarks.
- Player controls: DSP EQ, configurable crossfade, prefetch modes, output-device selection, stream recovery, live quality/codec/bitrate indicator and progressive buffering display. Lyrics support manual ±0.5 second offset, a large karaoke mode and an opt-in precise word-sync mode using the public LRCLIB catalog with fallback to Yandex line-level LRC.
- Desktop integration where supported: media keys/Now Playing metadata, tray progress, global hotkeys, compact/expanded persistent mini-player with seek/dislike/shuffle/repeat/lyrics, track-change notifications, browser-like back/forward navigation, trackpad gestures, command palette including mouse-free Wave start, focused-row shortcuts and `yandexfast://` deep links on macOS/Linux.
- Persistent light and dark interface themes. Light mode re-themes the whole app, keeps vivid Yandex-yellow primary controls/progress, and uses darker accent text where small yellow labels would otherwise be hard to read on white surfaces.
- Consistent cross-platform typography through bundled subsetted Inter 4.1 fonts with Cyrillic coverage and the SIL OFL license included in release artifacts, instead of relying on platform fallback fonts.
- GitHub Releases auto-update with SHA-256 verification and an optional automatic check toggle, in-app changelog after updating, diagnostics copy/GitHub issue draft, compact interface modes, an automatic icon-rail sidebar below 900 px, adaptive narrow-window player controls with an overflow menu for hidden actions, an adaptive Now Playing layout, compact scrollable context menus, opaque menus, player waveform/shortcut-hint toggles, visual-cache/local-activity management and an opt-in performance overlay plus a diagnostics panel for FPS/CPU/RSS/renderer/network/audio output/stream/buffer/prefetch/cache. On very low Wave windows inline karaoke collapses to one active line without context rows or the line-progress strip so transport controls remain visible; recent-search chips execute the search they insert. Major pages now use dense low-height spacing, responsive Home cards, narrower adaptive track/queue rows and scaling album/artist/playlist detail headers. Idle/player polling is adaptive, duplicate paused position events are suppressed, volume drags persist once on release, and resolved cover paths are memoized to reduce background work.

## Privacy and safety boundaries

- The OAuth token is stored locally in the user configuration directory and is never included in diagnostics.
- No telemetry or analytics are sent to third parties. Precise word-synced lyrics are disabled by default; if explicitly enabled, opening lyrics may send only track title, artist, album and duration to the public LRCLIB catalog — never the token or account data.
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
