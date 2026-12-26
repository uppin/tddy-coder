# oversized-file: git_work.rs

**Location:** `packages/tddy-daemon-rpc/src/exec_tool/work_item_git_tools/git_work.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1380 (`#flat-deps` 10/15)
**Metrics:** **525 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 525 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 525 | first record; 524 before #1380, +1 (the filesystem port) |

## What the tool found

The module holds the git work of the work-item tools.

## What would close it

A measured count at or below 500, by extracting one concern into a submodule.
