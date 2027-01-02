# oversized-file: close_task.rs

**Location:** `packages/tddy-session-lifecycle/src/connection_service/svc_close_session/close_task.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1383 (`#flat-deps` 13/15)
**Metrics:** **600 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 600 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 600 | first record; 599 before #1383, +1 (the filesystem port). Split deferred: under the 5-line bound this streak restores |
| 2026-12-30 | 603 → 602 | **better** by 1 (#flat-t4 49). Still over budget; stays open |
| 2026-12-31 | 602 → 607 | **worse** by 5 in #1635 (`#flat-t4` 23b): the removal is asked through the port. Split not done: the node adds only injection |
| 2027-01-02 | 607 → 608 | **worse** by 1 (`#flat-t4` 39b): the git resolver is passed on. Split not done: the node adds only injection |

## What the tool found

The module holds the session close task: its plan, its steps and its record. Also named by `docs/dev/todo/2026-11-24-close-task-rs-over-budget.md`.

## What would close it

A measured count at or below 500, by extracting one step group into a submodule.
