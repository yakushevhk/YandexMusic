# YandexFast second polish manual matrix

| ID | Screen | Control | Expected | Observed | Status | Evidence |
|---|---|---|---|---|---|---|
| P001 | keyboard | Tab/Shift+Tab shell traversal | physical Tab traverses deterministic shell controls in order and Shift+Tab reverses | forward=['Свернуть панель', 'Поиск', 'Моя волна', 'Для вас и Тренды', 'Книги и подкасты', 'Коллекция', 'Мне нравится', 'Плейлист Synthetic Fixture Playlist', 'Альбом Synthetic Fixture Album', 'Артист Synthetic Fixture', 'Аккаунт', 'Моя волна'] backward=['Аккаунт', 'Артист Synthetic Fixture', 'Альбом Synthetic Fixture Album', 'Плейлист Synthetic Fixture Playlist'] | PASS | keyboard/keyboard-22-tab-shift-tab-shell-traversal.png |
| P002 | keyboard | ctrl+1 navigation | documented navigation hotkey changes screen without crashing | nodes=27 | PASS | keyboard/keyboard-01-home.png |
| P003 | keyboard | ctrl+2 navigation | documented navigation hotkey changes screen without crashing | nodes=25 | PASS | keyboard/keyboard-01-wave.png |
| P004 | keyboard | ctrl+3 navigation | documented navigation hotkey changes screen without crashing | nodes=68 | PASS | keyboard/keyboard-01-library.png |
| P005 | keyboard | ctrl+4 navigation | documented navigation hotkey changes screen without crashing | nodes=25 | PASS | keyboard/keyboard-01-chart.png |
| P006 | keyboard | ctrl+5 navigation | documented navigation hotkey changes screen without crashing | nodes=29 | PASS | keyboard/keyboard-01-settings.png |
| P007 | keyboard | ctrl+6 navigation | documented navigation hotkey changes screen without crashing | nodes=24 | PASS | keyboard/keyboard-01-stations.png |
| P008 | keyboard | Ctrl+F search focus | Ctrl+F focuses search input | entries=1 | PASS | keyboard/keyboard-02-ctrl-f-search.png |
| P009 | keyboard | Ctrl+Tab search filter | Ctrl+Tab cycles search result filter to Tracks and exposes selected state | tracks-filter-states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | keyboard/keyboard-03-search-filter-cycled.png |
| P010 | keyboard | fixture playback for hotkeys | synthetic playback starts before keyboard transport checks | started=True | PASS | keyboard/keyboard-04-playback-started.png |
| P011 | keyboard | Space pause | Space toggles pause | position=1.2899999713897705->1.2899999713897705 | PASS | keyboard/keyboard-05-space-pause.png |
| P012 | keyboard | K resume/play toggle | K toggles playback back on | position=1.2899999713897705->1.7450000381469726 | PASS | keyboard/keyboard-06-k-resume.png |
| P013 | keyboard | Right seek forward | Right seeks forward when list focus is inactive | position=1.7450000381469726->16.74500015258789 | PASS | keyboard/keyboard-07-right-seek.png |
| P014 | keyboard | Up/Down volume | plain Up/Down adjust volume before list keyboard focus | volume=82.0->90.0->82.0 | PASS | keyboard/keyboard-08-volume-up-down.png |
| P015 | keyboard | Ctrl+Up/Down volume | Ctrl+Up/Down adjust volume | volume=82.0->90.0->82.0 | PASS | keyboard/keyboard-09-ctrl-volume.png |
| P016 | keyboard | s Перемешать | hotkey changes pressed toggle state | pressed=False->True active-control='Перемешать' | PASS | keyboard/keyboard-10-shuffle.png |
| P017 | keyboard | r Повтор | hotkey changes pressed toggle state | pressed=False->True active-control='Повтор' | PASS | keyboard/keyboard-10-repeat.png |
| P018 | keyboard | m Выключить звук | hotkey changes pressed toggle state | pressed=False->True active-control='Включить звук' | PASS | keyboard/keyboard-10-mute.png |
| P019 | keyboard | ctrl+l Лайк текущего трека | hotkey changes pressed toggle state | pressed=True->False active-control='Лайк текущего трека' | PASS | keyboard/keyboard-10-like.png |
| P020 | keyboard | N next track | N advances queue from synthetic Alpha to Beta | position=3.3200000381469725->0.5649999904632568; beta-metadata=True | PASS | keyboard/keyboard-11-n-next.png |
| P021 | keyboard | P previous track | P returns from synthetic Beta to Alpha | alpha-metadata=True | PASS | keyboard/keyboard-12-p-previous.png |
| P022 | keyboard | Ctrl+Q queue | Ctrl+Q opens queue | rows=7 | PASS | keyboard/keyboard-13-ctrl-q-queue.png |
| P023 | keyboard | W fullscreen player | W opens fullscreen now-playing | close-visible=True | PASS | keyboard/keyboard-14-w-fullscreen.png |
| P024 | keyboard | Ctrl+Shift+M mini player | mini-player hotkey compacts window | geometry=460x168 | PASS | keyboard/keyboard-15-mini.png |
| P025 | keyboard | Enter row focus/activation | Enter establishes row keyboard focus before activation | states=['enabled', 'selectable', 'selected', 'sensitive', 'showing', 'visible'] | PASS | keyboard/keyboard-16-row-enter-focus.png |
| P026 | keyboard | Down row movement after focus | Down moves row focus after initial Enter | states=['enabled', 'selectable', 'selected', 'sensitive', 'showing', 'visible'] | PASS | keyboard/keyboard-17-row-down.png |
| P027 | keyboard | Menu key row context | Menu key opens focused row context menu | menu-open=True | PASS | keyboard/keyboard-18-menu-key-context.png |
| P028 | keyboard | Shift+F10 row context | Shift+F10 opens focused row context menu | menu-open=True | PASS | keyboard/keyboard-19-shift-f10-context.png |
| P029 | keyboard | Ctrl/Shift+Enter row queue actions | focused track is queued next/end | queue-rows=9 | PASS | keyboard/keyboard-20-row-queue-hotkeys.png |
| P030 | keyboard | Ctrl+T track radio | track radio starts from service metadata | synthetic fixture has no authorized radio session; external protected streaming forbidden | BLOCKED | keyboard/keyboard-21-track-radio-attempt.png |
| P031 | keyboard | Ctrl+B bookmark | podcast/book bookmark hotkey | covered deterministically in focused search/nonmusic fixture phase with local WAV and local bookmarks.json evidence | PASS |  |
| P032 | keyboard | Ctrl+[ / Ctrl+] speed | playback speed adjustment | covered deterministically in focused search/nonmusic fixture phase with local WAV and pressed speed state evidence | PASS |  |
| P033 | keyboard | physical OS media keys | hardware/media-key events | headless VM cannot inject physical multimedia keys; Linux MPRIS PlayPause is separately tested | UNSUPPORTED |  |
