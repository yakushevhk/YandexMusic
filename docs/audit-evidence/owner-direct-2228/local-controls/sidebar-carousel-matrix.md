# Sidebar/context/carousel local-control matrix

| check | status | detail | capture |
|---|---|---|---|
| sidebar initial order | PASS | order=['search', 'wave', 'home', 'nonmusic', 'library'] | sidebar-01-wide-dark-initial.png |
| sidebar min/max disabled boundaries | PASS | first-up-enabled=False last-down-enabled=False visible=True/True clicks=True/True unchanged=True | sidebar-02-wide-dark-disabled-boundaries.png |
| sidebar keyboard reorder | PASS | key=enter order=['wave', 'search', 'home', 'nonmusic', 'library'] | sidebar-03-wide-dark-keyboard-reorder.png |
| sidebar mouse reorder | PASS | visible=True clicked=True order=['wave', 'home', 'search', 'nonmusic', 'library'] | sidebar-04-wide-dark-mouse-reorder.png |
| sidebar order written locally | PASS | settings=['wave', 'home', 'search', 'nonmusic', 'library'] | sidebar-04-wide-dark-mouse-reorder.png |
| sidebar order persists across restart | PASS | order=['wave', 'home', 'search', 'nonmusic', 'library'] | sidebar-05-restart-compact-dark-persisted.png |
| sidebar compact-width dark reorder | PASS | visible=True clicked=True order=['wave', 'search', 'home', 'nonmusic', 'library'] | sidebar-06-compact-dark-reorder.png |
| sidebar compact-width light reorder | PASS | theme-visible=True light-visible=True theme=['enabled', 'focusable', 'sensitive', 'showing', 'visible']->['enabled', 'focusable', 'focused', 'pressed', 'sensitive', 'showing', 'visible'] clicked=True order=['wave', 'home', 'search', 'nonmusic', 'library'] | sidebar-07-compact-light-reorder.png |
| context menu opens from local row | PASS | open=True | context-01-menu-open.png |
| context menu escape cancel preserves row focus | PASS | closed=True next-row-states=['enabled', 'selectable', 'selected', 'sensitive', 'showing', 'visible'] | context-02-escape-cancel-focus.png |
| carousel left boundary disabled/no-op | PASS | loaded=True prev-enabled=False next-enabled=True x=(962, 1216, 210, 278)->(962, 1216, 210, 278) clicked=True | carousel-01-initial-left-boundary.png |
| carousel forward arrow scrolls synthetic cards | PASS | clicked=True x=(962, 1216, 210, 278)->(510, 1216, 210, 278) | carousel-02-forward-scroll.png |
| carousel right boundary disabled/no-op | PASS | next-enabled=False end-pos=(-894, 1216, 210, 278) noop=True | carousel-03-right-boundary.png |
| carousel backward arrow scrolls back | PASS | clicked=True x=(-894, 1216, 210, 278)->(-394, 1216, 210, 278) | carousel-04-backward-scroll.png |

Counts: `{"PASS": 14}`
