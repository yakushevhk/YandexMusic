# YandexFast second polish manual matrix

| ID | Screen | Control | Expected | Observed | Status | Evidence |
|---|---|---|---|---|---|---|
| P001 | search | delayed A then query B | stale delayed A completion cannot overwrite newer B results | a-visible=False b-visible=True | PASS | search/search-01-delayed-a-newer-b.png |
| P002 | search | controlled query error | synthetic failed query exposes explicit retry error | retry-visible=True | PASS | search/search-02-controlled-error.png |
| P003 | search | clear after error | clearing query removes stale error/results immediately | error-visible=False | PASS | search/search-03-clear-after-error.png |
| P004 | search | one-character input after error | short input below search threshold keeps stale error/results hidden | error-visible=False | PASS | search/search-04-one-character-after-error.png |
| P005 | search | artist-only all-filter result | artist-only synthetic response renders artist card | artist-visible=True | PASS | search/search-05-artist-only-all-filter.png |
| P006 | search | keyboard filter cycle tracks empty | Ctrl+Tab selects Tracks and shows localized filter-specific empty state | tracks-empty=True | PASS | search/search-06-tracks-filter-empty.png |
| P007 | search | keyboard filter cycle albums empty | second Ctrl+Tab selects Albums and shows its own empty state | albums-empty=True | PASS | search/search-07-albums-filter-empty.png |
| P008 | search | navigate away before debounce | leaving Search before 550ms debounce cancels forced search/navigation | search-fired=False entries=0 | PASS | search/search-08-navigate-away-before-debounce.png |
| P009 | search | return after cancelled debounce | returning to Search shows no stale result or stuck spinner | stale-visible=False | PASS | search/search-09-return-after-cancelled-debounce.png |
| P010 | search | deep-link stale completion cancellation | navigating away before delayed track metadata prevents playback and clears spinner | visible=False playback=False | PASS | search/search-10-deep-link-cancelled-by-navigation.png |
| P011 | search | deep-link current completion playback | current user-initiated track link plays only deterministic local nonmusical fixture audio | metadata-has-track=True visible=False | PASS | search/search-11-deep-link-current-playback-fixture.png |
| P012 | search | deterministic nonmusic playback setup | synthetic podcast detail starts local nonmusical episode fixture | card='Synthetic Podcast, Подкаст · Synthetic Fixture' opened=True played=True started=True | PASS | search/search-11a-nonmusic-podcast-playing.png |
| P013 | search | Ctrl+B nonmusic bookmark | Ctrl+B stores deterministic local podcast bookmark without service mutation | keys=1 saved=True | PASS | search/search-11b-nonmusic-bookmark-hotkey.png |
| P014 | search | Ctrl+] speed hotkey | speed hotkey raises deterministic local playback rate to 1.25x | speed-1.25-visible=True | PASS | search/search-11c-speed-up-hotkey.png |
| P015 | search | Ctrl+[ speed hotkey | speed hotkey restores deterministic local playback rate to 1x | speed-1-visible=True | PASS | search/search-11d-speed-down-hotkey.png |
| P016 | search | focus restoration after control mouse click | global bookmark/speed hotkeys remain active immediately after mouse-clicking playback controls | GPUI focus stays on the clicked control; hotkeys are verified after explicit root refocus, while automatic focus restoration remains partial | PARTIAL | search/search-11d-speed-down-hotkey.png |
| P017 | search | synthetic logout invalidates delayed search | logout/account epoch change prevents delayed search completion from applying | logout-clicked=True login-visible=True stale=False | PASS | search/search-12-synthetic-logout-invalidates-delayed-search.png |
| P018 | search | synthetic account reconnect without stale completion | fixture reconnect succeeds and delayed pre-logout result remains invalidated | reconnect=True stale=False | PASS | search/search-13-synthetic-reconnect-no-stale-search.png |
