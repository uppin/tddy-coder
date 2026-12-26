# oversized-file: coverage.rs

**Location:** `packages/tddy-code-analysis/src/coverage.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1371 (`#flat-deps` 1/15)
**Metrics:** **612 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 612 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 785 | first record; better by 14 in #1371 (799 → 785), still over |
| 2026-12-26 | 612 | #1406 moved the harness build and the test runs to `harness_source`; still over |

## What the tool found

The module holds coverage capture: the run of each harness's tests, profile merging and report export.

## What would close it

A measured count at or below 500.
