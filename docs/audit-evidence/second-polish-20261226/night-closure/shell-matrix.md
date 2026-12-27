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
| P010 | shell | keyboard navigation Чарт | section opens; catalog metadata is external-service dependent | nodes=25, explicit-state=True | PARTIAL | shell/shell-09-nav-chart.png |
| P011 | shell | keyboard navigation Радиостанции | section opens; catalog metadata is external-service dependent | nodes=24, explicit-state=True | PARTIAL | shell/shell-10-nav-stations.png |
| P012 | shell | account menu rows | account menu exposes management/settings/support/language/appearance/logout rows | missing=[] | PASS | shell/shell-11-account-menu.png |
| P013 | shell | account appearance submenu | appearance row expands theme choices | theme-choice-visible=True | PASS | shell/shell-12-account-appearance-submenu.png |
| P014 | shell | account appearance light choice | light theme choice applies immediately | mean-luminance=205.0 | PASS | shell/shell-12a-account-appearance-light.png |
| P015 | shell | account appearance dark restore | dark theme choice restores dark chrome | mean-luminance=58.4 | PASS | shell/shell-12b-account-appearance-dark-restored.png |
| P016 | shell | command palette open/commands | Ctrl+K opens focused palette with navigation and settings commands | entries=1 missing=[] | PASS | shell/shell-13-command-palette.png |
| P017 | shell | command palette filtering | typing filters commands deterministically | settings-command=True | PASS | shell/shell-14-command-palette-filtered.png |
| P018 | shell | command palette activation | activating settings command opens settings | settings-open=True | PASS | shell/shell-15-command-palette-open-settings.png |
| P019 | shell | search error surface | controlled metadata failure exposes retryable error state | retry-visible=True | PASS | shell/shell-15a-search-error.png |
| P020 | shell | search error retry/recovery | retry click recovers to deterministic synthetic results | clicked=True recovered=True | PASS | shell/shell-15b-search-error-retry-recovery.png |
| P021 | shell | loading transient state | controlled delayed metadata exposes loading before results | loading-visible=True | PASS | shell/shell-15c-search-loading-transient.png |
| P022 | shell | loading recovery | delayed metadata completion renders synthetic results without stuck spinner | recovered=True | PASS | shell/shell-15d-search-loading-recovered.png |
| P023 | shell | simulated offline state | controlled offline transport exposes retryable error | retry-visible=True | PASS | shell/shell-15e-search-simulated-offline.png |
| P024 | shell | simulated offline/restored transition | restored loopback transport returns deterministic results | clicked=True restored=True | PASS | shell/shell-15f-search-simulated-restored.png |
| P025 | shell | window resize 900x800 | window remains mapped and interactive after physical resize | geometry=900x800 nodes=27 | PASS | shell/shell-16-resize-900.png |
| P026 | shell | window resize 1120x800 | window remains mapped and interactive after physical resize | geometry=1120x800 nodes=27 | PASS | shell/shell-16-resize-1120.png |
| P027 | shell | window resize 1440x800 | window remains mapped and interactive after physical resize | geometry=1440x800 nodes=27 | PASS | shell/shell-16-resize-1440.png |
| P028 | shell | tooltips | hover tooltip text for controls | Linux GPUI UI exposes no tooltip nodes except tray tooltip; tray is unsupported in this headless VM | UNSUPPORTED |  |
