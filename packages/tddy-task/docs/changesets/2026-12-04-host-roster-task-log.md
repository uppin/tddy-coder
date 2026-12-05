# 2026-12-04 — The task line log, labels and the kept-task store

**Type:** Feature

`tddy-task` grew the line-log surface: `task_log.rs` (`TaskLog` — stdout/stderr/info lines with
absolute offsets under a byte budget that drops its oldest lines without renumbering; read by offset
or tail; grep with context through `regex`, capped; live followers over a broadcast; persistence
through the `tddy-fs` port as JSONL, best-effort on write failure), `logged_process.rs` (a `TaskBody`
that runs one program with its caller's explicit environment and streams its output lines into the
log live; exit code, spawn failure and cancel each end the task the way the body reports it),
`task_store.rs` (`TaskStore` — `<root>/<task_id>/task.json` + `log.jsonl` through the `tddy-fs` port)
and labels/retention on the task metadata (`TaskSpec` carries `labels`, `retention`, `with_log`;
`spawn_with` registers them; `list_matching` filters by kind prefix, host label, session and states).

Kept tasks (`Retention::Kept`) sit outside the 200-task cap and the 5-minute TTL for
`KEPT_TASK_TTL` (24 h); the registry writes a kept task's record at spawn and rewrites it just before
its terminal status is published, and `restore_kept()` re-registers the store's kept tasks — a stored
non-terminal status becomes `Failed { DAEMON_RESTARTED }`, the log is rebuilt from `log.jsonl`,
entries older than the TTL are dropped. A kept task whose log cannot be persisted ends `Failed`
straight away with the store's error in its status — never a silent degradation to memory.

The store's JSON is encoded and decoded by `json_wire`, a private hand-rolled codec (the crate has no
`serde`), pinned by round-trip unit tests. Two wrap-driven splits moved the channel type
(`task_channel.rs`) and the restore/monitor machinery (`registry_restore.rs`, `registry_monitor.rs`)
out of files the feature had pushed past the 500-production-line budget. Acceptance suites:
`tests/task_log_acceptance.rs`, `tests/kept_tasks_acceptance.rs`.

Consumed by the `tasks.TaskService` surface in [tddy-daemon-sandbox](../../tddy-daemon-sandbox/docs/task-and-action-services.md);
the feature picture is [background tasks](../../../docs/ft/daemon/background-tasks.md).
