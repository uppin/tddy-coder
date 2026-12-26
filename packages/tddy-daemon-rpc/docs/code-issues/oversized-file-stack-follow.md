# oversized-file: stack_follow.rs

**Location:** `packages/tddy-daemon-rpc/src/work_queue/stack_follow.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1380 (`#flat-deps` 10/15)
**Metrics:** **674 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 674 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 674 | first record; 671 before #1380, +3 (the filesystem port) |

## What the tool found

The module follows the group stacks of a work queue on GitHub.

## What would close it

A measured count at or below 500, by extracting one concern into a submodule.
