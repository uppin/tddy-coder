# 2026-12-04 — TaskService lists, follows, reads and greps a task's line log

**Type:** Feature

`TaskServiceImpl` serves the line-log half of the task surface: `ListTasks` filters by kind prefix,
`host` label, session id and states; `TaskInfo` carries the session, labels, finish time, the log's
next offset and whether the task is kept; `WatchTask` on a `CHANNEL_KIND_LOG` channel with
`from_offset` replays `read(from_offset, ∞)` — paged at the 2 000-line read limit, so a log longer
than one page is answered whole — as `is_replay` log-line events, then follows the log live and ends
with the same final status event the byte path emits; `ReadTaskOutput` answers a tail or offset
window with the window's bounds; `GrepTaskOutput` answers regex matches with context and says when
truncated, refusing an invalid pattern as `INVALID_ARGUMENT`.

The mapping helpers and the log-follow machinery live in `task_view.rs`, split out of
`task_service.rs` at the wrap's file-length gate; the `#[path]`-mounted tests modules of
`jail_exit_watch`, `tab_jail_paths` and `tab_jails` moved to their conventional `<module>/tests.rs`
locations because the restructure engine refuses a crate that carries them. Acceptance suite:
`tests/task_service_log_acceptance.rs`.
