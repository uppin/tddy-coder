# oversized-file: index.rs — the warm workspace index

**Location:** `packages/tddy-index-daemon/src/index.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` file-length gate on #1378 (`#flat-deps` 8/15)
**Metrics:** **513 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Restructure:** required
**Status:** Open — pre-existing; #1378 did not grow it
**Claimed by:** none

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 513 | 517 on the base; 513 with #1378 |

## What would close it

Bring it under 500 production lines. Not analysed for seams.
