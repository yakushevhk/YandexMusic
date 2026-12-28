# UX assertion matrix

Result: **73 PASS / 0 FAIL / 73 total**

| # | Id | Route | Control | Action | Assertion | Status | Evidence |
|---:|---|---|---|---|---|---|---|
| 1 | startup-ready | Global | authenticated startup | wait for synthetic catalog load | home/library content loaded before route checks | PASS | startup-probe-content.png |
| 2 | nav-home | Home | sidebar/keyboard navigation | xdotool key ctrl+1 | content OCR contains 'synthetic home', 'тренды' | PASS | nav-home.png |
| 3 | nav-wave | Wave | sidebar/keyboard navigation | xdotool key ctrl+2 | content OCR contains 'моя волна' | PASS | nav-wave.png |
| 4 | nav-library | Library | sidebar/keyboard navigation | xdotool key ctrl+3 | content OCR contains 'коллекция', 'мне нравится' | PASS | nav-library.png |
| 5 | nav-chart | Chart | sidebar/keyboard navigation | xdotool key ctrl+4 | content OCR contains 'чарт' | PASS | nav-chart.png |
| 6 | nav-settings | Settings | sidebar/keyboard navigation | xdotool key ctrl+5 | content OCR contains 'настройки' | PASS | nav-settings.png |
| 7 | nav-stations | Stations | sidebar/keyboard navigation | xdotool key ctrl+6 | content OCR contains 'станции' | PASS | nav-stations.png |
| 8 | wave-settings-open | Home | Customize My Vibe | click Customize button | content OCR shows wave settings panel | PASS | wave-settings-open.png |
| 9 | search-empty | Search | search input | Ctrl+F | content OCR shows search prompt/placeholder | PASS | search-empty.png |
| 10 | search-results | Search | search input/results | type synthetic | server logged /search and OCR shows Synthetic | PASS | search-results.png |
| 11 | search-error | Search | offline/error state | type query with server offline | OCR shows unstable/retry error | PASS | search-error.png |
| 12 | search-retry | Search | Retry button | click Retry after offline | new /search request and populated results | PASS | search-retry-results.png |
| 13 | command-palette | Global | Ctrl+K palette | Ctrl+K | OCR shows command palette content | PASS | command-palette.png |
| 14 | playlist-open | Library | pinned playlist row | OCR click | detail shows Synthetic tracks | PASS | playlist-detail.png |
| 15 | nav-back | Navigation | back arrow | click back arrow in detail header | returns to Collection overview | PASS | nav-back.png |
| 16 | nav-forward | Navigation | forward arrow | click forward arrow in detail header | returns to playlist detail | PASS | nav-forward.png |
| 17 | playlist-export | Playlist detail | Export JSON/CSV/TXT | click Export | local export files created | PASS | /tmp/yf-audit-fixes-ui-a4tz5_lb/fixture/config/yandexfast/exports |
| 18 | playlist-cover-upload | Playlist detail | Cover path input + upload | type synthetic PNG path and click Обложка | loopback multipart POST /cover/upload sent | PASS | POST /cover/upload |
| 19 | playlist-visibility | Playlist detail | Private/Public toggle | click Приватный | loopback POST /visibility switches to public | PASS | POST /visibility value=public |
| 20 | playlist-description | Playlist detail | Description input + save | type description and click Описание | loopback POST /description contains the new value | PASS | POST /description |
| 21 | playlist-rename | Playlist detail | Rename input + button | type title and click Переименовать | detail title shows Synthetic Renamed Audit | PASS | playlist-renamed.png |
| 22 | track-modal | Library | track row | single click OCR row | modal shows track text and clean lyrics without raw LRC timestamps | PASS | track-modal-ocr.png |
| 23 | lyrics-expand | Track modal | Read all lyrics | click Читать полностью | fifth lyric line epsilon visible after expansion | PASS | lyrics-expanded.png |
| 24 | track-modal-listen | Track modal | Listen button | click Слушать in modal | PulseAudio sink input exists and player shows yellow pause | PASS | pixel=(255, 238, 0), pulse=True |
| 25 | track-modal-overflow | Track modal | More overflow button | click … in modal | context menu opens over modal | PASS | modal-overflow.png |
| 26 | track-modal-close | Track modal | X close button | click X in modal header | modal closes back to library and player remains paused | PASS | modal-closed.png |
| 27 | context-menu | Library | track context menu | right-click row | OCR shows next/end queue actions | PASS | context-menu-open.png |
| 28 | context-menu-queue-end | Library | context menu Add to end of queue | click menu action | menu closes and queue-end notice is shown | PASS | context-menu-queue-end.png |
| 29 | library-tab-Треки | Library | tab Треки | click library tab | content OCR shows 'synthetic tone alpha', 'synthetic fixture' | PASS | library-tab-Треки.png |
| 30 | library-tab-Плейлисты | Library | tab Плейлисты | click library tab | content OCR shows 'synthetic renamed audit', 'фильтр коллекции' | PASS | library-tab-Плейлисты.png |
| 31 | library-tab-Альбомы | Library | tab Альбомы | click library tab | content OCR shows 'synthetic fixture album', 'synthetic fixture' | PASS | library-tab-Альбомы.png |
| 32 | library-tab-Артисты | Library | tab Артисты | click library tab | content OCR shows 'synthetic fixture' | PASS | library-tab-Артисты.png |
| 33 | library-tab-Подкасты | Library | tab Подкасты | click library tab | content OCR shows 'подкасты и книги' | PASS | library-tab-Подкасты.png |
| 34 | library-tab-История | Library | tab История | click library tab | content OCR shows 'история прослушивания', 'история пока пуста' | PASS | library-tab-История.png |
| 35 | library-tab-Статистика | Library | tab Статистика | click library tab | content OCR shows 'локальная статистика', 'динамика по дням' | PASS | library-tab-Статистика.png |
| 36 | playlist-create-validation | Library/Playlists | Create playlist with empty title | click Создать плейлист with empty input | no POST issued and validation notice shown | PASS | playlist-create-empty.png |
| 37 | playlist-create | Library/Playlists | Title input + visibility + Create | type title, toggle Приватный->Публичный, click Создать плейлист | POST /playlists/create has public title and new card appears | PASS | playlist-created.png |
| 38 | playlist-card-open | Library/Playlists | playlist card body | click created playlist card | detail page opens for created playlist with rename/export controls | PASS | playlist-card-detail.png |
| 39 | playlist-import | Library/Playlists | Import JSON/CSV/TXT input + button | type exported synthetic JSON path and click Импортировать | loopback POST /change-relative adds tracks from imported JSON | PASS | requests=25 |
| 40 | track-like | Library | track row heart | click Beta row heart | count 24->23 and Beta removed from liked list while Alpha remains | PASS | x=893 |
| 41 | playback-start | Player | track row double-click | double-click synthetic row | player shows yellow pause and PulseAudio sink-input exists | PASS | pixel=(255, 238, 0), pulse=True |
| 42 | queue-1024 | Queue | Ctrl+Q queue | Ctrl+Q | OCR shows Now playing + queue | PASS | queue-1024.png |
| 43 | now-playing | Now Playing | player cover | click cover | OCR shows current synthetic track | PASS | now-playing.png |
| 44 | nowplaying-hover | Now Playing | poster hover overlay | mouse enter poster | pixel diff proves hover controls | PASS | (320, 169, 704, 661) |
| 45 | now-playing-close | Now Playing | close X button | click X in Now Playing | returns to Library content | PASS | now-playing-closed.png |
| 46 | pause-key | Player | Ctrl+Space pause | key Ctrl+Space | central play button no longer yellow | PASS | (0, 0, 0) |
| 47 | resume-key | Player | Ctrl+Space resume | key Ctrl+Space | central pause button yellow again | PASS | (255, 238, 0) |
| 48 | seek-key | Player | Ctrl+Shift+Right seek | key Ctrl+Shift+Right | player timeline pixels change | PASS | (215, 9, 570, 87) |
| 49 | mute-key | Player | M mute | key M twice | settings volume drops and restores | PASS | 0.82->0.0->0.82 |
| 50 | volume-keys | Player | Ctrl+Up / Ctrl+Down | key Ctrl+Up then Ctrl+Down | settings volume increases then decreases | PASS | 0.82->0.9->0.82 |
| 51 | shuffle-key | Player | S shuffle | key S | player control pixels change | PASS | (410, 709, 638, 787) |
| 52 | repeat-key | Player | R repeat | key R | player control pixels change | PASS | (611, 709, 658, 787) |
| 53 | mini-player | Mini player | Ctrl+Shift+M | toggle mini player | window width ~460 and OCR track name | PASS | width=460 |
| 54 | mini-play | Mini player | mini-play primary control | click mini play twice | pause icon and resume icon pixel states both change | PASS | pause_diff=(12, 12, 25, 26), resume_diff=(12, 12, 25, 26) |
| 55 | mini-like | Mini player | mini-like heart button | click like twice | heart button pixels change on unlike and restore | PASS | diff1=(1, 0, 24, 23), diff2=(1, 0, 24, 23) |
| 56 | mini-next-prev | Mini player | mini-next / mini-prev | click next twice then previous | title changes on each next and previous returns to the prior new track | PASS | next1=‘synthetic tone with an extre..., next2=synthetic row 0013, prev=‘synthetic tone with an ехие... |
| 57 | mini-shuffle | Mini player | mini-shuffle button | click shuffle twice in expanded mini | shuffle icon pixels change and restore | PASS | diff=(2, 0, 26, 23) |
| 58 | mini-repeat | Mini player | mini-repeat button | click repeat in expanded mini | repeat icon pixels change | PASS | diff=(11, 9, 14, 13) |
| 59 | mini-expand | Mini player | mini-expand-mode chevron | click expand then collapse | real window height 168->306->168 | PASS | expanded=306, collapsed=168 |
| 60 | mini-restore | Mini player | mini-restore maximize button | click restore icon | window returns to normal >=1024x800 | PASS | 1024x800 |
| 61 | settings-eq | Settings | Equalizer row | click Equalizer arrow | OCR shows equalizer controls | PASS | settings-eq-sheet.png |
| 62 | settings-hotkeys | Settings | Hotkeys row | click Hotkeys arrow | OCR shows hotkey dialog rows | PASS | settings-hotkeys-dialog.png |
| 63 | settings-crossfade | Settings | crossfade switch | click switch at row | settings.json crossfade_enabled flips | PASS | True->False |
| 64 | settings-about | Settings | About row dialog | click О приложении | About dialog shows YandexFast 1.0.3 and GitHub Issues link | PASS | settings-about-dialog.png |
| 65 | settings-about-github-link | Settings/About | GitHub Issues link | click GitHub Issues | fake xdg-open log records issues URL | PASS | opened.log |
| 66 | settings-advanced | Settings | Advanced settings row | click Дополнительные настройки | expanded body shows Interface language section | PASS | settings-advanced-open.png |
| 67 | compact-account-460 | Account | compact account icon | click account at 460x520 | account menu OCR contains logout | PASS | compact-account-menu.png |
| 68 | compact-queue-460 | Queue | compact Ctrl+Q route | Ctrl+Q at 460x520 | standalone queue page renders multiple synthetic queue tracks | PASS | compact-queue-460.png |
| 69 | account-menu | Account | sidebar account | click Local Fixture | account menu OCR shows actions | PASS | account-menu-open.png |
| 70 | account-language-menu | Account | language submenu rows | open language submenu, select English then restore Русский | submenu shows English/Қазақша and settings interface_language switches en->ru | PASS | open=True, en=True, ru=True |
| 71 | account-appearance-menu | Account | appearance submenu rows | open appearance submenu, select opposite theme then restore initial | settings light_theme toggles and restores | PASS | open=True, initial_light=False, toggled=True, restored=True |
| 72 | account-support-link | Account | account menu Support chat | click Чат с поддержкой | fake xdg-open log records support URL and menu closes | PASS | opened.log |
| 73 | logout-synthetic | Account | logout | click logout row | token file removed and login screen shown | PASS | login-after-logout.png |
