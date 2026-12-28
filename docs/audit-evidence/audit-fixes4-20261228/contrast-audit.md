# FIX4 WCAG/layout contrast audit

Static palette: **15/19 PASS**  
Rendered pixel checks: **1/2 PASS**  
Layout/truncation checks: **8/8 PASS**  
FIX4 failures: **0** (expected FIX3 baseline fails: 5)

## Source-palette WCAG ratios

| Check | Ratio | Threshold | Status | Note |
|---|---:|---:|---|---|
| light modal Listen (FIX3 before) | 1.102:1 | 4.5:1 | BASELINE_FAIL | old color_black() = #f5f5f5 text on #ffee00 |
| light modal Listen (FIX4 after) | 17.483:1 | 4.5:1 | PASS | ON_YELLOW = #000000 text on #ffee00 |
| dark modal Listen (unchanged) | 17.483:1 | 4.5:1 | PASS | dark color_black() = #000000 on #ffee00 |
| light accent text on panel (FIX3 before) | 3.169:1 | 4.5:1 | BASELINE_FAIL | l=0.28 olive on #f5f5f5 |
| light accent text on panel (FIX4 after) | 4.796:1 | 4.5:1 | PASS | l=0.22 olive on #f5f5f5 |
| light accent text on white panel2 (FIX3 before) | 3.453:1 | 4.5:1 | BASELINE_FAIL | l=0.28 olive on #ffffff |
| light accent text on white panel2 (FIX4 after) | 5.226:1 | 4.5:1 | PASS | l=0.22 olive on #ffffff |
| dark accent text on panel (unchanged) | 16.206:1 | 4.5:1 | PASS | #ffee00 on #1a1a1a |
| light focus ring on panel (FIX3 before) | 1.102:1 | 3.0:1 | BASELINE_FAIL | yellow focus ring on #f5f5f5 |
| light focus ring on panel (FIX4 after) | 4.796:1 | 3.0:1 | PASS | focus_ring_color() dark olive on #f5f5f5 |
| light focus ring on white panel2 (FIX4 after) | 5.226:1 | 3.0:1 | PASS | focus_ring_color() dark olive on #ffffff |
| dark focus ring on panel2 (unchanged) | 15.595:1 | 3.0:1 | PASS | dark yellow ring on #121212 |
| light wave inline dark ink on panel (FIX4) | 15.97:1 | 4.5:1 | PASS | wave_ink()/wave_solid_ink() uses color_fg() in light theme |
| light muted body text on panel | 5.269:1 | 4.5:1 | PASS | color_muted() light l=0.4 |
| light dim secondary text on panel | 5.269:1 | 4.5:1 | PASS | color_dim() light l=0.4 |
| dark muted body text on panel | 5.209:1 | 4.5:1 | PASS | dark muted alpha 0.5 blended over panel |
| dark dim secondary text on panel | 4.691:1 | 4.5:1 | PASS | dark color_dim() l=0.52 |
| light feature card white text after 0.48 scrim (worst bright) | 5.167:1 | 4.5:1 | PASS | white ON_VIVID text over SCRIM_BLACK 0.48 atop l=0.52 gradient |
| poster hover white icon on 0.48 scrim (worst white cover) | 3.474:1 | 3.0:1 | PASS | non-text icon threshold 3:1 |

## Rendered pixel checks

- **rendered light modal Listen button (FIX3 before)**: 1.07:1 (threshold 4.5:1) — BASELINE_FAIL; bg=[255, 238, 0] text=[247, 244, 201] bbox=[672, 251, 800, 290] pixels=464
- **rendered light modal Listen button (FIX4 after)**: 4.909:1 (threshold 4.5:1) — PASS; bg=[255, 238, 0] text=[106, 102, 38] bbox=[672, 251, 800, 290] pixels=437

## Layout / truncation checks

| Check | Status | Note |
|---|---|---|
| light 1024 sidebar labels full (no truncation) | PASS | OCR crop x0..230 y0..480: checks full 'Для вас и Тренды' and 'Книги и подкасты' |
| light 800 library tabs single row | PASS | found=['Альбомы', 'Артисты', 'История', 'Обзор', 'Плейлисты', 'Подкасты', 'Статистика', 'Треки'] row_ys=[156, 157] |
| light 600 library tabs single row | PASS | found=['Альбомы', 'Артисты', 'История', 'Обзор', 'Плейлисты', 'Подкасты', 'Статистика', 'Треки'] row_ys=[140, 141] |
| light 460 library tabs wrap without lone Статистика | PASS | same_row_with_statistika=['Подкасты', 'История'] found=['Альбомы', 'Артисты', 'История', 'Плейлисты', 'Подкасты', 'Статистика', 'Треки'] |
| dark 1024 sidebar labels full (no truncation) | PASS | OCR crop x0..230 y0..480: checks full 'Для вас и Тренды' and 'Книги и подкасты' |
| dark 800 library tabs single row | PASS | found=['Альбомы', 'Артисты', 'История', 'Обзор', 'Плейлисты', 'Подкасты', 'Статистика', 'Треки'] row_ys=[156, 157] |
| dark 600 library tabs single row | PASS | found=['Альбомы', 'Артисты', 'История', 'Плейлисты', 'Подкасты', 'Статистика', 'Треки'] row_ys=[140, 141] |
| dark 460 library tabs wrap without lone Статистика | PASS | same_row_with_statistika=['Подкасты', 'История'] found=['Альбомы', 'Артисты', 'История', 'Плейлисты', 'Подкасты', 'Статистика', 'Треки'] |
