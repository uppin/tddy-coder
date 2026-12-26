# oversized-file: tddy_host.rs

**Location:** `packages/tddy-vm/src/tddy_host.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1382 (`#flat-deps` 12/15)
**Metrics:** **523 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 523 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 523 | first record; 522 before #1382, +1 (the filesystem port). Split deferred: under the 5-line bound this streak restores |

## What the tool found

The tddy host recipe (cloud-init user data, daemon config) and the host image bake share one module.

## What would close it

A measured count at or below 500, by extracting one concern into a submodule.
