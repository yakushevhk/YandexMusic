# Playback error/reconnect recovery matrix

Malformed and restored generated non-musical local WAV only; no external media/service.

| check | status | detail | capture |
|---|---|---|---|
| malformed local fixture surfaces truthful playback error | PASS | clicked=True error='Не удалось декодировать аудио: The format of the data has not been recognized.' | playback-error-malformed-local-fixture.png |
| restored local non-musical WAV reconnects playback after error | PASS | clicked=True position=2.0899999237060545 | playback-recovered-local-tone.png |

Counts: `{"PASS": 2}`
