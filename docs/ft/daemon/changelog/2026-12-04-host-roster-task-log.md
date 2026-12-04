# 2026-12-04 — Tasks carry labels and a line log; TaskService lists, follows, reads and greps it

- A task may carry a **line log** — stdout/stderr/info lines with absolute offsets, bounded by a byte
  budget that drops its oldest lines without renumbering them — read by offset or tail, grepped with
  context through a regex, and followed live (`WatchTask.from_offset` on the task's `CHANNEL_KIND_LOG`
  channel).
- A `LoggedProcess` task body runs one program with its caller's explicit environment and streams its
  output lines into the log as they are produced.
- Tasks carry **labels** (the well-known `host`); `ListTasks` filters by kind prefix, host label,
  session id and states; `TaskInfo` carries the session, labels, finish time and log offset.
- Two new RPCs: `ReadTaskOutput` (tail or offset window) and `GrepTaskOutput` (matches with context,
  capped; an invalid pattern is `INVALID_ARGUMENT`).
- **Kept tasks** (`Retention::Kept`) live outside the 200-task cap and the 5-minute TTL for 24 hours,
  written to `<tddy data dir>/tasks/<task_id>/` (`task.json` + `log.jsonl`) and restored at daemon
  start; a task still running at the restart reads `Failed { "daemon restarted" }`, and a kept task
  whose log cannot be persisted ends `Failed` naming the store's error.

(#1120, `#host-roster` 1/10)
