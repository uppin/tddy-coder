# Long tasks keep a persisted, labelled line log that can be listed, paged and grepped - PRD

**Date**: 2026-12-04
**PRD Type**: Enhancement
**Streak**: `#host-roster` 1/10 (`feature/host-roster/task-log`)

## Affected Features

- [docs/ft/daemon/background-tasks.md](../background-tasks.md) — task model, retention, TaskService RPCs

## Summary

A tddy task can carry a **line log**: stdout/stderr lines with absolute offsets, a timestamp and the
stream they came from, kept on disk (bounded) and outliving the in-memory registry's 5-minute /
200-task eviction for the kinds that ask for it. Tasks carry **labels** (a host, the session that
started them). `TaskService` lists tasks by kind / host / session / state, reads a log by offset or
tail, follows it live from an offset, and greps it. A generic **logged process** task body runs a
program and streams its output into the log live.

## Background

Host start/stop (later nodes) must run as tasks whose live output the web streams and an orchestrator
reads. Today a task's output is a 64 KiB in-memory terminal ring with a VT screen model, replayed whole
by `WatchTask`; terminal tasks are evicted after 5 minutes or past 200 — and every `execute_tool` call
is a terminal task, so a finished host start would disappear within minutes. `ListTasks` has no
filters and `TaskInfo` no session or host. No runner streams a process's output live into a task.

## Proposed Changes

### What's Changing

- `TaskHandle` gains `labels` (string map; well-known `host`) and a retention policy; a kept task's
  metadata and log are written under `<tddy data dir>/tasks/<task_id>/` and reloaded at daemon start
  as finished tasks (a task that was running when the daemon stopped reads **failed: daemon
  restarted**). Kept tasks are excluded from the 200 cap and kept 24 h.
- A **line log** channel: append-only, bounded (8 MiB; oldest lines dropped, the first offset
  advances), with read-by-offset, tail, regex grep with context lines and a bounded match count, and a
  live subscription.
- A **logged process** task body: program + args + explicit environment + working dir; stdout/stderr
  lines enter the log as they are produced; exit status → `Completed{exit_code}`; cancel terminates it.
- `TaskService`: `ListTasks` filters (kind prefix, host, session, states); `TaskInfo` gains
  `session_id`, `labels`, `finished_unix_ms`, `log_lines`; a log channel kind; `WatchTask` gains
  `from_offset` and log-line events; new `ReadTaskOutput` and `GrepTaskOutput`.

### What's Staying the Same

- PTY and byte channels, `TerminalCapture`, `SendInput`, `WatchTaskList`, the default retention of
  tasks that don't ask to be kept, and the exec-tool `Await`/`Shell` behaviour.
- `ListTasks` stays operator-wide (no session scoping) for the web; scoped access is the tools' (n5).

## Impact Analysis

### Technical Impact

`tddy-task` (new `task_log` + `logged_process` + `task_store` modules, `regex` dependency approved
2026-12-04), `tddy-service` (`tasks.proto`), `tddy-daemon-sandbox` (`task_service.rs`), daemon wiring
for the store root. Disk: ≤ 8 MiB per kept task, 24 h.

### User Impact

None visible yet; the web view (n2) and tools (n5) build on it.

## Implementation Plan

One PR: the log and store in `tddy-task`, the proto fields and RPCs, the handler, wiring.

## Acceptance Criteria

- [ ] A logged-process task's stdout and stderr lines are readable by offset while it runs, in order,
      each with its stream.
- [ ] `ReadTaskOutput` with `tail = N` returns the last N lines and the next offset to follow from.
- [ ] `WatchTask` with `from_offset` replays from that offset, then streams new lines live.
- [ ] `GrepTaskOutput` returns matching lines with context, stops at `max_matches` and says it was
      truncated; an invalid pattern is refused naming the error.
- [ ] `ListTasks` filters by kind prefix, host label, session and state.
- [ ] A kept task survives 300 later terminal tasks and a daemon restart; a task that was running at
      restart reads failed with "daemon restarted".
- [ ] The log is bounded: past 8 MiB the oldest lines go and `first_offset` advances.

## References

- `docs/dev/1-WIP/2026-12-04-host-roster-task-log.md` (changeset)
- Draft #1119 — not a git runner; the environment is explicit
