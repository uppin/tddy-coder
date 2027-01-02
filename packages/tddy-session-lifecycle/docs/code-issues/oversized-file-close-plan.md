# oversized-file: close_plan.rs

**Location:** `packages/tddy-session-lifecycle/src/connection_service/svc_close_session/close_plan.rs`
**Category:** oversized-file
**Detected:** 2026-12-31 by the `/pr-wrap` step 3.5 file-length gate on #1635 (`#flat-t4` 23b)
**Metrics:** **536 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 536 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-31 | 494 → 536 | first record; the reads go through the worktree port, with the refusal of a host given none. Split not done: the node adds only injection |
| 2027-01-02 | 536 → 538 | **worse** by 2 (`#flat-t4` 39b): the git resolver is passed on. Split not done: the node adds only injection |

## What would close it

Move the session-worktree planning (local and target) into a submodule.
