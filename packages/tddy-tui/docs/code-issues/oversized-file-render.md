# oversized-file: render.rs

**Location:** `packages/tddy-tui/src/render.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1371 (`#flat-deps` 1/15)
**Metrics:** **1,512 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 1512 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 1512 | first record; unchanged in #1371 (1512 → 1512), touched only |

## What the tool found

The module holds the terminal frame drawing.

## What would close it

A measured count at or below 500 (see the `complexity-render-*` records).
