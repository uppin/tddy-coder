# oversized-file: vault.rs

**Location:** `packages/tddy-credentials/src/vault.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1371 (`#flat-deps` 1/15)
**Metrics:** **603 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 603 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 603 | first record; better by 13 in #1371 (616 → 603), still over |

## What the tool found

The module holds the credential vault: the sealed file, its unlock slots and record operations.

## What would close it

A measured count at or below 500.
