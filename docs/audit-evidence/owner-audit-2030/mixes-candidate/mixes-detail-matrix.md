# Synthetic Mixes/BlockEntities audit

| check | status | detail | capture |
|---|---|---|---|
| synthetic mixes deep-link renders deterministic cards | PASS | first=True second=True | mixes-01-synthetic-page.png |
| mixes route uses loopback fixture endpoint only | PASS | endpoint=True requests=32 | mixes-01-synthetic-page.png |
| physical mix card click opens harmless loopback fixture link | PASS | clicked=True opened=True | mixes-02-activity-click.png |
| second synthetic mix card remains independently clickable | PASS | clicked=True opened=True | mixes-03-focus-click.png |

Counts: `{"PASS": 4}`
