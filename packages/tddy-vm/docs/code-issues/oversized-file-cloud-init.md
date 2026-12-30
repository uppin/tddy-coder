# oversized-file: cloud_init.rs

**Location:** `packages/tddy-vm/src/cloud_init.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1382 (`#flat-deps` 12/15)
**Metrics:** **1493 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 1493 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 1493 | first record; 1540 before #1382, −47 (the filesystem port). Over budget before this PR, which did not grow it |
| 2026-12-28 | 1532 → 1523 | **better, not closed** — #1544 (`#flat-t4`): values moved to the crate's `:api` and wiring; nothing else split |

## What the tool found

Cloud-init recipe types, rendering and the seed image.

## What would close it

A measured count at or below 500, by extracting one concern into a submodule.
