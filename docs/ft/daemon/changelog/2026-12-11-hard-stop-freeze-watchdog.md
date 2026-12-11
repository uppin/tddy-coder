# 2026-12-11 — A running session gone quiet is captured while it is still stuck

A watchdog checks every live local session once a minute. A session whose agent
is mid-turn and all quiet — no hook report, no PTY output, no process-tree CPU —
for `freeze_watchdog.quiet_minutes` (default 50) is captured once, in a kept
`capture_agent` task, and the operator is told with an attention notification
naming the capture. Any activity re-arms it. It never kills: the operator
decides, and Terminate escalates.
