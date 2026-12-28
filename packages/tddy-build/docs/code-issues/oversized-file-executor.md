# oversized-file: executor.rs

**Location:** `packages/tddy-build/src/executor.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1376 (`#flat-deps` 6/15)
**Metrics:** **524 production lines** (2026-12-28; 517 at detection) (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 524 > 500
**Restructure:** not designed
**Status:** Open — regressed 2026-12-28 (517 → 524 in #1479, `#flat-ports` 9/16; split deferred, the file is also modified by #1487) — **unclaimed**
    
## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 517 | first record; 507 before #1376, +10 (the filesystem port) |
| 2026-12-28 | 517 | re-measured at the wrap of #1474 (`#flat-ports 4/16`): the PR restructured this package's parts (proto contract, api, whole wiring tests) but did not touch `executor.rs` |
| 2026-12-28 | 524 | **worse** by 7 (517 → 524) in #1479 (`#flat-ports` 9/16): `ExecuteOptions` carries the `TasksFactory` port and `on` takes it. Split deferred: #1487 (`#flat-ports` 15/16) also modifies this file |
| 2026-12-28 | 517 → 510 | **better, not clean** in #1484 (`#flat-ports 12/16`): `ActionOutcome` and `ActionSandbox` moved to the build's api (the engine re-exports them at the old paths). Still over budget, stays open |

## What the tool found

The module holds the build executor.

## What would close it

A measured count at or below 500, by extracting one concern into a submodule.
