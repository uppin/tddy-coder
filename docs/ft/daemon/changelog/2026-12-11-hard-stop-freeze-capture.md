# 2026-12-11 — A frozen agent is captured before it is killed

When a stopped agent is still alive after its grace, the daemon records what it was
doing before SIGKILLing it: the root in depth (macOS `sample`/`footprint`/`vmmap`,
Linux `/proc` status, scheduler state, wait channel and kernel stack per thread) and
the whole tree shallowly (`ps`). Each tool runs under its own timeout and the whole
capture is bounded by `session_stop.capture_budget_secs` (default 10, daemon YAML).

The capture lands in `<session dir>/artifacts/freeze-captures/<UTC>-stop-grace-expired/`
with a `summary.json`; its directory is named in the task log, the daemon log, the
stop's answer (`capture_path`) and an AttentionRequired notification (source
`AGENT_CAPTURED`). A tool that fails or times out is recorded, never delays the kill;
a cancel during the capture abandons it and kills at once. An agent that exits on
SIGTERM is never captured. Viewing captures on the web is a future enhancement
(`docs/dev/todo/2026-12-09-freeze-captures-are-not-viewable-on-the-web.md`).
