# 2026-12-28 — The task registry's callers hold the `Tasks` port

**Type:** Refactor

PR #1540 (`#flat-t4` 3) moves six crates from the deep `tddy-task` onto the `Tasks` port, cutting
the allowlist rows `P463` (`tddy-daemon-rpc` → `tddy-task`), `P474` (`tddy-host-roster`), `P479`
(`tddy-index-daemon`), `P488` (`tddy-model-registry`), `P509` (`tddy-sandbox-runner`) and `P536`
(`tddy-session-split`) without a behaviour change.

- The registry stays in `tddy-task`; the daemon and the runner's program build it and pass it in.
- The task and host tools, the host roster and its activity publisher, and the model chat service
  take `Arc<dyn Tasks>`; `index_session_worktree` takes `&dyn Tasks`.
- `run_workspace_tool_runner` takes an `Arc<dyn TasksFactory>`, filled by the program in
  `tddy-sandbox-runner/whole`.
- The callers' suites run against `MemTasks`. The host activity publisher's wiring test keeps the
  real `TaskRegistry`: it hears a task's ending from an `Updated` event.
- Code-issue measurement: `tddy-sandbox-runner` `runner.rs` 2287 → 2290 production lines (stays
  open).

Durable reference: [`packages/tddy-task/docs/tasks-port.md`](../../packages/tddy-task/docs/tasks-port.md).
