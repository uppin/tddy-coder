# 2026-12-30 — threading the git port grew files already over budget

**Category:** Deferred — decided at PR #1582 wrap, step 3.5 (`#flat-t4` 17)

Production lines, before → after (budget 500):

| File | Lines |
|---|---|
| `packages/tddy-agent-launch/src/cli_session_worktree.rs` | 638 → 639 |
| `packages/tddy-agent-launch/src/session_coordinate_handlers.rs` | 550 → 551 |
| `packages/tddy-cli-sessions/src/cli_session_manager/pty_spawn.rs` | 605 → 606 |
| `packages/tddy-daemon-rpc/src/exec_tool/work_item_git_tools/git_work.rs` | 553 → 554 |
| `packages/tddy-daemon/src/runtime/mount_host.rs` | 594 → 595 |
| `packages/tddy-session-split/src/service_util.rs` | 645 → 648 |
| `packages/tddy-session-worktree/src/worktree.rs` | 559 → 587 |
| `packages/tddy-telegram-control/src/telegram_session_control/pickers.rs` | 653 → 659 |
| `packages/tddy-worktree-service/src/service.rs` | 749 → 755 |

**Why deferred:** the added lines pass the port where a free function was called, in a change of about
240 files. Splitting nine modules inside it would hide the dependency cut in moved code.

**What closing it would take:** each file's decomposition, starting from
`packages/tddy-session-worktree/docs/code-issues/oversized-file-worktree.md`, which grew the most.
