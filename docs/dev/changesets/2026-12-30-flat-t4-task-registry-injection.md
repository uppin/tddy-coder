# 2026-12-30 — The last callers of the task registry hold the Tasks port

**Type:** Refactor

PR #1610 (`#flat-t4` 32) cuts the allowlist rows `P424` (`tddy-agent-launch`), `P468`
(`tddy-daemon-sandbox`), `P476` (`tddy-host-service`) and `P532` (`tddy-session-lifecycle`), each an
edge to `tddy-task`. No allowlist row points to `tddy-task` after it.

- The four crates name `tddy-task/api`, the handle, terminal and idle libraries, and take the registry
  as `Arc<dyn Tasks>` or `&dyn Tasks`.
- `Tasks` has a `forget` method: dismissing a session start needs it.
- `tddy-task/api` has a `LoggedProcesses` port; `OsLoggedProcesses` implements it, and `tddy-daemon`
  passes it to the Coder host lifecycle.
- `DaemonSessionHost` takes the registry of its `CliSessionManager`; `with_task_registry` is gone.
- `coder_lifecycle_acceptance` lives in `tddy-host-service/whole/wiring-tests`, which runs real
  programs through the real registry.

## Decisions

- `forget` is on the port. A second trait for one method would put two handles to one registry into
  `LaunchSessions`.
- Running a program is a port, not a library part: its body spawns a process and reads its pipes. A
  `spawn_process` method on `Tasks` would make every fake run programs.
- The host takes the manager's registry. A constructor parameter would touch over 130 call sites for a
  value the manager holds, and a `MemTasks` default would be a fallback.
- A test host built over `CliSessionManager::new` runs on that manager's `MemTasks`, which neither
  escalates a cancel to a kill nor evicts.
