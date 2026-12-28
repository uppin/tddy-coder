# oversized-file: service.rs

**Location:** `packages/tddy-vm/src/service.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1382 (`#flat-deps` 12/15)
**Metrics:** **644 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 644 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 644 | first record; 640 before #1382, +4 (the filesystem port). Split deferred: under the 5-line bound this streak restores |
| 2026-12-28 | 644 → 644 | #1456 (`#flat-api` 1/9): touched by it and **unchanged by it** — the mechanical `tddy_service::` → `tddy_service_interface::` path rename only (rustfmt reflow on the renamed lines). Still over budget, stays open |

## What the tool found

The VM gRPC service: proto conversions, the host-image build task and the service implementation share one module.

## What would close it

A measured count at or below 500, by extracting one concern into a submodule.
