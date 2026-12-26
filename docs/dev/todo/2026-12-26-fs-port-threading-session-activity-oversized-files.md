# 2026-12-26 — `#flat-deps` 14/15 grew files that were already over budget

**Category:** Deferred from `#flat-deps` 14/15 `fs-session-activity` (#1384)
**Source:** `/pr-wrap` file-length gate, range `feature/flat-deps/fs-worktree-service..HEAD`,
production lines counted to the first `#[cfg(test)]`

Passing the `Fs` port on grew these files by five lines or fewer each. None is decomposed in #1384:
within that bound this streak records the growth instead of moving code.
(`session_coordinate_handlers.rs` and `workspace_tool_sandbox.rs` grew further and were brought below
their starting counts by extraction, in #1384 itself.)

| File | Production lines (before → after) | Record |
|---|---|---|
| `packages/tddy-session-agents/src/service.rs` | 1604 → 1607 | `oversized-file-service.md` |
| `packages/tddy-sandbox-app/src/sandboxed_session.rs` | 758 → 763 | `oversized-file-sandboxed-session.md` |
| `packages/tddy-agent-launch/src/svc_signal_delete_session.rs` | 743 → 744 | `oversized-file-svc-signal-delete-session.md` |
| `packages/tddy-sandbox-app/src/spawn.rs` | 690 → 693 | `oversized-file-spawn.md` |
| `packages/tddy-telegram-control/src/telegram_session_control/pickers.rs` | 635 → 638 | `oversized-file-telegram-session-control-pickers.md` |
| `packages/tddy-daemon/src/host_roster_wiring.rs` | 632 → 637 | `oversized-file-host-roster-wiring.md` |
| `packages/tddy-telegram-control/src/telegram_session_control/chaining_and_listing.rs` | 534 → 536 | `oversized-file-telegram-session-control-chaining-and-listing.md` |
| `packages/tddy-host-roster/src/roster.rs` | 530 → 532 | `oversized-file-roster.md` |
| `packages/tddy-daemon-rpc/src/exec_tool/ports.rs` | 510 → 513 | `oversized-file-exec-tool-ports.md` |
| `packages/tddy-session-lifecycle/src/connection_service/svc_activity_ports.rs` | 507 → 508 | `oversized-file-svc-activity-ports.md` |

## What would close it

Each record names its file. Decompose with the `code-restructuring` skill in a change of its own, and
reconcile the record at its wrap.
