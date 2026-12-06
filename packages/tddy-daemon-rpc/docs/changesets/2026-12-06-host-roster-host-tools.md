# 2026-12-06 — Orchestrator host tools: DaemonHostTools, the run path and the `worktree_disk` removal

**Type:** Feature

The `tddy-daemon-rpc` half of `#host-roster` 9/10 ([#1128](https://github.com/uppin/tddy-coder/pull/1128)).

- **Port** (`exec_tool/host_tools.rs`) — `DaemonHostTools` implements
  `tddy-tool-engine`'s `HostToolPort` over the caller's `HostRoster` (n4) and the wired
  `HostLifecycleResolver` (n3/n7): `list_hosts` renders each `RosterHostView` — entry,
  reachability and its reason, power state with the provider's reason, scheduled
  shutdown, the advertised operations in catalogue order, running lifecycle task, free
  disk; `add_host`/`remove_host` through the roster; `start_host`/`stop_host` through
  the resolver, answered with the started task's id, daemon and current state once the
  task has begun (at most 10 s, `TASK_BEGIN_WAIT`); `schedule_host_shutdown` through
  `set_shutdown`/`extend_shutdown`/`cancel_shutdown`, answered with the state after the
  change. Errors surface verbatim: a `RosterError` or `HostLifecycleError`'s `Display`
  is the answer, so a provider's reason ("SSH hosts have no lifecycle") travels
  unchanged.
- **On-roster check** — every operation but `AddHost` first verifies the host is on the
  caller's roster (`HostRoster::entries`); anything else is refused with
  `not_on_roster(host_id)`.
- **Run path** — `run_host_tool` shares the task tools' caller gate
  (`task_tool_caller`, widened to `pub(in crate::exec_tool)`) and builds the
  `RosterCaller` the way `HostServiceImpl::roster_caller` does: the signed-in person
  and the OS user their sessions run as. The daemon-wide parts (roster, lifecycles,
  task registry) arrive through the `HostToolSources` attach slot
  (`ExecToolRpcHandler::attach_host_tools`), set by the composition root beside the
  task tools' attach; a handler nothing was attached to refuses, naming the missing
  wiring.
- **`work_queue_status`** — the per-node `worktree_disk` merge is gone:
  `work_queue_tools/worktree_disk.rs` deleted with its unit tests, the merge removed
  from `queue_legs.rs::status_through_inbox`, and the now-unused `worktree_sizes` field
  left the work-queue port. The Worktrees screen's own sizing is untouched.
- **Shared status naming** — `status_name` (task status → `pending`/`running`/
  `completed`/`failed`/`cancelled`) widened so the host tools name a task's state the
  same way the task tools do.

Tests: `tests/host_tools_acceptance.rs` — eight acceptance tests over a real
`HostRoster` (tempdir store) with fake lifecycle resolvers (Coder-like, SSH-like,
VM-like) and a real `TaskRegistry`; the started task is read back through
`ReadTaskOutput`.
