# oversized-file: cli_session_worktree.rs

**Location:** `packages/tddy-agent-launch/src/cli_session_worktree.rs`
**Category:** oversized-file
**Detected:** 2026-11-30 — `/pr-wrap` step 3.5 file-length gate on `fix/remote-clone-deadline`, production lines counted to the first `#[cfg(test)]`
**Metrics:** **544 production lines** · budget 500 · **1.09× over**
**Thresholds breached:** length 544 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**
**Verified:** ⚠ **not hand-verified** — the line count is machine-measured; the seams are a first reading of the item list

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-11-30 | 544 | first detection. Was 547 on `master`; `fix/remote-clone-deadline` shrank it by 3 (the remote setup budget lives in `tddy-git`), so it was not grown here |

## What would close it — candidate seams (not proven)

| Seam | Items | Out |
|---|---|---|
| A | the remote cut: `remote_worktree`, `remote_worktree_through`, `record_the_cut_branch`, `remote_cut_base`, `recorded_by` / `ProgressCalls` | ~200 |

Prove the seam with `restructure check --deep` before applying it.
