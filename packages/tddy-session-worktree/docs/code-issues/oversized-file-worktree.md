# oversized-file: worktree.rs

**Location:** `packages/tddy-session-worktree/src/worktree.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1376 (`#flat-deps` 6/15)
**Metrics:** **559 production lines** (2026-12-28; 593 at detection; counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 559 > 500
**Restructure:** not designed
**Status:** Open — partially fixed (the persisted integration base is out; 59 lines remain over) — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 593 | first record; 587 before #1376, +6 (the filesystem port) |
| 2026-12-26 | 558 | **better, not clean** by `#flat-deps` 9/15 (#1379): 593 → 558. Passing the `Fs` port took the file to 610, so `resolve_persisted_worktree_integration_base_for_session*` moved to `persisted_integration_base.rs` (re-exported at the old paths) |
| 2026-12-28 | 559 | **worse** by 1 (558 → 559): `#flat-ports` 13/16 (#1485) switched the worktree to the changeset store's `:api` — `use` lines only. Not split: the file was already over budget and the PR grew it by one mechanical line (alert-only at the step-3.5 gate) |

## What the tool found

The module holds a session's worktree setup.

## What would close it

A measured count at or below 500, by extracting one concern into a submodule.
