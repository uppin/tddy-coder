# 2026-12-05 — Orchestrator task tools: attach DaemonTaskTools at mount

**Type:** Feature

The `tddy-daemon` half of `#host-roster` 5/10 ([#1124](https://github.com/uppin/tddy-coder/pull/1124)).

- **Wiring** — the daemon attaches a `DaemonTaskTools` over the shared registry at mount
  (called from `open_served`), with a `RosterHostIdsOverRoster` over n4's `HostRoster`
  as its `RosterHostIds`.

The `>500`-line `host_roster_wiring.rs` split (this change grew it from 457 to 529
production lines) is deferred, not done here — see
[`docs/dev/todo/2026-12-05-split-host-roster-wiring.md`](../../../docs/dev/todo/2026-12-05-split-host-roster-wiring.md)
(operator decision 2026-12-05). The tools are described in [the orchestrator task tools
feature](../../../docs/ft/daemon/background-tasks.md).

Cross-package: [the changeset entry](../../../docs/dev/changesets/2026-12-05-host-roster-task-tools.md).
