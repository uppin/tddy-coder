# 2026-12-03 — split the over-budget file `#pr-groups` 1/5 grew, after the stack lands

**Category:** Deferred from `#pr-groups` 1/5 `group-model` (#1107)
**Source:** `/pr-wrap` file-length gate on #1107, range `origin/master..HEAD` (merge-base of the
rebased branch), production lines counted to the first `#[cfg(test)]`
**Consent:** the operator's brief pre-approved deferring splits of files this PR pushed past 500 to
`docs/dev/todo/` — "Files crossing 500 lines: deferring the split to docs/dev/todo/ is approved"

#1107 grew two files that ended over the 500-production-line budget. One is still open:
`changeset/work_queue.rs` came under it on 2026-12-26 (538 → 397, `#flat-deps` 9/15, #1379).

| File | Production lines (`origin/master` → #1107) | What #1107 added | Record |
|---|---|---|---|
| `packages/tddy-daemon-rpc/src/exec_tool/work_queue_tools.rs` | 489 → 527 | the stack clients port's `stacks_for` (default refusal + forwarding) and the `WorkQueueOp::Group` dispatch arm; the group logic itself lives in `work_queue_tools/group_ops.rs` | `packages/tddy-daemon-rpc/docs/code-issues/oversized-file-work-queue-tools.md` |

**Why after the stack.** The daemon's `work_queue_tools.rs` is the dispatch port `#pr-groups` 4/5
(stack follow) and 5/5 (group session) wire further tools through. A split inside the stack's root
PR would hand every dependent node a mechanical-move conflict.

## What would close it

Decompose the file with the `code-restructuring` skill (or by hand where the engine refuses the
seam) along the seams its record names, in its own behaviour-preserving `refactor(...)` commit with a
green baseline before and after, and reconcile the record at that change's wrap. Delete this entry
when it is under budget.
