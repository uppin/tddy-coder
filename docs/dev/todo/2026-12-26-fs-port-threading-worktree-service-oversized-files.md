# 2026-12-26 — `#flat-deps` 13/15 grew files that were already over budget

**Category:** Deferred from `#flat-deps` 13/15 `fs-worktree-service` (#1383)
**Source:** `/pr-wrap` file-length gate, range `feature/flat-deps/fs-daemon-kernel..HEAD`,
production lines counted to the first `#[cfg(test)]`

Passing the `Fs` port on grew these files by five lines or fewer each. None is decomposed in #1383:
under that bound this streak records the growth instead of moving code. (`ssh_agent.rs` and
`runtime/mount_host.rs` grew further and were brought below their starting counts by extraction, in
#1383 itself.)

| File | Production lines (before → after) | Record |
|---|---|---|
| `packages/tddy-model-registry/src/store.rs` | 1173 → 1178 | `oversized-file-store.md` |
| `packages/tddy-model-registry/src/acp_service.rs` | 657 → 662 | `oversized-file-acp-service.md` |
| `packages/tddy-session-files/src/service.rs` | 585 → 590 | `oversized-file-service.md` |
| `packages/tddy-worktree-service/src/service.rs` | 711 → 715 | `oversized-file-service.md` |
| `packages/tddy-session-split/src/service_util.rs` | 668 → 672 | `oversized-file-service-util.md` |
| `packages/tddy-host-service/src/host_tooling.rs` | 542 → 545 | `oversized-file-host-tooling.md` |
| `packages/tddy-daemon/src/host_roster_wiring.rs` | 630 → 632 | `oversized-file-host-roster-wiring.md` |
| `packages/tddy-agent-launch/src/session_coordinate_handlers.rs` | 531 → 533 | `oversized-file-session-coordinate-handlers.md` |
| `packages/tddy-agent-launch/src/cli_session_worktree.rs` | 664 → 665 | `oversized-file-cli-session-worktree.md` |
| `packages/tddy-agent-launch/src/svc_signal_delete_session.rs` | 742 → 743 | `oversized-file-svc-signal-delete-session.md` |
| `packages/tddy-telegram-control/src/telegram_session_control/pickers.rs` | 634 → 635 | `oversized-file-telegram-session-control-pickers.md` |
| `packages/tddy-session-lifecycle/src/connection_service/svc_close_session/close_task.rs` | 599 → 600 | `oversized-file-close-task.md` |
| `packages/tddy-session-lifecycle/src/test_util.rs` | 559 → 560 | `oversized-file-test-util.md` |
| `packages/tddy-daemon-rpc/src/exec_tool/ports.rs` | 509 → 510 | `oversized-file-exec-tool-ports.md` |
| `packages/tddy-sandbox-runner/src/runner.rs` | 2276 → 2277 | `oversized-file-runner.md` |

## What would close it

Each record names its file. Decompose with the `code-restructuring` skill in a change of its own, and
reconcile the record at its wrap.
