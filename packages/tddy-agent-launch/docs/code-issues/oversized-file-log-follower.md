# oversized-file: log_follower.rs

**Location:** `packages/tddy-agent-launch/src/log_follower.rs`
**Category:** oversized-file
**Detected:** 2026-12-05 — `/pr-wrap` step 3.5 file-length gate on #1141 (`#bounds` 9/13), production lines counted to the first `#[cfg(test)]`
**Metrics:** **536 production lines** · budget 500 · **1.07× over**
**Thresholds breached:** length 536 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**. Deferred to the #bounds sweep node (operator 2026-12-05)

**Verified:** ⚠ **not hand-verified** — the line count is machine-measured; the seams are a first reading of the item list

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-05 | 522 → 536 | #1141 (`#bounds` 9/13): both followers now pace through `follow_pacing::FollowPacing` (`file_size` returns the error instead of swallowing it, `follow`/`follow_polling` sleep the pacing step). Not split in this PR: Deferred to the #bounds sweep node (operator 2026-12-05) |

## What would close it — candidate seams (not proven)

| Seam | Items | Out |
|---|---|---|
| A | `FollowOffset` with `write_atomically` and `remove_if_present` (~150) | the streaming/polling readers and the sink port |

Prove the seam with `restructure check --deep` before applying it.
