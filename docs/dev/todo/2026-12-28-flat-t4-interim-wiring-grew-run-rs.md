# 2026-12-28 — `tddy-coder`'s `run.rs` grew by three lines of interim wiring

**Category:** Deferred — decided at PR #1547 wrap, step 3.5 (`#flat-t4` 9)

`packages/tddy-coder/src/run.rs` went from 2,338 to 2,341 production lines (budget 500): it constructs
`FsHeadReader` and `FsActionSummaryLister` where it hands them on.

**Why deferred:** the file is 4.6 times over budget before this change, and the added lines are interim
constructions that the node C3 moves into wiring. Splitting it is the work of its
[code-issue record](../../../packages/tddy-coder/docs/code-issues/oversized-file-run.md), not of a
no-behaviour-change dependency cut.

**What closing it would take:** the seams that record designs.
