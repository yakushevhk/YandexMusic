# Targeted next-stage evidence layout

`final/` is the only exact-final-binary evidence set. Its binary is sha256
`178d541f443d335027a6eb28aafd5d5e4b0abd899e15b266aef99e38763de9d1`
(1,667,208 bytes).

`superseded-8079-before-forward/` preserves machine-readable summaries/logs from the immediately
pre-final binary whose physical audit exposed the missing forward-navigation action. Redundant PNG
and raw-audio captures were pruned from superseded directories to keep the review artifact bounded;
the complete final screenshot/audio evidence remains under `final/`.

`../targeted-next-superseded-persist-tick/` preserves machine-readable evidence for the fixed
persistence-tick defect in the same pruned form.
