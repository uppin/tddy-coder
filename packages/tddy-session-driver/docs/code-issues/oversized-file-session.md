# oversized-file: session.rs

**Location:** `packages/tddy-session-driver/src/session.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1380 (`#flat-deps` 10/15)
**Metrics:** **676 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 676 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 676 | first record; 675 before #1380, +1 (the filesystem port) |
| 2026-12-26 | 676 | unchanged (676 → 676): `#flat-deps` 14/15 (#1384) passed the `Fs` port through a call here and did not grow the file |
| 2026-12-26 | 681 | **worse** by 5 (676 → 681): `#flat-deps` 15/15 (#1385), signature growth from passing the `Fs` port. Split deferred: under the 5-line bound this streak restores |

## What the tool found

The module drives one agent session.

## What would close it

A measured count at or below 500, by extracting one concern into a submodule.
