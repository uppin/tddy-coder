# oversized-file: land.rs

**Location:** `packages/tddy-daemon-rpc/src/work_queue/land.rs`
**Category:** oversized-file
**Detected:** 2027-01-01 by the `/pr-wrap` step 3.5 file-length gate on #1698 (`#queue-truth` 2/12)
**Metrics:** **517 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 517 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2027-01-01 | 511 → 517 | first record; #1698 grew it by 6 (the merge method read from a schedule and from `LandWorkQueueRequest`). Split not done: flat-deps rows P126/P128/P138/P295/P146 cut this file, and a split here would conflict with them (orchestrator, 2027-01-01) |

## What the tool found

The module holds the land RPC and the schedule fire action.

## What would close it

A measured count at or below 500, by extracting the schedule fire action or the land RPC into a submodule once the flat-deps rows have moved the file.
