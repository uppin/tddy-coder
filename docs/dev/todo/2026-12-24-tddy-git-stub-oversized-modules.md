# 2026-12-24 — `tddy-git-stub`: decompose six oversized modules (>500 production lines) after the `git-seam` stack lands

**Category:** Technical debt
**Source:** `#bazel-rust-2` 16/19 (`feature/bazel-rust-2/git-stub-merge`, PR #1325) — `/pr-wrap` Step 3.5 file-length gate

## Why it was deferred

Six non-test modules in `packages/tddy-git-stub/src/` are over the 500-production-line budget at the wrap of `#1325` (measured to the first `#[cfg(test)]`):

| File | Before → After (`#1325`) | Reason deferred |
|---|---|---|
| `packages/tddy-git-stub/src/diffs/apply.rs` | `1110 → 1122` | Shared with parent PR `#1323` (`git-stub-diff`); splitting on a stacked branch breaks rebase/merge against `#1323` (`/pr-wrap` Step 3.5 stack-branch stop). |
| `packages/tddy-git-stub/src/diffs/diff.rs` | `1088 → 1406` | Shared with parent PR `#1323` (`git-stub-diff`); same stack-branch stop. |
| `packages/tddy-git-stub/src/remotes.rs` | `1147 → 1234` | Shared with parent PR `#1321` (`git-stub-remotes`); same stack-branch stop. |
| `packages/tddy-git-stub/src/merges.rs` | `0 → 661` | Added in earlier `#1325` commit `904e44ce6`; deferred to the same post-stack `/code-restructuring` pass (`tddy-tools restructure` with warm `tddy-index-daemon`) rather than hand-moving code in an AFK wrap. |
| `packages/tddy-git-stub/src/merges/rebase.rs` | `0 → 546` | Same (`904e44ce6`); state persistence (`State`, `persist_state`, `load_state`, `clear_rebase_state`) is a ~135-line seam into `merges/rebase_state.rs`. |
| `packages/tddy-git-stub/src/merges/stash.rs` | `0 → 519` | Same (`904e44ce6`); reflog stack storage (`StashEntry`, `stack`, `write_stack`, `position`, `entry_commit`) is a ~115-line seam into `merges/stash_reflog.rs`. |

Each file also has its own `packages/tddy-git-stub/docs/code-issues/oversized-file-*.md` record.

## What would close it

Once `#1321`–`#1325` have landed on `master`, run one `/code-restructuring` pass over `packages/tddy-git-stub` via `tddy-tools restructure` (driving rust-analyzer through `tddy-index-daemon`) to split each of the six files below 500 production lines, then delete this TODO and the six `packages/tddy-git-stub/docs/code-issues/oversized-file-*.md` records.
