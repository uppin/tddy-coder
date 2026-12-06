# 2026-12-06 — Orchestrator host tools over the hosts roster

**Type:** Feature

The ninth node of the `#host-roster` streak ([#1128](https://github.com/uppin/tddy-coder/pull/1128)),
based on `master` (the streak's nodes n1–n8 are merged). Cross-package:

- `tddy-tool-engine` — the `host_tools` family: the six tool names, schemas and catalogue order,
  `ScheduleShutdown` args (exactly one of set/extend/cancel), the standalone `HostToolPort` with
  `NO_HOSTS` defaults, and `execute_host_tool`'s dispatch. Registered in the project-home catalogue,
  the read-only allow-list, `tddy-tools`' admission pins and the project-home prompt.
- `tddy-daemon-rpc` — `DaemonHostTools` over the caller's `HostRoster` (n4) and the wired
  `HostLifecycleResolver` (n3/n7): listing with state, schedule, operations and disk; add and
  remove; start and stop answered with the task to follow (its state read from the shared
  `TaskRegistry`, naming it the way the task tools do); schedule answered with the state after the
  change. Every operation but `AddHost` names a host on the caller's roster or is refused; a
  provider's refusal travels verbatim. `run_host_tool` shares the task tools' caller gate; the
  daemon-wide parts arrive through a `HostToolSources` attach slot. `work_queue_status` no longer
  merges per-node `worktree_disk` (`worktree_disk.rs` deleted with its tests; the work-queue port
  lost its now-unused `worktree_sizes` field).
- `tddy-daemon` — wiring only: `WiredHostRoster` exposes the wired lifecycles beside the roster,
  and the composition root attaches the host tools beside the task tools' attach.

Deferred with the operator's consent during this run (no restructuring): the file-length gate's
findings are recorded, not split — see `docs/dev/todo/2026-12-06-host-tools-deferred-oversized-file-splits.md`
and the `oversized-file-*` records it names.
