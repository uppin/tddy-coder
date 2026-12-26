# oversized-file: worktree.rs

**Location:** `packages/tddy-session-worktree/src/worktree.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1376 (`#flat-deps` 6/15)
**Metrics:** **593 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 593 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 593 | first record; 587 before #1376, +6 (the filesystem port) |

## What the tool found

The module holds a session's worktree setup.

## What would close it

A measured count at or below 500, by extracting one concern into a submodule.
