# oversized-file: stack_follow.rs

**Location:** `packages/tddy-daemon-rpc/src/work_queue/stack_follow.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1380 (`#flat-deps` 10/15)
**Metrics:** **703 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 703 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 674 | first record; 671 before #1380, +3 (the filesystem port) |
| 2026-12-31 | 695 | #1633: the conversion of GitHub's stack into the queue rules' input |
| 2026-12-31 | 703 | **worse** by 8: #1634 (`#flat-t4` 72b), the injected engine |

## What the tool found

The module follows the group stacks of a work queue on GitHub.

## What would close it

A measured count at or below 500, by extracting one concern into a submodule.
