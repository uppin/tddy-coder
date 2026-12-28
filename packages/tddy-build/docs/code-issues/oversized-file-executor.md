# oversized-file: executor.rs

**Location:** `packages/tddy-build/src/executor.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1376 (`#flat-deps` 6/15)
**Metrics:** **517 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 517 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 517 | first record; 507 before #1376, +10 (the filesystem port) |
| 2026-12-28 | 517 | re-measured at the wrap of #1474 (`#flat-ports 4/16`): the PR restructured this package's parts (proto contract, api, whole wiring tests) but did not touch `executor.rs` |

## What the tool found

The module holds the build executor.

## What would close it

A measured count at or below 500, by extracting one concern into a submodule.
