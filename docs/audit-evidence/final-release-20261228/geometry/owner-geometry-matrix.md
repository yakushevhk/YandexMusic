# Owner acceptance geometry/reference matrix

Real Linux X11 GPUI evidence; loopback synthetic fixtures only. Canonical reference: sidebar 204/72, nav row 192×48, player strip 80, home hero desktop 56vh/min500 and compact 42vh clamp 180-280.

| theme | width | screen | check | status | detail | capture |
|---|---:|---|---|---|---|---|
| dark | 1024 | shell | sidebar geometry | PASS | geom=1024x800 nav=(33, 343, 192, 48); canonical expanded nav row 192x48 inside intentional 204 px sidebar |  |
| dark | 1024 | home | route renders | PASS | marker='Тренды' visible=True forbidden=None:False nodes=28 | dark/1024x800-home.png |
| dark | 1024 | wave | route renders | PASS | marker='Настроить' visible=True forbidden='Тренды':False nodes=26 | dark/1024x800-wave.png |
| dark | 1024 | library | route renders | PASS | marker='Обзор' visible=True forbidden=None:False nodes=64 | dark/1024x800-library.png |
| dark | 1024 | search | route renders | PASS | marker='Трек, альбом, исполнитель' visible=True forbidden=None:False nodes=26 | dark/1024x800-search.png |
| dark | 1024 | chart | route renders | PASS | marker='Synthetic Fixture — Synthetic Chart Tone' visible=True forbidden=None:False nodes=26 | dark/1024x800-chart.png |
| dark | 1024 | settings | route renders | PASS | marker='Включить lite-версию' visible=True forbidden=None:False nodes=30 | dark/1024x800-settings.png |
| dark | 1024 | stations | route renders | PASS | marker='Synthetic Station' visible=True forbidden=None:False nodes=25 | dark/1024x800-stations.png |
| dark | 1024 | shell | keyboard focus visible | PASS | focused=['Свернуть панель'] | dark/1024x800-keyboard-focus.png |
| dark | 1280 | shell | sidebar geometry | PASS | geom=1280x800 nav=(33, 343, 192, 48); canonical expanded nav row 192x48 inside intentional 204 px sidebar |  |
| dark | 1280 | home | route renders | PASS | marker='Тренды' visible=True forbidden=None:False nodes=28 | dark/1280x800-home.png |
| dark | 1280 | wave | route renders | PASS | marker='Настроить' visible=True forbidden='Тренды':False nodes=26 | dark/1280x800-wave.png |
| dark | 1280 | library | route renders | PASS | marker='Обзор' visible=True forbidden=None:False nodes=69 | dark/1280x800-library.png |
| dark | 1280 | search | route renders | PASS | marker='Трек, альбом, исполнитель' visible=True forbidden=None:False nodes=26 | dark/1280x800-search.png |
| dark | 1280 | chart | route renders | PASS | marker='Synthetic Fixture — Synthetic Chart Tone' visible=True forbidden=None:False nodes=26 | dark/1280x800-chart.png |
| dark | 1280 | settings | route renders | PASS | marker='Включить lite-версию' visible=True forbidden=None:False nodes=30 | dark/1280x800-settings.png |
| dark | 1280 | stations | route renders | PASS | marker='Synthetic Station' visible=True forbidden=None:False nodes=25 | dark/1280x800-stations.png |
| dark | 1280 | shell | keyboard focus visible | PASS | focused=['Свернуть панель'] | dark/1280x800-keyboard-focus.png |
| dark | 1440 | shell | sidebar geometry | PASS | geom=1440x900 nav=(33, 343, 192, 48); canonical expanded nav row 192x48 inside intentional 204 px sidebar |  |
| dark | 1440 | home | route renders | PASS | marker='Тренды' visible=True forbidden=None:False nodes=28 | dark/1440x900-home.png |
| dark | 1440 | wave | route renders | PASS | marker='Настроить' visible=True forbidden='Тренды':False nodes=26 | dark/1440x900-wave.png |
| dark | 1440 | library | route renders | PASS | marker='Обзор' visible=True forbidden=None:False nodes=69 | dark/1440x900-library.png |
| dark | 1440 | search | route renders | PASS | marker='Трек, альбом, исполнитель' visible=True forbidden=None:False nodes=26 | dark/1440x900-search.png |
| dark | 1440 | chart | route renders | PASS | marker='Synthetic Fixture — Synthetic Chart Tone' visible=True forbidden=None:False nodes=26 | dark/1440x900-chart.png |
| dark | 1440 | settings | route renders | PASS | marker='Включить lite-версию' visible=True forbidden=None:False nodes=30 | dark/1440x900-settings.png |
| dark | 1440 | stations | route renders | PASS | marker='Synthetic Station' visible=True forbidden=None:False nodes=25 | dark/1440x900-stations.png |
| dark | 1440 | shell | keyboard focus visible | PASS | focused=['Свернуть панель'] | dark/1440x900-keyboard-focus.png |
| dark | 600 | shell | sidebar geometry | PASS | geom=600x520 nav=(29, 275, 48, 36); compact sidebar/nav geometry remains inside window |  |
| dark | 600 | home | route renders | PASS | marker='Тренды' visible=True forbidden=None:False nodes=21 | dark/600x520-home.png |
| dark | 600 | wave | route renders | PASS | marker='Настроить' visible=True forbidden='Тренды':False nodes=19 | dark/600x520-wave.png |
| dark | 600 | library | route renders | PASS | marker='Обзор' visible=True forbidden=None:False nodes=49 | dark/600x520-library.png |
| dark | 600 | search | route renders | PASS | marker='Трек, альбом, исполнитель' visible=True forbidden=None:False nodes=19 | dark/600x520-search.png |
| dark | 600 | chart | route renders | PASS | marker='Synthetic Fixture — Synthetic Chart Tone' visible=True forbidden=None:False nodes=19 | dark/600x520-chart.png |
| dark | 600 | settings | route renders | PASS | marker='Включить lite-версию' visible=True forbidden=None:False nodes=23 | dark/600x520-settings.png |
| dark | 600 | stations | route renders | PASS | marker='Synthetic Station' visible=True forbidden=None:False nodes=18 | dark/600x520-stations.png |
| dark | 600 | shell | keyboard focus visible | PASS | focused=['Развернуть панель'] | dark/600x520-keyboard-focus.png |
| dark | 1024 | player | local tone playback and bottom-strip geometry | PASS | liked-hero-click=True position=2.1500000381469726 next=(545, 705, 44, 44) height=800 | dark/1024-player-local-tone.png |
| dark | 1024 | play queue | play queue opens over the same player scenario | PASS | visible=True rows=7 | dark/1024-play-queue.png |
| dark | 1024 | playlist | playlist detail route and controls | PASS | card='Synthetic Fixture Playlist, 7 треков' clicked=True | dark/1024-playlist-detail.png |
| dark | 1024 | artists | artist detail route and controls | PASS | card='Synthetic Fixture, ' clicked=True | dark/1024-artist-detail.png |
| dark | 1024 | onboarding | first-run onboarding dialog and theme color | PASS | visible=True modal-luminance=40.7 | dark-onboarding/dark-1024-onboarding.png |
| light | 1024 | shell | sidebar geometry | PASS | geom=1024x800 nav=(33, 343, 192, 48); canonical expanded nav row 192x48 inside intentional 204 px sidebar |  |
| light | 1024 | home | route renders | PASS | marker='Тренды' visible=True forbidden=None:False nodes=28 | light/1024x800-home.png |
| light | 1024 | wave | route renders | PASS | marker='Настроить' visible=True forbidden='Тренды':False nodes=26 | light/1024x800-wave.png |
| light | 1024 | library | route renders | PASS | marker='Обзор' visible=True forbidden=None:False nodes=64 | light/1024x800-library.png |
| light | 1024 | search | route renders | PASS | marker='Трек, альбом, исполнитель' visible=True forbidden=None:False nodes=26 | light/1024x800-search.png |
| light | 1024 | chart | route renders | PASS | marker='Synthetic Fixture — Synthetic Chart Tone' visible=True forbidden=None:False nodes=26 | light/1024x800-chart.png |
| light | 1024 | settings | route renders | PASS | marker='Включить lite-версию' visible=True forbidden=None:False nodes=30 | light/1024x800-settings.png |
| light | 1024 | stations | route renders | PASS | marker='Synthetic Station' visible=True forbidden=None:False nodes=25 | light/1024x800-stations.png |
| light | 1024 | shell | keyboard focus visible | PASS | focused=['Свернуть панель'] | light/1024x800-keyboard-focus.png |
| light | 1280 | shell | sidebar geometry | PASS | geom=1280x800 nav=(33, 343, 192, 48); canonical expanded nav row 192x48 inside intentional 204 px sidebar |  |
| light | 1280 | home | route renders | PASS | marker='Тренды' visible=True forbidden=None:False nodes=28 | light/1280x800-home.png |
| light | 1280 | wave | route renders | PASS | marker='Настроить' visible=True forbidden='Тренды':False nodes=26 | light/1280x800-wave.png |
| light | 1280 | library | route renders | PASS | marker='Обзор' visible=True forbidden=None:False nodes=69 | light/1280x800-library.png |
| light | 1280 | search | route renders | PASS | marker='Трек, альбом, исполнитель' visible=True forbidden=None:False nodes=26 | light/1280x800-search.png |
| light | 1280 | chart | route renders | PASS | marker='Synthetic Fixture — Synthetic Chart Tone' visible=True forbidden=None:False nodes=26 | light/1280x800-chart.png |
| light | 1280 | settings | route renders | PASS | marker='Включить lite-версию' visible=True forbidden=None:False nodes=30 | light/1280x800-settings.png |
| light | 1280 | stations | route renders | PASS | marker='Synthetic Station' visible=True forbidden=None:False nodes=25 | light/1280x800-stations.png |
| light | 1280 | shell | keyboard focus visible | PASS | focused=['Свернуть панель'] | light/1280x800-keyboard-focus.png |
| light | 1440 | shell | sidebar geometry | PASS | geom=1440x900 nav=(33, 343, 192, 48); canonical expanded nav row 192x48 inside intentional 204 px sidebar |  |
| light | 1440 | home | route renders | PASS | marker='Тренды' visible=True forbidden=None:False nodes=28 | light/1440x900-home.png |
| light | 1440 | wave | route renders | PASS | marker='Настроить' visible=True forbidden='Тренды':False nodes=26 | light/1440x900-wave.png |
| light | 1440 | library | route renders | PASS | marker='Обзор' visible=True forbidden=None:False nodes=69 | light/1440x900-library.png |
| light | 1440 | search | route renders | PASS | marker='Трек, альбом, исполнитель' visible=True forbidden=None:False nodes=26 | light/1440x900-search.png |
| light | 1440 | chart | route renders | PASS | marker='Synthetic Fixture — Synthetic Chart Tone' visible=True forbidden=None:False nodes=26 | light/1440x900-chart.png |
| light | 1440 | settings | route renders | PASS | marker='Включить lite-версию' visible=True forbidden=None:False nodes=30 | light/1440x900-settings.png |
| light | 1440 | stations | route renders | PASS | marker='Synthetic Station' visible=True forbidden=None:False nodes=25 | light/1440x900-stations.png |
| light | 1440 | shell | keyboard focus visible | PASS | focused=['Свернуть панель'] | light/1440x900-keyboard-focus.png |
| light | 600 | shell | sidebar geometry | PASS | geom=600x520 nav=(29, 275, 48, 36); compact sidebar/nav geometry remains inside window |  |
| light | 600 | home | route renders | PASS | marker='Тренды' visible=True forbidden=None:False nodes=21 | light/600x520-home.png |
| light | 600 | wave | route renders | PASS | marker='Настроить' visible=True forbidden='Тренды':False nodes=19 | light/600x520-wave.png |
| light | 600 | library | route renders | PASS | marker='Обзор' visible=True forbidden=None:False nodes=49 | light/600x520-library.png |
| light | 600 | search | route renders | PASS | marker='Трек, альбом, исполнитель' visible=True forbidden=None:False nodes=19 | light/600x520-search.png |
| light | 600 | chart | route renders | PASS | marker='Synthetic Fixture — Synthetic Chart Tone' visible=True forbidden=None:False nodes=19 | light/600x520-chart.png |
| light | 600 | settings | route renders | PASS | marker='Включить lite-версию' visible=True forbidden=None:False nodes=23 | light/600x520-settings.png |
| light | 600 | stations | route renders | PASS | marker='Synthetic Station' visible=True forbidden=None:False nodes=18 | light/600x520-stations.png |
| light | 600 | shell | keyboard focus visible | PASS | focused=['Развернуть панель'] | light/600x520-keyboard-focus.png |
| light | 1024 | player | local tone playback and bottom-strip geometry | PASS | liked-hero-click=True position=2.16 next=(545, 705, 44, 44) height=800 | light/1024-player-local-tone.png |
| light | 1024 | play queue | play queue opens over the same player scenario | PASS | visible=True rows=7 | light/1024-play-queue.png |
| light | 1024 | playlist | playlist detail route and controls | PASS | card='Synthetic Fixture Playlist, 7 треков' clicked=True | light/1024-playlist-detail.png |
| light | 1024 | artists | artist detail route and controls | PASS | card='Synthetic Fixture, ' clicked=True | light/1024-artist-detail.png |
| light | 1024 | onboarding | first-run onboarding dialog and theme color | PASS | visible=True modal-luminance=225.2 | light-onboarding/light-1024-onboarding.png |

Counts: `{"PASS": 82}`
