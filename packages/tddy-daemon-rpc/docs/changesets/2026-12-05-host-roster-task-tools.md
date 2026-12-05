# 2026-12-05 — Orchestrator task tools: DaemonTaskTools, scope and RPC-layer forward

**Type:** Feature

The `tddy-daemon-rpc` half of `#host-roster` 5/10 ([#1124](https://github.com/uppin/tddy-coder/pull/1124)).

- **Port** (`exec_tool/task_tools.rs`) — `DaemonTaskTools` implements `TaskToolPort`
  over the shared `TaskRegistry` (n1): `list_matching`, `TaskHandle::{labels, log,
  status_watch}`, `TaskLog::{read, tail, grep}`, `cancel_task`. `run` forwards a call
  naming another daemon through `TaskToolPeers`.
- **Scope** — `TaskScope` + `SessionTaskScope`: a task is visible to caller `C` when
  `task.session_id == C`, or its session is a child of `C` (`orchestrator_session_id ==
  C`, or bound to one of `C`'s work items), or `task.labels.host` is on `C`'s roster and
  the kind is `host_start`/`host_stop` (checked through `RosterHostIds`). Outside the
  scope: `"task <id> is not one of this session's tasks"`.
- **Handler** — `ExecToolRpcHandler::attach_task_tools` and `run_task_tool` (the tools
  live in `ProjectHomeHost.task_tools`, the handler being at its field budget). The
  cross-host forward closes at the RPC layer, carrying the whole request as the other
  tool families do; the remote daemon applies the same scope rule with the caller's
  identity, carrying the session token.

Acceptance: `tests/task_tools_acceptance.rs` driving `execute_task_tool` against
`DaemonTaskTools` over a real `TaskRegistry` with a fake roster `entries` source, a
fake session catalog, and cross-host through the in-memory peer RPC used by the other
project-home tool tests (no LiveKit): 8 green. The tools are described in [the
orchestrator task tools feature](../../../docs/ft/daemon/background-tasks.md).

Cross-package: [the changeset entry](../../../docs/dev/changesets/2026-12-05-host-roster-task-tools.md).
