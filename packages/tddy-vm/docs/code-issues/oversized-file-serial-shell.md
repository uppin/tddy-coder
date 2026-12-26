# oversized-file: serial_shell.rs

**Location:** `packages/tddy-vm/src/serial_shell.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1382 (`#flat-deps` 12/15)
**Metrics:** **764 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 764 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 764 | first record; 769 before #1382, −5 (the filesystem port). Over budget before this PR, which did not grow it |

## What the tool found

The shell driven over a guest serial console.

## What would close it

A measured count at or below 500, by extracting one concern into a submodule.
