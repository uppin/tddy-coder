# 2026-12-05 — Orchestrator task tools: admit the five task tools

**Type:** Feature

The `tddy-tools` half of `#host-roster` 5/10 ([#1124](https://github.com/uppin/tddy-coder/pull/1124)).

- **Admission** (`src/exec_tool_admission.rs`) — `ListTasks`, `ReadTaskOutput`,
  `WaitForTask`, `CancelTask` and `GrepTaskOutput` join the MCP admission surface
  through `project_home_remote_tool_defs`, alongside the other project-home tools.

Scoped suite: 347 passed / 0 failed. The tools are described in [the orchestrator task
tools feature](../../../docs/ft/daemon/background-tasks.md).

Cross-package: [the changeset entry](../../../docs/dev/changesets/2026-12-05-host-roster-task-tools.md).
