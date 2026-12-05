# 2026-12-05 — Orchestrator task tools: the task_tools family and TaskToolPort

**Type:** Feature

The `tddy-tool-engine` half of `#host-roster` 5/10 ([#1124](https://github.com/uppin/tddy-coder/pull/1124)).

- **Family** (`src/task_tools.rs`) — `LIST_TASKS`, `READ_TASK_OUTPUT`, `WAIT_FOR_TASK`,
  `CANCEL_TASK`, `GREP_TASK_OUTPUT`, `is_task_tool`, `task_tool_defs()` (in catalogue
  order), `execute_task_tool(port, caller, name, args_json)` dispatching to port methods,
  argument types `TaskListArgs` / `TaskReadArgs` / `TaskWaitArgs` / `TaskGrepArgs`,
  result rendering, the `NO_TASKS` refusal, limits (`MAX_WAIT_MS` = 10 min,
  `DEFAULT_TAIL` = 50).
- **Port** — the standalone `TaskToolPort` trait (not a `ProjectHomePort` sub-trait, so
  its implementation is tested without the whole project-home port): `list_tasks`,
  `read_task_output`, `wait_for_task`, `cancel_task`, `grep_task_output`, every method
  defaulting to `Err(NO_TASKS)`; `read_args_of`, `wait_args_of`, `TaskReadWindow`.
- **Registration** — the family in `project_home_tool_defs` (hence the MCP admission
  list), `is_project_home_allowed_tool` (`read_only.rs`), and the pinned name lists.

Unit tests in `src/task_tools.rs` (argument parsing and rendering against a fake port):
5 green. The tools are described in [the orchestrator task tools feature](../../../docs/ft/daemon/background-tasks.md).

Cross-package: [the changeset entry](../../../docs/dev/changesets/2026-12-05-host-roster-task-tools.md).
