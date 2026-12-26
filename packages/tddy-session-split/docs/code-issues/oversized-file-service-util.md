# oversized-file: service_util.rs

**Location:** `packages/tddy-session-split/src/service_util.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1376 (`#flat-deps` 6/15)
**Metrics:** **659 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 659 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 659 | first record; 657 before #1376, +2 (the filesystem port) |

## What the tool found

The module holds the session-split service helpers.

## What would close it

A measured count at or below 500, by extracting one concern into a submodule.
