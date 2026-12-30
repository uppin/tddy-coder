# 2026-12-30 — Session worktrees and session records behind their apis

**Type:** Refactor

PR #1602 (`#flat-t4` 59) cuts the allowlist rows `P247` (`tddy-session-activity`), `P353`
(`tddy-telegram-control`) and `P402` (`tddy-worktree-service`), each an edge to `tddy-core`.

- `tddy-session-worktree/api` holds the base-sync values, `ChainParent` and the `SessionWorktrees`
  port; `GitSessionWorktrees` implements it. `tddy-worktree-service` and `tddy-telegram-control`
  take the port from the daemon's wiring.
- `tddy-changeset/api` holds the `SessionNames` port; `RecordedSessionNames` implements it.
  `RenameOwnSession` on an activity service with no port wired is `FAILED_PRECONDITION`.
- `agent_run_record` (its values, `agent_run_on`, `record_agent_running_on`) and `elapsed_format`
  are in the format library `tddy-changeset/format`.

## Decisions

- One port for the worktree operations, not one per caller: both callers need the same git,
  plumbing and filesystem, which the adapter holds.
- The agent-run record is in the format library, not the api: an api holds no behaviour.
- `tddy-session-lifecycle` builds `RecordedSessionNames` itself through its existing `tddy-core`
  edge (row `P286`); moving that to the wiring is a later node's work (`#flat-t4` 80).
- The wiring tests keep `tddy-core`; a later node (`#flat-t4` 87) repoints them.

Durable reference: [`activity-service.md`](../../../packages/tddy-session-activity/docs/activity-service.md),
[`architecture.md`](../../../packages/tddy-session-worktree/docs/architecture.md),
[`flat-dependencies.md`](../guides/flat-dependencies.md).
