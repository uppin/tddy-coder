# 2026-12-06 — Orchestrator host tools

- Any project-home session has six tools over its hosts roster: `ListHosts` (every
  host with its id, label, kind, origin and via-sessions, reachability — with the
  unreachable reason — power state, scheduled shutdown, the operations it advertises,
  its running start/stop task and its free disk), `AddHost` / `RemoveHost` (any entry
  can be removed; a removed automatic entry stays gone until added back by hand),
  `StartHost` / `StopHost` (answered with the task to follow — `task_id`,
  `daemon_instance_id` and the task's state — for `ReadTaskOutput` / `WaitForTask`)
  and `ScheduleHostShutdown` (exactly one of `at_unix_ms` set, `extend_by_ms` extend,
  `cancel: true`; answers the host's state after the change).
- Every operation but `AddHost` names a host on the caller's own roster or is refused:
  "<host_id> is not on this session's hosts roster". An operation a host does not
  advertise is refused with the provider's reason verbatim ("SSH hosts have no
  lifecycle", "local VMs have no scheduled shutdown"). Lifecycle operations route to
  the host's parent daemon through the lifecycle resolver.
- `work_queue_status` no longer carries a per-node `worktree_disk`; a session reads a
  host's free disk from `ListHosts`.

(#1128, `#host-roster` 9/10)
