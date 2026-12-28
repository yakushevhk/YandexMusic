# Token removal retry matrix

| check | status | observed | capture |
|---|---|---|---|
| logout token removal failure warning | PASS | account=True logout=True warning=True retry=True | token-removal-failure-warning.png |
| keyboard retry keeps truthful filesystem error | PASS | tabs=2 focused=['Повторить'] warning=True directory=True | token-removal-retry-still-blocked.png |
| mouse retry clears warning after local recovery | PASS | clicked=True cleared=True token_exists=False | token-removal-retry-cleared.png |

Counts: `{"PASS": 3}`
