# 2026-12-26 — `#flat-deps` 9/15 grew files that were already over budget

**Category:** Deferred from `#flat-deps` 9/15 `fs-changeset-crates` (#1379)
**Source:** `/pr-wrap` file-length gate, range `feature/flat-deps/fs-code-restructuring..HEAD`,
production lines counted to the first `#[cfg(test)]`

Passing the `Fs` port on grew these files by five lines or fewer each. None is decomposed in #1379:
under that bound this streak records the growth instead of moving code.

| File | Production lines (before → after) | Record |
|---|---|---|
| `packages/tddy-coder/src/run.rs` | 2,378 → 2,382 | `oversized-file-run.md` |
| `packages/tddy-telegram-control/src/telegram_session_control/chaining_and_listing.rs` | 527 → 531 | `oversized-file-telegram-session-control-chaining-and-listing.md` |
| `packages/tddy-telegram-control/src/telegram_session_control/pickers.rs` | 634 → 637 | `oversized-file-telegram-session-control-pickers.md` |
| `packages/tddy-daemon-rpc/src/exec_tool/project_home_watches.rs` | 509 → 512 | `oversized-file-project-home-watches.md` |
| `packages/tddy-session-lifecycle/src/connection_service/svc_activity_ports.rs` | 504 → 507 | `oversized-file-svc-activity-ports.md` |
| `packages/tddy-presenter/src/presenter/workflow_runner.rs` | 1,049 → 1,052 | `oversized-file-workflow-runner.md` |
| `packages/tddy-worktree-service/src/service.rs` | 705 → 707 | `oversized-file-service.md` |
| `packages/tddy-agent-launch/src/cli_session_worktree.rs` | 661 → 663 | `oversized-file-cli-session-worktree.md` |
| `packages/tddy-github/src/pr_api.rs` | 418 → 420 (the record counts more of the file) | `oversized-file-pr-api.md` |
| `packages/tddy-session-split/src/service_util.rs` | 659 → 660 | `oversized-file-service-util.md` |

## What would close it

Each record names its seams. Decompose with the `code-restructuring` skill in a change of its own, and
reconcile the record at its wrap.
