# 2026-12-05 — Orchestrator task tools

- Any project-home session has five tools over the task log: `ListTasks` (tasks it may
  see, filtered by kind, host, session, state), `ReadTaskOutput` (a task's state and log
  lines: `tail` or `from_offset` + `limit`, with the next offset), `WaitForTask` (blocks
  until the task ends or `timeout_ms`; the end state and the last lines, or "still
  running" with the current offset on timeout), `CancelTask` (cancels a task it may
  see) and `GrepTaskOutput` (regex, context lines, bounded matches, says when
  truncated).
- Scope: a session sees the tasks it started, its child sessions' tasks, and the
  lifecycle tasks of the hosts on its roster. Anything else is refused naming the
  task.
- A tool call naming another daemon with `daemon_instance_id` is forwarded whole at
  the RPC layer, carrying the session token; the remote daemon applies the same scope
  rule with the caller's identity.

(#1124, `#host-roster` 5/10)
