# oversized-file: context_files.rs

**Location:** `packages/tddy-session-files/src/context_files.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1371 (`#flat-deps` 1/15)
**Metrics:** **537 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 537 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 537 | first record; 536 before #1371, +1 (a filesystem-port argument) |

## What the tool found

The module holds the session context-file listing and reading.

## What would close it

A measured count at or below 500, by extracting one concern into a submodule.
