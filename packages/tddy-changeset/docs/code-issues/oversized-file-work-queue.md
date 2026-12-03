# oversized-file: work_queue.rs — the changeset's work-queue model and store

**Location:** `packages/tddy-changeset/src/changeset/work_queue.rs`
**Category:** oversized-file
**Detected:** 2026-12-03 by the `/pr-wrap` file-length gate on #1107 (`#pr-groups` 1/5)
**Metrics:** **538 production lines** (2026-12-03, #1107 at its wrap; 497 on `origin/master`), counted to the first `#[cfg(test)]` · budget 500 · ~1.08× over
**Thresholds breached:** length 538 > 500
**Restructure:** required — module seams (see below)
**Status:** Open — split deferred with the operator's consent during #1107's run (the operator's brief pre-approved deferring splits of files this PR pushed past 500 to `docs/dev/todo/`), recorded in `docs/dev/todo/2026-12-03-pr-groups-group-model-deferred-oversized-file-splits.md`. `#pr-groups` 2/5 (group rows) renders this model on the web and may touch the same file.

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-03 | 497 → 538 | #1107: the group model — `WorkItem.group` / `WorkItem.member_of` with their serde defaults, `WorkItemGroup`, `GroupStack`, `WorkItem::is_group`, `WorkQueue::group_of` and the `ScheduleKind` arms the group schedule carries. All of it is one concern (the model) added to a file that holds the whole queue record |

## Why it is not split in #1107

The growth is the group model the `#pr-groups` stack is built on: 2/5, 4/5 and 5/5 compile against
these types. A mechanical move inside the stack's root PR would put an unrelated-looking relocation
of hundreds of lines in the diff every dependent node reads first.

## What would close it

Take the file under 500 with the `code-restructuring` skill, after the `#pr-groups` stack lands.
Candidate seams (re-derive with `restructure anchors` against the tree of the day):

| Seam | Items |
|---|---|
| A | the group model (`WorkItemGroup`, `GroupStack`, the `group` / `member_of` fields' impls) into `changeset/work_queue/groups.rs` |
| B | the schedule/`ScheduleKind` section into its own module |
