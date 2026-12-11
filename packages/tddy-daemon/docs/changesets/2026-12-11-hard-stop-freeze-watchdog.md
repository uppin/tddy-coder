# 2026-12-11 — The daemon ticks the freeze watchdog and aborts it at shutdown

**Type:** Feature
**PR:** [#1197](https://github.com/uppin/tddy-coder/pull/1197) (`#hard-stop` 4/5)

`RuntimeTasks.freeze_watchdog` carries the session host and the watchdog config
from `mount_host`; the task set spawns `spawn_freeze_watchdog` beside the other
runtime loops and keeps its handle apart so shutdown aborts it before
`shut_down_children` reaps anything — a tick racing the reap would capture agents
the shutdown is already terminating.
