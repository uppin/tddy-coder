# oversized-file: project/coordinate_handlers.rs

**Location:** `packages/tddy-daemon-rpc/src/project/coordinate_handlers.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1385 (`#flat-deps` 15/15)
**Metrics:** **503 production lines** (counted to the first `#[cfg(test)]` module) · budget 500
**Thresholds breached:** length 503 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 503 | first record; 502 before #1385, +1 (the filesystem port). Split deferred: under the 5-line bound this streak restores |
| 2026-12-30 | 513 | **worse** by 1 (512 → 513): #1611 (`#flat-t4` 39), the git resolver passed to the clone. Split deferred, same todo |
