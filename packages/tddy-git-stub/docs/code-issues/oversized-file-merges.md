# oversized-file: merges.rs

**Location:** `packages/tddy-git-stub/src/merges.rs`
**Category:** oversized-file
**Detected:** 2026-12-24 — `/pr-wrap` step 3.5 file-length gate on PR #1325 (`feature/bazel-rust-2/git-stub-merge`), production lines counted to the first `#[cfg(test)]`
**Metrics:** **661 production lines** · budget 500 · **1.32× over**
**Thresholds breached:** length 661 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**; deferred to post-stack restructuring follow-up (`docs/dev/todo/2026-12-24-tddy-git-stub-oversized-modules.md`)

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-24 | 0 → 661 | first detection at #1325 wrap (`904e44ce6`); combines shared merge helpers, `git merge`, and `git merge-tree --write-tree` |

## What would close it — candidate seams (not proven)

Move `git merge` (`parse_merge`, `merge`, `conclude_merge`, ~275 lines) to `merges/merge.rs` and `git merge-tree` (~112 lines) to `merges/merge_tree.rs` via `tddy-tools restructure`.
