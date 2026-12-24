# oversized-file: merges/rebase.rs

**Location:** `packages/tddy-git-stub/src/merges/rebase.rs`
**Category:** oversized-file
**Detected:** 2026-12-24 — `/pr-wrap` step 3.5 file-length gate on PR #1325 (`feature/bazel-rust-2/git-stub-merge`), production lines counted to the first `#[cfg(test)]`
**Metrics:** **546 production lines** · budget 500 · **1.09× over**
**Thresholds breached:** length 546 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**; deferred to post-stack restructuring follow-up (`docs/dev/todo/2026-12-24-tddy-git-stub-oversized-modules.md`)

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-24 | 0 → 546 | first detection at #1325 wrap (`904e44ce6`) |

## What would close it — candidate seams (not proven)

Move `State`, `Pick`, `pick_line`, `parse_picks`, `join_lines`, `persist_state`, `load_state`, `clear_rebase_state`, `attach_head` (~135 lines) into `merges/rebase_state.rs` via `tddy-tools restructure`.
