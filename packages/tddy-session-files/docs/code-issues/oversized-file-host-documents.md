# oversized-file: host_documents.rs

**Location:** `packages/tddy-session-files/src/host_documents.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1380 (`#flat-deps` 10/15)
**Metrics:** **552 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 552 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 552 | first record; 551 before #1380, +1 (the filesystem port) |

## What the tool found

The module serves the host documents of a session.

## What would close it

A measured count at or below 500, by extracting one concern into a submodule.
