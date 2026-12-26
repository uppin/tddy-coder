# oversized-file: library.rs

**Location:** `packages/tddy-vm/src/library.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1382 (`#flat-deps` 12/15)
**Metrics:** **540 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 540 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 540 | first record; 557 before #1382, −17 (the filesystem port). Over budget before this PR, which did not grow it |

## What the tool found

The VM image library.

## What would close it

A measured count at or below 500, by extracting one concern into a submodule.
