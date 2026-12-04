# 2026-12-03 — split the two over-budget files `#pr-groups` 1/5 grew, after the stack lands

**Category:** Deferred from `#pr-groups` 1/5 `group-model` (#1107)
**Source:** `/pr-wrap` file-length gate on #1107, range `origin/master..HEAD` (merge-base of the
rebased branch), production lines counted to the first `#[cfg(test)]`
**Consent:** the operator's brief pre-approved deferring splits of files this PR pushed past 500 to
`docs/dev/todo/` — "Files crossing 500 lines: deferring the split to docs/dev/todo/ is approved"

#1107 grew two files that end over the 500-production-line budget. Neither is decomposed in #1107.

| File | Production lines (`origin/master` → #1107) | What #1107 added | Record |
|---|---|---|---|
| `packages/tddy-changeset/src/changeset/work_queue.rs` | 497 → 538 | the group model — `WorkItem.group` / `WorkItem.member_of` with their serde defaults, `WorkItemGroup`, `GroupStack`, `WorkItem::is_group`, `WorkQueue::group_of` | `packages/tddy-changeset/docs/code-issues/oversized-file-work-queue.md` |
| `packages/tddy-daemon-rpc/src/exec_tool/work_queue_tools.rs` | 489 → 527 | the stack clients port's `stacks_for` (default refusal + forwarding) and the `WorkQueueOp::Group` dispatch arm; the group logic itself lives in `work_queue_tools/group_ops.rs` | `packages/tddy-daemon-rpc/docs/code-issues/oversized-file-work-queue-tools.md` |

**Why after the stack.** Both files are ones the later `#pr-groups` nodes touch: the group model is
what 2/5, 4/5 and 5/5 compile against, and the daemon's `work_queue_tools.rs` is the dispatch port
4/5 (stack follow) and 5/5 (group session) wire further tools through. A split inside the stack's
root PR would hand every dependent node a mechanical-move conflict.

## What would close it

After `#pr-groups` lands, decompose each file with the `code-restructuring` skill (or by hand where
the engine refuses the seam) along the seams its record names, each in its own
behaviour-preserving `refactor(...)` commit with a green baseline before and after, and reconcile
each record at that change's wrap. Delete this entry when both are under budget, or narrow it to the
files that are not.
