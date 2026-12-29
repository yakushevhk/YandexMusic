# Blood source inventory baseline

Main SHA: `3d5abdc075c45dccc1349c5a7cb4a020f6b8467c`

| Kind | Count |
|---|---:|
| pages | 13 |
| messages | 100 |
| library_tabs | 8 |
| search_filters | 6 |
| static_or_format_keys | 244 |
| on_click_sites | 38 |
| on_right_click_sites | 0 |
| on_drag_sites | 0 |
| field_widgets | 8 |
| button_box_widgets | 7 |
| draw_functions | 29 |

## Pages

Home, Wave, Library, Search, Chart, Settings, Stations, NonMusic, PlaylistDetail, ArtistDetail, AlbumDetail, NowPlaying, Queue

## Library tabs

Overview, Tracks, Playlists, Albums, Artists, Podcasts, History, Stats

## Search filters

All, Tracks, Albums, Artists, Playlists, Books

## Message variants

Noop, Tick, QuitApp, Go, NavBack, ToggleSidebar, SetHomeTab, SetLibraryTab, SetSearchFilter, CycleSearchFilter, SelectPlaylist, OpenPlaylist, OpenLiked, OpenArtist, OpenAlbum, FocusSearch, QueryChanged, SearchSubmit, SearchRetry, ClearSearch, SearchFinish, PlayAll, PlayLiked, PlayFromPlaylist, PlayTrack, AddToQueue, QueueJump, QueueRemove, QueueClear, QueueMoveUp, QueueMoveDown, TogglePlay, NextTrack, PrevTrack, SeekFraction, SeekBy, VolumeChanged, VolumeBy, ToggleMute, ToggleShuffle, CycleRepeat, ToggleLikeCurrent, ToggleDislikeCurrent, ToggleLike, ToggleTheme, ToggleLang, ToggleHelp, CloseOverlay, OpenNowPlaying, OpenQueue, CloseNowPlaying, OpenWaveSettings, CloseWaveSettings, SetWaveMood, SetWaveActivity, ToggleAdvanced, ToggleLite, ToggleCrossfade, MoreTracks, LessTracks, AudioEnded, AudioFailed, OpenAuth, CloseAuth, AuthStartMock, AuthMockApprove, AuthMockDeny, AuthMockExpire, AuthMockInvalidScope, AuthMockRefresh, AuthMockRefreshFail, AuthCheckLive, AuthLogout, PlaylistNameChanged, RenamePlaylist, PlaylistDescChanged, ApplyPlaylistDesc, PlaylistCoverChanged, ApplyPlaylistCover, TogglePlaylistPin, TogglePlaylistLike, TogglePlaylistPrivate, AddCurrentToPlaylist, DeletePlaylist, PlaylistMore, ExportPlaylist, ToggleArtistLike, ToggleArtistPin, ArtistMore, CreatePlaylist, FilterAll, SetLibrarySort, LibraryFilterChanged, PlaylistFilterChanged, PlaylistMoveUp, PlaylistMoveDown, PlaylistRemove, ToggleEqualizer, ToggleAbout, Resized

## Initial static gaps

- **context_menus** — UNSUPPORTED in baseline source: zero on_right_click sites
- **drag_reorder** — UNSUPPORTED in baseline source: zero on_drag sites; arrow buttons exist
- **settings_persistence** — PARTIAL/in-memory only: no settings storage model found
- **locales** — PARTIAL: Lang enum has Ru/En only in baseline
- **live_music_provider** — BLOCKED by missing official partner-approved Music API contract/entitlement; no network in Blood
- **eq_dsp** — UNSUPPORTED honestly: overlay only, no fake sliders/DSP
- **import_export** — BLOCKED in baseline: export notice only, no file roundtrip
- **suggestions_import_link** — BLOCKED in baseline local-only scope
