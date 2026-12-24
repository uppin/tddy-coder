# oversized-file: merges/stash.rs

**Location:** `packages/tddy-git-stub/src/merges/stash.rs`
**Category:** oversized-file
**Detected:** 2026-12-24 — `/pr-wrap` step 3.5 file-length gate on PR #1325 (`feature/bazel-rust-2/git-stub-merge`), production lines counted to the first `#[cfg(test)]`
**Metrics:** **519 production lines** · budget 500 · **1.04× over**
**Thresholds breached:** length 519 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**; deferred to post-stack restructuring follow-up (`docs/dev/todo/2026-12-24-tddy-git-stub-oversized-modules.md`)

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-24 | 0 → 519 | first detection at #1325 wrap (`904e44ce6`) |

## What would close it — candidate seams (not proven)

Move `STASH_REF`, `StashEntry`, `reflog_path`, `stack`, `write_stack`, `position`, `entry_commit` (~115 lines) into `merges/stash_reflog.rs` via `tddy-tools restructure`.
