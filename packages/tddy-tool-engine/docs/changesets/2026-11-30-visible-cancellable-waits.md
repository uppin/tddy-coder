# 2026-11-30 — ListSessionWaits and StopSessionWait

**Type:** Feature

Two project-home tools beside `WaitSessionWatchEvents`: `ListSessionWaits` answers the caller's
pending waits — each `{wait_id, watch_ids, session_ids, kinds, started_at_unix_ms,
deadline_unix_ms}` — and `StopSessionWait` stops one by `wait_id`, its held call returning at once
answered `{wait_id, cause, other_wait_ids}`. Both are routed through the same watch-stream
executor, argument-checked before the port (`StopSessionWait` refuses a missing `wait_id` naming
`ListSessionWaits`), and offered to the project-home role. The `WaitSessionWatchEvents` tool's
description now names the answer's `wait_id`, `other_wait_ids`, `replaced` and `stopped` fields and
the timed-out heartbeat.
