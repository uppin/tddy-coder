# oversized-file: view_state.rs

**Location:** `packages/tddy-tui/src/view_state.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1371 (`#flat-deps` 1/15)
**Metrics:** **1,001 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 1001 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 1001 | first record; 958 before #1371, **+43**: `ViewState` takes `Arc<dyn Fs>`, so its derived `Default` became an explicit field-by-field constructor. Split deferred: no restructure engine on a Bazel-only host |

## What the tool found

The module holds `ViewState`, its constructor and the key handlers of every input mode.

## What would close it

A measured count at or below 500: the per-mode key handlers are the seam (see the `complexity-view-state-*` records). Grouping the fields that have a `Default` into a sub-struct would also remove the explicit constructor.
