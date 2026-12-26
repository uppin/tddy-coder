# oversized-file: qemu.rs

**Location:** `packages/tddy-vm/src/qemu.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1382 (`#flat-deps` 12/15)
**Metrics:** **839 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 839 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 839 | first record; 845 before #1382, −6 (the filesystem port). Over budget before this PR, which did not grow it |

## What the tool found

QEMU invocation and process control.

## What would close it

A measured count at or below 500, by extracting one concern into a submodule.
