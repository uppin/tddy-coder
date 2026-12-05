# 2026-12-05 — Orchestrator task tools: list, read, wait for, cancel and grep tasks

**Type:** Feature

The fifth node of the `#host-roster` streak ([#1124](https://github.com/uppin/tddy-coder/pull/1124)):
any project-home session gets five tools over the task log — `ListTasks`, `ReadTaskOutput`,
`WaitForTask`, `CancelTask`, `GrepTaskOutput`.

- **tddy-tool-engine** — the `task_tools` family (`LIST_TASKS`, `READ_TASK_OUTPUT`,
  `WAIT_FOR_TASK`, `CANCEL_TASK`, `GREP_TASK_OUTPUT`, `is_task_tool`, `task_tool_defs()`,
  `execute_task_tool` dispatching to port methods, `TaskListArgs` / `TaskReadArgs` /
  `TaskWaitArgs` / `TaskGrepArgs`, result rendering, the `NO_TASKS` refusal, `MAX_WAIT_MS`
  = 10 min, `DEFAULT_TAIL` = 50) and the standalone `TaskToolPort` trait (every method
  defaulting to `NO_TASKS`), tested without the whole project-home port. See
  `packages/tddy-tool-engine/docs/changesets/2026-12-05-host-roster-task-tools.md`.
- **tddy-daemon-rpc** — `DaemonTaskTools` (implements `TaskToolPort`; `run` forwards a call
  naming another daemon through `TaskToolPeers`), `TaskScope` + `SessionTaskScope` (own
  tasks, children by `changeset.yaml` `orchestrator_session_id`, roster-host lifecycle
  tasks through `RosterHostIds`), `ExecToolRpcHandler::attach_task_tools` and
  `run_task_tool` (the tools live in `ProjectHomeHost.task_tools`, the handler being at
  its field budget; the cross-host forward closes at the RPC layer, carrying the whole
  request as the other tool families do). See
  `packages/tddy-daemon-rpc/docs/changesets/2026-12-05-host-roster-task-tools.md`.
- **tddy-daemon** — attaches a `DaemonTaskTools` over the shared registry at mount, with a
  `RosterHostIdsOverRoster` over n4's `HostRoster`. See
  `packages/tddy-daemon/docs/changesets/2026-12-05-host-roster-task-tools.md`.
- **tddy-tools** — admission of the five tools into the MCP surface
  (`exec_tool_admission.rs`). See
  `packages/tddy-tools/docs/changesets/2026-12-05-host-roster-task-tools.md`.
- **tddy-agent-launch** — the project-home prompt's *Follow long tasks* bullet: when to
  use the task tools (follow a `StartHost` task, grep a failure). See
  `packages/tddy-agent-launch/docs/changesets/2026-12-05-host-roster-task-tools.md`.

Decisions worth finding later: the scope is the caller's own tasks ∪ its children's tasks
∪ roster-host lifecycle tasks only — a roster host's non-lifecycle tasks stay out, so the
roster does not become a key to unrelated work; an outside-scope call is refused naming
the task (`"task <id> is not one of this session's tasks"`); the cross-host forward
carries the session token at the RPC layer and the remote daemon applies the same rule
with the caller's identity; the `>500`-line `host_roster_wiring` split is deferred to
`docs/dev/todo/2026-12-05-split-host-roster-wiring.md` (operator decision 2026-12-05).
