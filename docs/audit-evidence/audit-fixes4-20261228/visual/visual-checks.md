# FIX4 focus and overlay overlap visual checks

Result: **5 PASS / 0 FAIL / 5 checks**

| Check | Status | Assertion | Detail | Evidence |
|---|---|---|---|---|
| focus-ring-light | PASS | keyboard-focused sidebar Search shows visible focus ring with >=3:1 contrast | {'ring_pixels': 356, 'ring_rgb': [112, 112, 0], 'highlight_rgb': [224, 224, 206], 'contrast': 3.924, 'bbox': [12, 14, 203, 63]} | focus-light.png |
| focus-ring-dark | PASS | keyboard-focused sidebar Search shows visible focus ring with >=3:1 contrast | {'ring_pixels': 356, 'ring_rgb': [255, 238, 0], 'highlight_rgb': [46, 43, 0], 'contrast': 11.96, 'bbox': [12, 14, 203, 63]} | focus-dark.png |
| toast-hidden-under-modal-light | PASS | queue-end toast is hidden while track modal overlay is open | {'notice_before': True, 'modal_open': True, 'notice_hidden': True} | toast-hidden-under-modal-light.png |
| toast-hidden-under-modal-dark | PASS | queue-end toast is hidden while track modal overlay is open | {'notice_before': True, 'modal_open': True, 'notice_hidden': True} | toast-hidden-under-modal-dark.png |
| wave-active-light-contrast | PASS | active light Wave page renders Synthetic Wave Tone title/lyrics and title contrast >=3:1 (large text) | {'bbox': [422, 310, 807, 341], 'bg': [251, 199, 86], 'fg': [26, 26, 26], 'contrast': 11.11, 'pixels': 3995} | wave-active-light.png |
