# YandexFast second polish manual matrix

| ID | Screen | Control | Expected | Observed | Status | Evidence |
|---|---|---|---|---|---|---|
| P001 | shell | primary sidebar entries | all primary navigation entries visible and clickable | missing=[] | PASS | shell/shell-01-initial-wave.png |
| P002 | shell | sidebar dimensions | expanded sidebar uses canonical 204px rail with 48px nav rows | nav-extents=(653, 643, 192, 48) | PASS | shell/shell-01-initial-wave.png |
| P003 | shell | sidebar collapse control | collapse switches rail to icons and exposes expand control | expand-present=True | PASS | shell/shell-02-sidebar-collapsed.png |
| P004 | shell | sidebar expand control | expand restores labels/full rail | collapse-present=True | PASS | shell/shell-03-sidebar-restored.png |
| P005 | shell | navigation entry Поиск | search input visible | clicked=True predicate=True | PASS | shell/shell-04-nav-search.png |
| P006 | shell | navigation entry Моя волна | wave customize control visible | clicked=True predicate=True | PASS | shell/shell-05-nav-wave.png |
| P007 | shell | navigation entry Для вас и Тренды | home tabs visible | clicked=True predicate=True | PASS | shell/shell-06-nav-home.png |
| P008 | shell | navigation entry Книги и подкасты | nonmusic surface or explicit service-unavailable state visible | clicked=True predicate=True | PASS | shell/shell-07-nav-nonmusic.png |
| P009 | shell | navigation entry Коллекция | library tabs visible | clicked=True predicate=True | PASS | shell/shell-08-nav-library.png |
| P010 | shell | keyboard navigation Чарт | section opens; catalog metadata is external-service dependent | nodes=24, explicit-state=True | PARTIAL | shell/shell-09-nav-chart.png |
| P011 | shell | keyboard navigation Радиостанции | section opens; catalog metadata is external-service dependent | nodes=23, explicit-state=True | PARTIAL | shell/shell-10-nav-stations.png |
| P012 | shell | account menu rows | account menu exposes management/settings/support/language/appearance/logout rows | missing=[] | PASS | shell/shell-11-account-menu.png |
| P013 | shell | account appearance submenu | appearance row expands theme choices | theme-choice-visible=True | PASS | shell/shell-12-account-appearance-submenu.png |
| P014 | shell | account appearance light choice | light theme choice applies immediately | mean-luminance=205.0 | PASS | shell/shell-12a-account-appearance-light.png |
| P015 | shell | account appearance dark restore | dark theme choice restores dark chrome | mean-luminance=58.9 | PASS | shell/shell-12b-account-appearance-dark-restored.png |
| P016 | shell | command palette open/commands | Ctrl+K opens focused palette with navigation and settings commands | entries=1 missing=[] | PASS | shell/shell-13-command-palette.png |
| P017 | shell | command palette filtering | typing filters commands deterministically | settings-command=True | PASS | shell/shell-14-command-palette-filtered.png |
| P018 | shell | command palette activation | activating settings command opens settings | settings-open=True | PASS | shell/shell-15-command-palette-open-settings.png |
| P019 | shell | search error surface | failed metadata search exposes retryable error state | retry-visible=True | PASS | shell/shell-15a-search-error.png |
| P020 | shell | search error retry/recovery | retry click is accepted; successful service recovery is external-network dependent | clicked=True stable-shell=True | PARTIAL | shell/shell-15b-search-error-retry.png |
| P021 | shell | loading transient state | deterministic capture of the brief loading spinner | fixture metadata starts too fast or fails too fast for a reliable frame; loading is visually covered only opportunistically | PARTIAL |  |
| P022 | shell | window resize 900x800 | window remains mapped and interactive after physical resize | geometry=900x800 nodes=27 | PASS | shell/shell-16-resize-900.png |
| P023 | shell | window resize 1120x800 | window remains mapped and interactive after physical resize | geometry=1120x800 nodes=27 | PASS | shell/shell-16-resize-1120.png |
| P024 | shell | window resize 1440x800 | window remains mapped and interactive after physical resize | geometry=1440x800 nodes=27 | PASS | shell/shell-16-resize-1440.png |
| P025 | shell | offline/restored transition | explicit offline and reconnect state | no deterministic network-loss control exists in the local fixture; error/retry surface is covered separately | BLOCKED |  |
| P026 | shell | tooltips | hover tooltip text for controls | Linux GPUI UI exposes no tooltip nodes except tray tooltip; tray is unsupported in this headless VM | UNSUPPORTED |  |
| P027 | library | tab Обзор | overview hero and shelves render; active tab exposes selected/pressed state | clicked=True predicate=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | library/library-01-tab-overview.png |
| P028 | library | tab Треки | fixture liked track rows render; active tab exposes selected/pressed state | clicked=True predicate=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | library/library-02-tab-tracks.png |
| P029 | library | tab Плейлисты | fixture playlist card renders; active tab exposes selected/pressed state | clicked=True predicate=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | library/library-03-tab-playlists.png |
| P030 | library | tab Альбомы | fixture album card renders; active tab exposes selected/pressed state | clicked=True predicate=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | library/library-04-tab-albums.png |
| P031 | library | tab Артисты | fixture artist card renders; active tab exposes selected/pressed state | clicked=True predicate=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | library/library-05-tab-artists.png |
| P032 | library | tab Подкасты | fixture podcast card renders; active tab exposes selected/pressed state | clicked=True predicate=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | library/library-06-tab-podcasts.png |
| P033 | library | tab История | history tab renders explicit populated/empty state; active tab exposes selected/pressed state | clicked=True predicate=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | library/library-07-tab-history.png |
| P034 | library | tab Статистика | statistics tab renders explicit populated/empty state; active tab exposes selected/pressed state | clicked=True predicate=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | library/library-08-tab-stats.png |
| P035 | library | sort А–Я | sort option activates and exposes selected state | states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | library/library-09-sort-title.png |
| P036 | library | collection filter empty state | unmatched filter hides fixture objects and leaves explicit empty state | playlist-visible=False | PASS | library/library-10-filter-empty.png |
| P037 | library | collection filter clear/restore | clearing filter restores fixture objects | playlist-visible=True | PASS | library/library-11-filter-restored.png |
| P038 | library | podcast/audiobook shelf filter | audiobook filter activates without losing shell | nodes=38 | PASS | library/library-12-podcast-filter-books.png |
| P039 | library | album detail | album detail opens deterministic fixture tracks and exposes Back | card='Synthetic Fixture Album, Альбом · Synthetic Fixture' rows=5 expected-row=True | PASS | library/library-detail-01-album.png |
| P040 | library | artist detail | artist detail opens deterministic fixture tracks and exposes Back | card='Synthetic Fixture, ' rows=7 expected-row=True | PASS | library/library-detail-02-artist.png |
| P041 | library | podcast detail | podcast detail opens deterministic fixture tracks and exposes Back | card='Synthetic Podcast, Подкаст · Synthetic Fixture' rows=2 expected-row=True | PASS | library/library-detail-03-podcast.png |
| P042 | library | playlist detail open | clicking playlist card opens deterministic detail with track rows | clicked=True rows=7 | PASS | library/library-13-playlist-detail.png |
| P043 | library | playlist detail controls | play/rename/export/context/filter controls are present | missing=[] | PASS | library/library-14-playlist-detail-controls.png |
| P044 | library | detail back control | Back returns to previous library object list | back-enabled=True detail-closed=True | PASS | library/library-15-back-to-playlists.png |
| P045 | library | detail forward control | Forward reopens playlist detail | forward-enabled=True detail-open=True | PASS | library/library-16-forward-to-detail.png |
| P046 | library | detail track filter | detail filter narrows rows to matching fixture track | rows=['Synthetic Fixture — Synthetic Tone Beta'] | PASS | library/library-17-detail-filter.png |
| P047 | library | playlist rename inline editor | detail exposes editable synthetic fixture rename field and commit button | entries=4 | PASS | library/library-18-rename-dialog.png |
| P048 | library | playlist rename synthetic commit | rename field accepts text and fixture-local commit updates playlist title | renamed-visible=True | PASS | library/library-19-rename-committed.png |
| P049 | library | track row single-click modal | single click opens track modal with close/play/like/more controls | missing=[] | PASS | library/library-20-track-modal.png |
| P050 | library | track modal context menu | more opens complete track action menu | present=['Слушать', 'Играть следующим', 'Добавить в конец очереди', 'Радио по треку'] | PASS | library/library-21-track-modal-more-menu.png |
| P051 | library | track row right-click context menu | physical right-click opens same track action menu | present=['Слушать', 'Играть следующим', 'Добавить в конец очереди', 'Радио по треку'] | PASS | library/library-22-track-right-click-menu.png |
| P052 | library | playlist move-down row control | synthetic playlist row moves down without opening row modal | rows=['Synthetic Fixture — Synthetic Tone Alpha', 'Synthetic Fixture — Synthetic Tone Beta']->['Synthetic Fixture — Synthetic Tone Beta', 'Synthetic Fixture — Synthetic Tone Alpha'] | PASS | library/library-25a-playlist-move-down.png |
| P053 | library | playlist move-up row control | synthetic playlist row moves back up | rows=['Synthetic Fixture — Synthetic Tone Alpha', 'Synthetic Fixture — Synthetic Tone Beta'] | PASS | library/library-25b-playlist-move-up-restore.png |
| P054 | library | Enter initial row focus | Enter focuses first row before activation | states=['enabled', 'selectable', 'selected', 'sensitive', 'showing', 'visible'] | PASS | library/library-23-keyboard-first-row-focus.png |
| P055 | library | Down row movement | Down moves track-row keyboard focus after initial focus | states=['enabled', 'selectable', 'selected', 'sensitive', 'showing', 'visible'] | PASS | library/library-24-keyboard-row-down.png |
| P056 | library | Ctrl/Shift+Enter queue actions | focused row can be queued next/end with keyboard | queue-rows=2 | PASS | library/library-25-keyboard-queue-actions.png |
| P057 | library | playlist remove row control | synthetic fixture row removal updates detail without real account mutation | detail-visible=True rows=6 first-present=False | PASS | library/library-26-playlist-remove-row.png |
| P058 | library | real catalog object mutation | pin/like/rename server persistence | mutations intentionally exercised only in isolated synthetic fixture; real account mutation remains forbidden | BLOCKED |  |
| P059 | player | start deterministic playback | synthetic WAV queue starts and seek position advances | position=45.66666793823242 | PASS | player/player-01-fixture-playing.png |
| P060 | player | physical pause button | mouse click pauses and position stops advancing | position=57.11111068725586->57.11111068725586 | PASS | player/player-02-physical-pause.png |
| P061 | player | physical resume button | second mouse click resumes playback control | position=57.11111068725586->64.66666412353516 | PASS | player/player-03-physical-resume.png |
| P062 | player | mouse drag seek slider | dragging seek slider commits a later deterministic position | input=True position=64.66666412353516->722.6666870117188 | PASS | player/player-04-mouse-drag-seek.png |
| P063 | player | Перемешать toggle | transport toggle changes pressed accessibility state | clicked=True pressed=False->True | PASS | player/player-05-shuffle-toggle.png |
| P064 | player | Повтор toggle | transport toggle changes pressed accessibility state | clicked=True pressed=False->True | PASS | player/player-05-repeat-toggle.png |
| P065 | player | Лайк текущего трека toggle | transport toggle changes pressed accessibility state | clicked=True pressed=True->False | PASS | player/player-05-like-toggle.png |
| P066 | player | Не нравится action | dislike acts on synthetic fixture and skips to next queued track | clicked=True position=823.888916015625->6.222222328186035 | PASS | player/player-05-dislike-skip.png |
| P067 | player | mute toggle | mute button exposes/changes pressed state | states-before-volume=82.0 pressed=True | PASS | player/player-06-mute-toggle.png |
| P068 | player | player more menu | quality choices and EQ control are exposed | missing=[] | PASS | player/player-07-more-menu.png |
| P069 | player | stream quality choice | quality choice activates and exposes selected state | states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | player/player-08-quality-efficient.png |
| P070 | player | player EQ toggle | EQ toggle changes pressed state | pressed=False->True | PASS | player/player-09-eq-toggle.png |
| P071 | player | queue overlay open | queue button opens real queue rows and reorder controls | rows=7 reorder=True | PASS | player/player-10-queue-overlay.png |
| P072 | player | queue move-down control | move-down physically reorders first synthetic queue row | first='Synthetic Fixture — Synthetic Tone Alpha'->'Synthetic Fixture — Synthetic Tone Beta' | PASS | player/player-11-queue-move-down.png |
| P073 | player | current track context menu | player ellipsis opens track actions | present=['Слушать', 'Играть следующим', 'Добавить в конец очереди', 'Радио по треку'] | PASS | player/player-12-current-track-menu.png |
| P074 | player | context-menu action focus restore | W hotkey still works after clicking a deferred-close context menu action | clicked=True sidebar-hidden=True | PASS | player/player-13-fullscreen.png |
| P075 | player | fullscreen player controls | fullscreen hides normal sidebar and exposes transport/queue/like/close controls | missing=[] sidebar-hidden=True | PASS | player/player-13-fullscreen.png |
| P076 | player | fullscreen poster hover controls | hover keeps fullscreen poster transport overlay visible | captured hover state after physical mouse move | PASS | player/player-14-fullscreen-hover-controls.png |
| P077 | player | fullscreen queue panel | fullscreen queue toggle opens side queue without overlap | queue-rows=8 | PASS | player/player-15-fullscreen-queue-panel.png |
| P078 | player | mini player mode | Ctrl+Shift+M switches to compact mini player window | geometry=460x168 | PASS | player/player-16-mini-player.png |
| P079 | player | mini player restore | second Ctrl+Shift+M restores main window | geometry=1320x840 | PASS | player/player-17-main-restored.png |
| P080 | player | MPRIS metadata/playback status | Linux platform media service exposes synthetic metadata and playback state | status='s "Playing"' metadata-len=231 | PASS | player/player-18-mpris-state.png |
| P081 | player | MPRIS PlayPause control | platform media PlayPause pauses app playback | call=True position=409.6666564941406->433.6666564941406->433.6666564941406 | PASS | player/player-19-mpris-playpause.png |
| P082 | player | protected streaming parity | real subscription stream playback | protected music streaming/downloading is forbidden in this audit; deterministic synthetic WAV covers transport behavior | BLOCKED |  |
| P083 | player | network buffering state | slow-network buffering spinner/stall/retry | memory-backed local fixture starts too quickly; no protected stream may be used and harness has no network throttle control | BLOCKED |  |
| P084 | settings | top settings rows | lite/EQ/crossfade/hotkeys/about/advanced rows visible | missing=[] | PASS | settings/settings-01-top.png |
| P085 | settings | equalizer expanded sliders | EQ expansion exposes ten frequency sliders | sliders=13 | PASS | settings/settings-02-eq-sliders.png |
| P086 | settings | dialog Горячие клавиши | dialog opens with visible content and close control | close=True marker=True | PASS | settings/settings-03-hotkeys-dialog.png |
| P087 | settings | dialog О приложении | dialog opens with visible content and close control | close=True marker=True | PASS | settings/settings-04-about-dialog.png |
| P088 | settings | toggle Включить lite-версию | mouse click changes pressed state | pressed=False->True | PASS | settings/settings-toggle-Включить-lite-версию.png |
| P089 | settings | toggle Плавные переходы между треками | mouse click changes pressed state | pressed=True->False | PASS | settings/settings-toggle-Плавные-переходы-между-треками.png |
| P090 | settings | advanced settings rows | advanced panel exposes appearance/interface/quality controls | missing=[] | PASS | settings/settings-05-advanced-top.png |
| P091 | settings | toggle Светлая тема | advanced toggle changes pressed state and visual mode | pressed=False->True | PASS | settings/settings-06-theme-light.png |
| P092 | settings | toggle Компактная панель | advanced toggle changes pressed state and visual mode | pressed=False->True | PASS | settings/settings-06-compact-sidebar.png |
| P093 | settings | toggle Компактные треки | advanced toggle changes pressed state and visual mode | pressed=False->True | PASS | settings/settings-06-compact-tracks.png |
| P094 | settings | toggle Подсказки клавиш | advanced toggle changes pressed state and visual mode | pressed=True->False | PASS | settings/settings-06-shortcut-hints.png |
| P095 | settings | choice Экономичное | selection activates and exposes pressed/selected state | clicked=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | settings/settings-07-quality-efficient.png |
| P096 | settings | choice Оптимальное | selection activates and exposes pressed/selected state | clicked=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | settings/settings-07-quality-balanced-restore.png |
| P097 | settings | choice Минимум | selection activates and exposes pressed/selected state | clicked=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | settings/settings-07-animation-minimal.png |
| P098 | settings | choice Авто | selection activates and exposes pressed/selected state | clicked=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | settings/settings-07-animation-auto-restore.png |
| P099 | settings | choice Neon | selection activates and exposes pressed/selected state | clicked=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | settings/settings-07-animation-style-neon.png |
| P100 | settings | choice Vapor | selection activates and exposes pressed/selected state | clicked=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | settings/settings-07-animation-style-vapor-restore.png |
| P101 | settings | choice 1.25x | selection activates and exposes pressed/selected state | clicked=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | settings/settings-07-speed-125.png |
| P102 | settings | choice 1x | selection activates and exposes pressed/selected state | clicked=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | settings/settings-07-speed-100-restore.png |
| P103 | settings | choice Рок | selection activates and exposes pressed/selected state | clicked=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | settings/settings-07-eq-preset-rock.png |
| P104 | settings | choice По умолчанию | selection activates and exposes pressed/selected state | clicked=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | settings/settings-07-eq-preset-default-restore.png |
| P105 | settings | choice 3с | selection activates and exposes pressed/selected state | clicked=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | settings/settings-07-crossfade-3s.png |
| P106 | settings | choice 1.5с | selection activates and exposes pressed/selected state | clicked=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | settings/settings-07-crossfade-15-restore.png |
| P107 | settings | choice Быстрый | selection activates and exposes pressed/selected state | clicked=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | settings/settings-07-prefetch-fast.png |
| P108 | settings | choice Баланс | selection activates and exposes pressed/selected state | clicked=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | settings/settings-07-prefetch-balance-restore.png |
| P109 | settings | choice 100% | selection activates and exposes pressed/selected state | clicked=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | settings/settings-07-background-100.png |
| P110 | settings | choice 130% | selection activates and exposes pressed/selected state | clicked=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | settings/settings-07-background-130-restore.png |
| P111 | settings | choice PulseAudio | selection activates and exposes pressed/selected state | clicked=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | settings/settings-07-output-pulse.png |
| P112 | settings | choice Системное | selection activates and exposes pressed/selected state | clicked=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | settings/settings-07-output-system-restore.png |
| P113 | settings | choice 15 мин | selection activates and exposes pressed/selected state | clicked=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | settings/settings-07-sleep-15.png |
| P114 | settings | choice Без таймера | selection activates and exposes pressed/selected state | clicked=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | settings/settings-07-sleep-off-restore.png |
| P115 | settings | choice 30 мин | sleep selection activates and exposes pressed/selected state | clicked=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | settings/settings-07-sleep-30.png |
| P116 | settings | choice 60 мин | sleep selection activates and exposes pressed/selected state | clicked=True states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | settings/settings-07-sleep-60.png |
| P117 | settings | toggle Уведомления смены трека | advanced toggle changes pressed state | pressed=True->False active-name='Уведомления смены трека' | PASS | settings/settings-08-Уведомления-смены-трека.png |
| P118 | settings | toggle Точная подсветка слов | advanced toggle changes pressed state | pressed=False->True active-name='Точная подсветка слов' | PASS | settings/settings-08-Точная-подсветка-слов.png |
| P119 | settings | toggle Автообновление | advanced toggle changes pressed state | pressed=True->False active-name='Автообновление' | PASS | settings/settings-08-Автообновление.png |
| P120 | settings | toggle Отладочная панель | advanced toggle changes pressed state | pressed=False->True active-name='Отладочная панель: вкл' | PASS | settings/settings-08-Отладочная-панель.png |
| P121 | settings | action Очистить обложки | local/non-mutating settings action completes without losing shell | clicked=True nodes=117 | PASS | settings/settings-09-Очистить-обложки.png |
| P122 | settings | action Очистить историю | local/non-mutating settings action completes without losing shell | clicked=True nodes=117 | PASS | settings/settings-09-Очистить-историю.png |
| P123 | settings | action Скопировать диагностику | local/non-mutating settings action completes without losing shell | clicked=True nodes=117 | PASS | settings/settings-09-Скопировать-диагностику.png |
| P124 | settings | action Проверить | local/non-mutating settings action completes without losing shell | clicked=True nodes=117 | PASS | settings/settings-09-Проверить.png |
| P125 | settings | action Что нового | local/non-mutating settings action completes without losing shell | clicked=True nodes=118 | PASS | settings/settings-09-Что-нового.png |
| P126 | settings | external action Открыть папку кеша | external browser/file-manager integration | not clicked in evidence run because it would leave the controlled app fixture; implementation presence is verified in AT-SPI tree | UNSUPPORTED |  |
| P127 | settings | external action Сообщить о проблеме | external browser/file-manager integration | not clicked in evidence run because it would leave the controlled app fixture; implementation presence is verified in AT-SPI tree | UNSUPPORTED |  |
| P128 | settings | external action Открыть GitHub Issues | external browser/file-manager integration | not clicked in evidence run because it would leave the controlled app fixture; implementation presence is verified in AT-SPI tree | UNSUPPORTED |  |
| P129 | settings | synthetic fixture logout | logout control returns isolated fixture profile to sign-in UI | login-visible=True | PASS | settings/settings-10-synthetic-logout.png |
| P130 | keyboard | ctrl+1 navigation | documented navigation hotkey changes screen without crashing | nodes=27 | PASS | keyboard/keyboard-01-home.png |
| P131 | keyboard | ctrl+2 navigation | documented navigation hotkey changes screen without crashing | nodes=25 | PASS | keyboard/keyboard-01-wave.png |
| P132 | keyboard | ctrl+3 navigation | documented navigation hotkey changes screen without crashing | nodes=68 | PASS | keyboard/keyboard-01-library.png |
| P133 | keyboard | ctrl+4 navigation | documented navigation hotkey changes screen without crashing | nodes=24 | PASS | keyboard/keyboard-01-chart.png |
| P134 | keyboard | ctrl+5 navigation | documented navigation hotkey changes screen without crashing | nodes=29 | PASS | keyboard/keyboard-01-settings.png |
| P135 | keyboard | ctrl+6 navigation | documented navigation hotkey changes screen without crashing | nodes=23 | PASS | keyboard/keyboard-01-stations.png |
| P136 | keyboard | Ctrl+F search focus | Ctrl+F focuses search input | entries=1 | PASS | keyboard/keyboard-02-ctrl-f-search.png |
| P137 | keyboard | Ctrl+Tab search filter | Ctrl+Tab cycles search result filter to Tracks and exposes selected state | tracks-filter-states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | keyboard/keyboard-03-search-filter-cycled.png |
| P138 | keyboard | fixture playback for hotkeys | synthetic playback starts before keyboard transport checks | started=True | PASS | keyboard/keyboard-04-playback-started.png |
| P139 | keyboard | Space pause | Space toggles pause | position=10.11111068725586->10.11111068725586 | PASS | keyboard/keyboard-05-space-pause.png |
| P140 | keyboard | K resume/play toggle | K toggles playback back on | position=10.11111068725586->20.22222137451172 | PASS | keyboard/keyboard-06-k-resume.png |
| P141 | keyboard | Right seek forward | Right seeks forward when list focus is inactive | position=20.22222137451172->358.5555419921875 | PASS | keyboard/keyboard-07-right-seek.png |
| P142 | keyboard | Up/Down volume | plain Up/Down adjust volume before list keyboard focus | volume=82.0->90.0->82.0 | PASS | keyboard/keyboard-08-volume-up-down.png |
| P143 | keyboard | Ctrl+Up/Down volume | Ctrl+Up/Down adjust volume | volume=82.0->90.0->82.0 | PASS | keyboard/keyboard-09-ctrl-volume.png |
| P144 | keyboard | s Перемешать | hotkey changes pressed toggle state | pressed=False->True active-control='Перемешать' | PASS | keyboard/keyboard-10-shuffle.png |
| P145 | keyboard | r Повтор | hotkey changes pressed toggle state | pressed=False->True active-control='Повтор' | PASS | keyboard/keyboard-10-repeat.png |
| P146 | keyboard | m Выключить звук | hotkey changes pressed toggle state | pressed=False->True active-control='Включить звук' | PASS | keyboard/keyboard-10-mute.png |
| P147 | keyboard | ctrl+l Лайк текущего трека | hotkey changes pressed toggle state | pressed=True->False active-control='Лайк текущего трека' | PASS | keyboard/keyboard-10-like.png |
| P148 | keyboard | N next track | N advances queue from synthetic Alpha to Beta | position=181.77777099609375->3.6666667461395264; beta-metadata=True | PASS | keyboard/keyboard-11-n-next.png |
| P149 | keyboard | P previous track | P returns from synthetic Beta to Alpha | alpha-metadata=True | PASS | keyboard/keyboard-12-p-previous.png |
| P150 | keyboard | Ctrl+Q queue | Ctrl+Q opens queue | rows=7 | PASS | keyboard/keyboard-13-ctrl-q-queue.png |
| P151 | keyboard | W fullscreen player | W opens fullscreen now-playing | close-visible=True | PASS | keyboard/keyboard-14-w-fullscreen.png |
| P152 | keyboard | Ctrl+Shift+M mini player | mini-player hotkey compacts window | geometry=460x168 | PASS | keyboard/keyboard-15-mini.png |
| P153 | keyboard | Enter row focus/activation | Enter establishes row keyboard focus before activation | states=['enabled', 'selectable', 'selected', 'sensitive', 'showing', 'visible'] | PASS | keyboard/keyboard-16-row-enter-focus.png |
| P154 | keyboard | Down row movement after focus | Down moves row focus after initial Enter | states=['enabled', 'selectable', 'selected', 'sensitive', 'showing', 'visible'] | PASS | keyboard/keyboard-17-row-down.png |
| P155 | keyboard | Menu key row context | Menu key opens focused row context menu | menu-open=True | PASS | keyboard/keyboard-18-menu-key-context.png |
| P156 | keyboard | Shift+F10 row context | Shift+F10 opens focused row context menu | menu-open=True | PASS | keyboard/keyboard-19-shift-f10-context.png |
| P157 | keyboard | Ctrl/Shift+Enter row queue actions | focused track is queued next/end | queue-rows=9 | PASS | keyboard/keyboard-20-row-queue-hotkeys.png |
| P158 | keyboard | Ctrl+T track radio | track radio starts from service metadata | synthetic fixture has no authorized radio session; external protected streaming forbidden | BLOCKED | keyboard/keyboard-21-track-radio-attempt.png |
| P159 | keyboard | Ctrl+B bookmark | podcast/book bookmark hotkey | requires nonmusic playback position semantics; not fully deterministic in current fixture matrix | BLOCKED |  |
| P160 | keyboard | Ctrl+[ / Ctrl+] speed | playback speed adjustment | speed control is primarily nonmusic/service-state dependent; settings speed choices covered manually | PARTIAL |  |
| P161 | keyboard | physical OS media keys | hardware/media-key events | headless VM cannot inject physical multimedia keys; Linux MPRIS PlayPause is separately tested | UNSUPPORTED |  |
| P162 | keyboard | Tab/focus traversal | logical tab order through controls | spot-checked through focused entries/buttons; exhaustive every-control tab-order comparison remains manual visual PARTIAL | PARTIAL |  |
