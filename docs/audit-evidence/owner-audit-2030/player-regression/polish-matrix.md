# YandexFast second polish manual matrix

| ID | Screen | Control | Expected | Observed | Status | Evidence |
|---|---|---|---|---|---|---|
| P001 | player | start deterministic playback | synthetic WAV queue starts and seek position advances | position=1.329999990463257 | PASS | player/player-01-fixture-playing.png |
| P002 | player | physical pause button | mouse click pauses and position stops advancing | position=1.499999942779541->1.499999942779541 | PASS | player/player-02-physical-pause.png |
| P003 | player | physical resume button | second mouse click resumes playback control | position=1.499999942779541->2.129999942779541 | PASS | player/player-03-physical-resume.png |
| P004 | player | mouse drag seek slider | dragging seek slider commits a later deterministic position | input=True position=2.470000019073486->33.14499938964844 | PASS | player/player-04-mouse-drag-seek.png |
| P005 | player | Перемешать toggle | transport toggle changes pressed accessibility state | clicked=True pressed=False->True | PASS | player/player-05-shuffle-toggle.png |
| P006 | player | Повтор toggle | transport toggle changes pressed accessibility state | clicked=True pressed=False->True | PASS | player/player-05-repeat-toggle.png |
| P007 | player | Лайк текущего трека toggle | transport toggle changes pressed accessibility state | clicked=True pressed=True->False | PASS | player/player-05-like-toggle.png |
| P008 | player | Не нравится action | dislike acts on synthetic fixture and skips to next queued track | clicked=True position=36.9->0.7899999904632568 | PASS | player/player-05-dislike-skip.png |
| P009 | player | mute toggle | mute button exposes/changes pressed state | states-before-volume=82.0 pressed=True | PASS | player/player-06-mute-toggle.png |
| P010 | player | player more menu | quality choices and EQ control are exposed | missing=[] | PASS | player/player-07-more-menu.png |
| P011 | player | stream quality choice | quality choice activates and exposes selected state | states=['enabled', 'focusable', 'pressed', 'sensitive', 'showing', 'visible'] | PASS | player/player-08-quality-efficient.png |
| P012 | player | player EQ toggle | EQ toggle changes pressed state | pressed=False->True | PASS | player/player-09-eq-toggle.png |
| P013 | player | queue overlay open | queue button opens real queue rows and reorder controls | rows=7 reorder=True | PASS | player/player-10-queue-overlay.png |
| P014 | player | queue ctrl-click selection controls | Ctrl+click selects a queue row and exposes remove/clear-selection controls | selected-click=True remove=True clear=True | PASS | player/player-10a-queue-selection.png |
| P015 | player | queue clear selection | clear-selection button removes queue multi-selection bar without deleting rows | cleared=True | PASS | player/player-10b-queue-clear-selection.png |
| P016 | player | queue remove selected | remove-selected deletes only the selected synthetic queue row | rows=7->6 | PASS | player/player-10c-queue-remove-selected.png |
| P017 | player | queue move-down control | move-down physically reorders first synthetic queue row | first='Synthetic Fixture — Synthetic Tone Beta'->'Synthetic Fixture — Synthetic Tone Gamma' | PASS | player/player-11-queue-move-down.png |
| P018 | player | current track context menu | player ellipsis opens track actions | present=['Слушать', 'Играть следующим', 'Добавить в конец очереди', 'Радио по треку'] | PASS | player/player-12-current-track-menu.png |
| P019 | player | context-menu action focus restore | W hotkey still works after clicking a deferred-close context menu action | clicked=True sidebar-hidden=True | PASS | player/player-13-fullscreen.png |
| P020 | player | fullscreen player controls | fullscreen hides normal sidebar and exposes transport/queue/like/close controls | missing=[] sidebar-hidden=True | PASS | player/player-13-fullscreen.png |
| P021 | player | fullscreen poster hover controls | hover keeps fullscreen poster transport overlay visible | captured hover state after physical mouse move | PASS | player/player-14-fullscreen-hover-controls.png |
| P022 | player | fullscreen pause control | fullscreen center pause button pauses synthetic playback | clicked=True status='s "Paused"' | PASS | player/player-14a-fullscreen-pause-control.png |
| P023 | player | fullscreen resume control | same fullscreen center button resumes synthetic playback | clicked=True status='s "Playing"' | PASS | player/player-14b-fullscreen-resume-control.png |
| P024 | player | fullscreen next control | fullscreen next button advances/restarts deterministic synthetic playback | clicked=True position=17.235->0.0 metadata-changed=False | PASS | player/player-14c-fullscreen-next-control.png |
| P025 | player | fullscreen previous control | fullscreen previous button invokes previous/restart behavior on deterministic synthetic playback | clicked=True position=0.0->0.0 metadata-changed=False | PASS | player/player-14d-fullscreen-previous-control.png |
| P026 | player | fullscreen shuffle control | fullscreen Перемешать button changes pressed state | pressed=False->True | PASS | player/player-14e-fullscreen-shuffle-control.png |
| P027 | player | fullscreen repeat control | fullscreen Повтор button changes pressed state | pressed=False->True | PASS | player/player-14e-fullscreen-repeat-control.png |
| P028 | player | fullscreen like control | fullscreen Лайк button changes pressed state | pressed=True->False | PASS | player/player-14e-fullscreen-like-control.png |
| P029 | player | fullscreen more menu control | fullscreen track-actions button opens the current-track context menu | clicked=True menu=True | PASS | player/player-14f-fullscreen-more-menu.png |
| P030 | player | fullscreen queue panel | fullscreen queue toggle opens side queue without overlap | queue-rows=7 occurrence=0/1 extents=[(1453, 705, 32, 32)] | PASS | player/player-15-fullscreen-queue-panel.png |
| P031 | player | fullscreen close control | physical close button exits fullscreen and restores shell sidebar | clicked=True sidebar-visible=True | PASS | player/player-15a-fullscreen-close-control.png |
| P032 | player | mini player mode | Ctrl+Shift+M switches to compact mini player window | geometry=460x168 | PASS | player/player-16-mini-player.png |
| P033 | player | mini pause control | compact mini pause button pauses synthetic playback | clicked=True status='s "Paused"' | PASS | player/player-16a-mini-pause-control.png |
| P034 | player | mini resume control | compact mini play button resumes synthetic playback | clicked=True status='s "Playing"' | PASS | player/player-16b-mini-resume-control.png |
| P035 | player | mini next control | compact mini next button advances/restarts deterministic synthetic playback | clicked=True position=9.67->0.0 metadata-changed=False | PASS | player/player-16c-mini-next-control.png |
| P036 | player | mini previous control | compact mini previous button invokes previous/restart behavior on deterministic synthetic playback | clicked=True position=0.0->0.0 metadata-changed=False | PASS | player/player-16d-mini-previous-control.png |
| P037 | player | mini like control | compact mini like button changes fixture-local pressed state | pressed=True->False | PASS | player/player-16e-mini-like-control.png |
| P038 | player | mini expanded mode | expand control raises mini player and exposes transport/dislike/shuffle/repeat/lyrics/seek controls | clicked=True geometry=460x306 missing=[] | PASS | player/player-16f-mini-expanded.png |
| P039 | player | mini dislike control | expanded mini dislike acts on synthetic fixture and advances/skips local playback | clicked=True position=2.1->0.0 metadata-changed=False | PASS | player/player-16g-mini-dislike-control.png |
| P040 | player | mini shuffle control | expanded mini Перемешать button changes pressed state | pressed=False->True | PASS | player/player-16h-mini-shuffle-control.png |
| P041 | player | mini repeat control | expanded mini Повтор button changes pressed state | pressed=False->True | PASS | player/player-16h-mini-repeat-control.png |
| P042 | player | mini lyrics control | expanded mini lyrics button opens service lyrics | BLOCKED — synced lyrics require protected service content; control presence is included in expanded-mode evidence but protected lyrics are not opened | BLOCKED | player/player-16h-mini-repeat-control.png |
| P043 | player | mini compact restore control | compact-mode control collapses expanded mini player | clicked=True geometry=460x168 | PASS | player/player-16i-mini-compact-restored.png |
| P044 | player | mini player keyboard restore | Ctrl+Shift+M still restores main window after mouse-clicking mini controls | geometry=1320x840 | PASS | player/player-17-main-restored.png |
| P045 | player | mini physical restore control | mini restore button returns to the main window | clicked=True geometry=1320x840 | PASS | player/player-17a-mini-physical-restore.png |
| P046 | player | MPRIS metadata/playback status | Linux platform media service exposes synthetic metadata and playback state | status='s "Playing"' metadata-len=338 | PASS | player/player-18-mpris-state.png |
| P047 | player | MPRIS PlayPause control | platform media PlayPause pauses app playback | call=True position=6.3700000762939455->6.6549998474121095->6.6549998474121095 | PASS | player/player-19-mpris-playpause.png |
| P048 | player | protected streaming parity | real subscription stream playback | protected music streaming/downloading is forbidden in this audit; deterministic synthetic WAV covers transport behavior | BLOCKED |  |
| P049 | player | bounded player queue transport semantics | bounded command/event queues, latest-wins volume/seek coalescing, transport causal ordering and stale seek refusal | PASS — unit regressions: command_queue_latest_wins_preserves_transport_causality, command_queue_is_bounded_but_still_accepts_latest_control_replacement, closed_command_queue_refuses_commands_and_seek_ack_is_zero, event_queue_coalesces_position_updates_and_preserves_errors | PASS |  |
| P050 | player | worker close/cancel/join | orderly stop and prompt idle worker join without UI deadlock | PASS — unit regression player_drop_closes_and_joins_idle_worker_promptly plus closed-queue terminal command refusal | PASS |  |
| P051 | player | progressive read truncation/timeout/memory cap | slow range restart, failed/truncated progressive reads and memory cap expose terminal/recoverable explicit states | PASS — unit regressions cover range restart/recovery, stale byte rejection, truncated EOF terminal error and memory bound | PASS |  |
| P052 | player | physical output-device loss/switch | device loss and non-default output switching | BLOCKED — Linux VM has no /dev/snd or switchable physical audio device; CI compile is not device evidence | BLOCKED |  |
| P053 | player | loopback progressive buffering/range transport | throttled local HTTP WAV is streamed progressively and physical seek emits byte-range restart | wav-requests=10 range-requests=1 ranges=['bytes=516140-'] | PASS | player/player-20-loopback-progressive-range.png |
