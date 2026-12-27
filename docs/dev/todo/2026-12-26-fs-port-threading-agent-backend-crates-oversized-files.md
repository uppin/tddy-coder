# 2026-12-26 — `#flat-deps` 10/15 grew files that were already over budget

**Category:** Deferred from `#flat-deps` 10/15 `fs-agent-backend-crates` (#1380)
**Source:** `/pr-wrap` file-length gate, range `feature/flat-deps/fs-changeset-crates..HEAD`,
production lines counted to the first `#[cfg(test)]`

Passing the `Fs` port on grew these files by five lines or fewer each. None is decomposed in #1380:
under that bound this streak records the growth instead of moving code.

| File | Production lines (before → after) | Record |
|---|---|---|
| `packages/tddy-worktree-service/src/service.rs` | 707 → 711 | `oversized-file-service.md` |
| `packages/tddy-session-split/src/service_util.rs` | 660 → 664 | `oversized-file-service-util.md` |
| `packages/tddy-daemon-rpc/src/work_queue/stack_follow.rs` | 671 → 674 | `oversized-file-stack-follow.md` |
| `packages/tddy-daemon-sandbox/src/workspace_tool_sandbox.rs` | 743 → 745 | `oversized-file-workspace-tool-sandbox.md` |
| `packages/tddy-daemon/src/runtime/mount_host.rs` | 552 → 554 | `oversized-file-mount-host.md` |
| `packages/tddy-agent-launch/src/cli_session_worktree.rs` | 663 → 664 | `oversized-file-cli-session-worktree.md` |
| `packages/tddy-daemon-rpc/src/exec_tool/work_item_git_tools/git_work.rs` | 524 → 525 | `oversized-file-git-work.md` |
| `packages/tddy-sandbox-app/src/main.rs` | 1,014 → 1,015 | `oversized-file-main.md` |
| `packages/tddy-session-driver/src/session.rs` | 675 → 676 | `oversized-file-session.md` |
| `packages/tddy-session-files/src/host_documents.rs` | 551 → 552 | `oversized-file-host-documents.md` |

## What would close it

Each record names its seams. Decompose with the `code-restructuring` skill in a change of its own, and
reconcile the record at its wrap.
