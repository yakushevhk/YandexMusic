# UX assertion matrix

Result: **31 PASS / 0 FAIL / 31 total**

| # | Id | Route | Control | Action | Assertion | Status | Evidence |
|---:|---|---|---|---|---|---|---|
| 1 | nav-home | Home | sidebar/keyboard navigation | xdotool key ctrl+1 | OCR contains 'волна' | PASS | nav-home.png |
| 2 | nav-wave | Wave | sidebar/keyboard navigation | xdotool key ctrl+2 | OCR contains 'волна' | PASS | nav-wave.png |
| 3 | nav-library | Library | sidebar/keyboard navigation | xdotool key ctrl+3 | OCR contains 'Коллекция' | PASS | nav-library.png |
| 4 | nav-chart | Chart | sidebar/keyboard navigation | xdotool key ctrl+4 | OCR contains 'Чарт' | PASS | nav-chart.png |
| 5 | nav-settings | Settings | sidebar/keyboard navigation | xdotool key ctrl+5 | OCR contains 'Настройки' | PASS | nav-settings.png |
| 6 | nav-stations | Stations | sidebar/keyboard navigation | xdotool key ctrl+6 | OCR contains 'Станции' | PASS | nav-stations.png |
| 7 | wave-settings-open | Home | Customize My Vibe | click Customize button | OCR shows wave settings panel | PASS | wave-settings-open.png |
| 8 | search-empty | Search | search input | Ctrl+F | OCR shows search prompt/placeholder | PASS | search-empty.png |
| 9 | search-results | Search | search input/results | type synthetic | server logged /search and OCR shows Synthetic | PASS | search-results.png |
| 10 | search-error | Search | offline/error state | type query with server offline | OCR shows unstable/retry error | PASS | search-error.png |
| 11 | command-palette | Global | Ctrl+K palette | Ctrl+K | OCR shows command palette content | PASS | command-palette.png |
| 12 | playlist-open | Library | pinned playlist row | OCR click | detail shows Synthetic tracks | PASS | playlist-detail.png |
| 13 | track-modal | Library | track row | single click OCR row | modal shows track text | PASS | track-modal-ocr.png |
| 14 | context-menu | Library | track context menu | right-click row | OCR shows next/end queue actions | PASS | context-menu-open.png |
| 15 | playback-start | Player | track row double-click | double-click synthetic row | player shows yellow pause and PulseAudio sink-input exists | PASS | pixel=(255, 238, 0), pulse=True |
| 16 | queue-1024 | Queue | Ctrl+Q queue | Ctrl+Q | OCR shows Now playing + queue | PASS | queue-1024.png |
| 17 | now-playing | Now Playing | player cover | click cover | OCR shows current synthetic track | PASS | now-playing.png |
| 18 | nowplaying-hover | Now Playing | poster hover overlay | mouse enter poster | pixel diff proves hover controls | PASS | (320, 169, 704, 657) |
| 19 | pause-key | Player | Ctrl+Space pause | key Ctrl+Space | central play button no longer yellow | PASS | (0, 0, 0) |
| 20 | resume-key | Player | Ctrl+Space resume | key Ctrl+Space | central pause button yellow again | PASS | (255, 238, 0) |
| 21 | mute-key | Player | M mute | key M twice | settings volume drops and restores | PASS | 0.82->0.0->0.82 |
| 22 | volume-keys | Player | Ctrl+Up / Ctrl+Down | key Ctrl+Up then Ctrl+Down | settings volume increases then decreases | PASS | 0.82->0.9->0.82 |
| 23 | shuffle-key | Player | S shuffle | key S | player control pixels change | PASS | (178, 709, 432, 787) |
| 24 | repeat-key | Player | R repeat | key R | player control pixels change | PASS | (194, 709, 631, 787) |
| 25 | mini-player | Mini player | Ctrl+Shift+M | toggle mini player | window width ~460 and OCR track name | PASS | width=460 |
| 26 | settings-eq | Settings | Equalizer row | click Equalizer arrow | OCR shows equalizer controls | PASS | settings-eq-sheet.png |
| 27 | settings-hotkeys | Settings | Hotkeys row | click Hotkeys arrow | OCR shows hotkey dialog rows | PASS | settings-hotkeys-dialog.png |
| 28 | settings-crossfade | Settings | crossfade switch | click switch at row | settings.json crossfade_enabled flips | PASS | True->False |
| 29 | compact-account-460 | Account | compact account icon | click account at 460x520 | account menu OCR contains logout | PASS | compact-account-menu.png |
| 30 | account-menu | Account | sidebar account | click Local Fixture | account menu OCR shows actions | PASS | account-menu-open.png |
| 31 | logout-synthetic | Account | logout | click logout | token file removed and login screen shown | PASS | login-after-logout.png |
