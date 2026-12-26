# 2026-12-25 — Ten files already over the file-length budget grew by the `GitProgram` argument

**Category:** Deferred — decided at PR #1372 `/pr-wrap` step 3.5 (`#flat-deps` 2/15)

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

**Why deferred:** the growth is signature threading, not a concern that moved in. `#flat-deps` treats oversized packages with
`none` (the split order in [`2026-12-25-flat-dependencies-split-order.md`](./2026-12-25-flat-dependencies-split-order.md) owns
them), and PR #1377 (`#flat-deps` 7/15) is stacked on #1372 and threads the same argument further. The two files the change
took over the budget (`tddy-subagent-worktree/src/worktree.rs`, `tddy-sandbox/src/context_manifest/walk.rs`) are not in this
list: #1372 splits them.

**What closing it would take:** split each file under its own code-issue record (where it has one, under
`packages/<pkg>/docs/code-issues/`), `code-restructuring`-driven, after the `git-program-contract` stack lands.
