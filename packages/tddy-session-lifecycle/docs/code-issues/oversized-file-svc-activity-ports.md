# oversized-file: svc_activity_ports.rs

**Location:** `packages/tddy-session-lifecycle/src/connection_service/svc_activity_ports.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1379 (`#flat-deps` 9/15), production lines counted to the first `#[cfg(test)]`
**Metrics:** **507 production lines** (no `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 507 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 507 | first record; 504 before #1379, +3 (the `Fs` port). Split deferred: under the 5-line bound this streak restores |
| 2026-12-26 | 508 | **worse** by 1 (507 → 508): `#flat-deps` 14/15 (#1384), signature growth from passing the `Fs` port. Split deferred: under the 5-line bound this streak restores |
| 2026-12-30 | 513 | **worse** by 1 (512 → 513): `#flat-t4` 28 (#1593) injects the `user_dirs` port. Split deferred, see [the backlog entry](../../../../docs/dev/todo/2026-12-10-svc-activity-ports-oversized.md) |
| 2026-12-30 | 513 → 517 | **worse** by 4 in #1598 (`#flat-t4` 26): the usage accounting is handed to the activity service. Split deferred, see the PR |

## What would close it

A measured count at or below 500, by extracting one concern into a submodule. The seam is named in
[the backlog entry](../../../../docs/dev/todo/2026-12-10-svc-activity-ports-oversized.md).
