# 2026-12-25 — Files already over the file-length budget grew by the `GitProgram` argument

**Category:** Deferred — decided at PR #1372 and PR #1377 `/pr-wrap` step 3.5 (`#flat-deps` 2/15 and 7/15)

Each file below was at or over 500 production lines before PR #1372 and grew because a function takes `git: &GitProgram`
(rustfmt wraps the longer signatures and calls). Production lines are counted to the first `#[cfg(test)]`.

| File | Before → after |
|---|---|
| `packages/tddy-agent-backend/src/backend/spec_headless.rs` | 557 → 562 |
| `packages/tddy-coder/src/run.rs` | 2,360 → 2,372 |
| `packages/tddy-git/src/remote.rs` | 614 → 650 |
| `packages/tddy-git/src/worktree.rs` | 556 → 581 |
| `packages/tddy-sandbox-app/src/spawn.rs` | 682 → 684 |
| `packages/tddy-session-files/src/context_files.rs` | 530 → 536 |
| `packages/tddy-session-split/src/service_util.rs` | 653 → 657 |
| `packages/tddy-session-worktree/src/worktree.rs` | 543 → 587 |
| `packages/tddy-telegram-control/src/telegram_session_control/pickers.rs` | 628 → 634 |
| `packages/tddy-worktree-service/src/service.rs` | 701 → 705 |

## Grown again by PR #1377 (`#flat-deps` 7/15)

PR #1377 threads the argument through the callers. Each file below was at or over 500 production lines before it and is
not split, for the same reason as above. Alternative: eighteen splits inside a signature-threading change, several of them
in crates that only CI compiles.

| File | Before → after |
|---|---|
| `packages/tddy-agent-launch/src/cli_session_worktree.rs` | 661 → 674 |
| `packages/tddy-agent-launch/src/opencode_cli_spawn.rs` | 559 → 563 |
| `packages/tddy-agent-launch/src/opencode_cli_spawn/resume.rs` | 608 → 612 |
| `packages/tddy-agent-launch/src/session_coordinate_handlers.rs` | 531 → 540 |
| `packages/tddy-agent-launch/src/svc_signal_delete_session.rs` | 742 → 743 |
| `packages/tddy-coder/src/run.rs` | 2,372 → 2,375 |
| `packages/tddy-daemon-rpc/src/exec_tool/ports.rs` | 509 → 514 |
| `packages/tddy-daemon-rpc/src/exec_tool/work_item_git_tools/git_work.rs` | 524 → 541 |
| `packages/tddy-daemon/src/runtime/mount_host.rs` | 552 → 553 |
| `packages/tddy-session-agents/src/session_agent_clone.rs` | 1,164 → 1,169 |
| `packages/tddy-session-files/src/context_files.rs` | 536 → 542 |
| `packages/tddy-session-files/src/host_documents.rs` | 551 → 561 |
| `packages/tddy-session-files/src/service.rs` | 585 → 596 |
| `packages/tddy-session-split/src/service_util.rs` | 657 → 660 |
| `packages/tddy-telegram-control/src/telegram_session_control/chaining_and_listing.rs` | 527 → 529 |
| `packages/tddy-telegram-control/src/telegram_session_control/pickers.rs` | 634 → 648 |
| `packages/tddy-worktree-service/src/service.rs` | 705 → 727 |
| `packages/tddy-worktree-service/src/worktree_files.rs` | 504 → 513 |

The two files #1377 took over the budget (`tddy-daemon-rpc/src/code_navigation.rs`, `tddy-work-queue/src/git_ops.rs`) are
split in that PR.

**Why deferred:** the growth is signature threading, not a concern that moved in. `#flat-deps` treats oversized packages with
`none` (the split order in [`2026-12-25-flat-dependencies-split-order.md`](./2026-12-25-flat-dependencies-split-order.md) owns
them), and PR #1377 (`#flat-deps` 7/15) is stacked on #1372 and threads the same argument further. The two files the change
took over the budget (`tddy-subagent-worktree/src/worktree.rs`, `tddy-sandbox/src/context_manifest/walk.rs`) are not in this
list: #1372 splits them.

**What closing it would take:** split each file under its own code-issue record (where it has one, under
`packages/<pkg>/docs/code-issues/`), `code-restructuring`-driven, after the `git-program-contract` stack lands, on a host
where the engine can run (it compiles with cargo).
