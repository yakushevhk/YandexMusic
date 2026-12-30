# Fresh Blood feature/control inventory

Generated from the final physical audit on 2026-12-29. This file is the index; the authoritative row-level evidence is `runtime-final7/interaction-audit/inventory-corrected.json` and `.csv` with per-step screenshots.

## Coverage by audit area

| Area | Physical rows |
|---|---:|
| `album-detail` | 3 |
| `artist-detail` | 9 |
| `auth` | 16 |
| `auth-1024` | 1 |
| `chart` | 1 |
| `help` | 1 |
| `home` | 11 |
| `import` | 1 |
| `library` | 20 |
| `library/1440` | 1 |
| `nonmusic` | 4 |
| `player` | 13 |
| `playlist-detail` | 27 |
| `queue` | 12 |
| `responsive` | 4 |
| `responsive/600` | 2 |
| `responsive/theme` | 2 |
| `search` | 19 |
| `settings` | 18 |
| `settings/locale` | 4 |
| `shell/keyboard` | 31 |
| `shell/sidebar` | 9 |
| `shell/window` | 1 |
| `state-persistence` | 3 |
| `stations` | 1 |
| `wave` | 2 |

## Screen/action inventory

| Screen or surface | Inventoried controls/actions |
|---|---|
| Shell/sidebar | 5 primary nav rows, pinned liked/user playlists, account row, collapse/expand, window close, Ctrl+B, Ctrl+1…6 |
| Home | Home/Тренды tabs, flame play surface, customize/wave settings, footer/navigation |
| Wave | play surface, customize overlay, mood/activity controls, close/Escape |
| Library | 8 tabs, overview cards, liked hero, tracks/playlists/albums/artists/podcasts/history/statistics, filter field/clear, Added/A–Z/Oldest sort, pagination, create playlist |
| Playlist detail | play, shuffle, like, pin, more, rename/apply, description/apply, cover/apply, private, add-current, delete/confirmation/undo, export, import, row play/like/remove/up/down/drag/context, filter |
| Artist/album detail | play, shuffle, like/pin/more notices, rows, back/forward/detail navigation |
| Search | focus Ctrl+F and `/`, typing, suggestions, results, empty/error/retry/clear, filters, result row play/context/add queue, long query |
| Queue/player | play/pause/next/previous, seek, accessible volume slider plus keyboard volume/mute, shuffle/repeat, like/dislike, queue open/jump/close, row like/remove/up/down/drag/context, clear, now-playing, miniplayer, playback speed |
| Settings | lite, crossfade unsupported state, playback speed, hotkeys, advanced, sidebar, equalizer honest unsupported panel, about, theme, language RU/EN/KK/UZ |
| Auth overlay | mock start/approve/deny/expire/restart/invalid-scope/refresh/refresh-failure/retry/logout/live-boundary/close/Escape |
| Command palette/keyboard/help | Ctrl+K including focused-field case, Unicode filtering, command activation, help overlay, Escape/back navigation |
| Responsive/theme/state | 600×520, 1024×640, 1024×800, 1280×800, 1440×900, dark/light, restart persistence, corrupted/non-regular local state handling |

## Reference status

- Official original client: visual reference blocked by regional unavailability screen; no playback or protected content accessed.
- Exact Rust main: build blocked by gpui-pre toolchain/std-feature contradiction.
- Rust release v1.0.3: process/window starts but renders blank here; fresh runtime/visual comparison blocked.
- Prior authorized synthetic Rust screenshots: used only as fallback design reference.

The row-level audit contains **216 rows: 214 PASS, 0 FAIL, 1 BLOCKED, 1 PARTIAL**.
