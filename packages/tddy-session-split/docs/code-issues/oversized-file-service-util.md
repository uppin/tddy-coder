# oversized-file: service_util.rs

**Location:** `packages/tddy-session-split/src/service_util.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1376 (`#flat-deps` 6/15)
**Metrics:** **659 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 659 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 659 | first record; 657 before #1376, +2 (the filesystem port) |
| 2026-12-26 | 660 | **worse** by 1 (659 → 660): `#flat-deps` 9/15 (#1379), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-26 | 664 | **worse** by 4 (660 → 664): `#flat-deps` 10/15 (#1380), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-26 | 668 | **worse** by 4 (664 → 668): `#flat-deps` 12/15 (#1382), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-26 | 672 | **worse** by 4 (668 → 672): `#flat-deps` 13/15 (#1383), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-26 | 651 | **better** by 24 (675 → 651): `#flat-deps` 15/15 (#1385) passes the `Fs` port here and moves a block into a child module. Still over budget |
| 2026-12-28 | 651 → 651 | #1461 (`#flat-api` 6/9): the shell parameters became the port's api type (`tddy_remote_shell_api::api::RemoteShell`); signatures unchanged. Touched, unchanged; still over budget, stays open |
| 2026-12-30 | 648 → 639 | **better** by 9 in #1599 (`#flat-t4` 29): the shell slot holds the `UserShells` port. Still over budget |
| 2026-12-30 | 639 → 640 | **worse** by 1 (#flat-t4 65): `find_registered_project` takes the `UserDirs` port. Split deferred: a signature line, no concern moved in |
| 2026-12-31 | 640 -> 633 | **better, not clean** by 7 in #1620 (`#flat-t4` 52): the embedder and index task moved behind `SemanticIndexer`. Still over budget, stays open |

## What the tool found

The module holds the session-split service helpers.

## What would close it

A measured count at or below 500, by extracting one concern into a submodule.
