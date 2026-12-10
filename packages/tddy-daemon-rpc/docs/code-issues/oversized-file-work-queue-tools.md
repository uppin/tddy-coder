# oversized-file: work_queue_tools.rs — the daemon's stack-tool port

**Location:** `packages/tddy-daemon-rpc/src/exec_tool/work_queue_tools.rs`
**Category:** oversized-file
**Detected:** 2026-12-03 by the `/pr-wrap` file-length gate on #1107 (`#pr-groups` 1/5)
**Metrics:** **527 production lines** (2026-12-03, #1107 at its wrap; 489 on `origin/master`), counted to the first `#[cfg(test)]` · budget 500 · ~1.05× over
**Thresholds breached:** length 527 > 500
**Restructure:** required — module seams (see below)
**Status:** Open — split deferred with the operator's consent during #1107's run (the operator's brief pre-approved deferring splits of files this PR pushed past 500 to `docs/dev/todo/`), recorded in `docs/dev/todo/2026-12-03-pr-groups-group-model-deferred-oversized-file-splits.md`. `#pr-groups` 4/5 (stack follow) and 5/5 (group session) wire further tools through this port.

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-03 | 489 → 527 | #1107: the `DaemonStackTools` struct grew the group tools' inputs (the stack clients port, the watch and armer fields already there) — the growth is `WorkQueueGithubClients::stacks_for`'s default refusal, its `RecordingGithubClient` forwarding, and the `WorkQueueOp::Group` dispatch arm in `run_stack_op`; the group logic itself lives in `work_queue_tools/group_ops.rs` |
| 2026-12-03 | 527 → 529 | #1110 (`#pr-groups` 4/5): the two new submodule declarations (`mod group_stack_sync;`, `mod group_status;`) — the stack-follow serving went into `group_stack_sync.rs`, not this port; the group logic this PR added lives in `group_ops.rs` (which this PR split from 651 to 380 production lines) and its new modules. Touched, not closed — the split stays deferred to after the `#pr-groups` stack lands, as recorded above |
| 2026-12-04 | 529 (unchanged) | #1111 (`#pr-groups` 5/5): the file untouched — the group-session serving lives in `exec_tool/work_item_git_tools/group_legs/` and its routing in `project_home.rs`/`work_item_git_tools.rs`; the deferral to after the stack lands stands (this node is the stack's last) |
| 2026-12-06 | 529 → 523 | #1128 (`#host-roster` 9/10): improved by 6 — the per-node `worktree_disk` merge left `status_through_inbox` (the `worktree_disk.rs` module and its unit tests went with it); the `worktree_sizes` field went with the merge. Still over budget; the split stays deferred |
| 2026-12-10 | 523 (unchanged) | #1193 (`#key-unlock` 5/7): the file untouched, by this changeset's prerequisite ("the fetch settles through `queue_ports.rs`, which is not the recorded file; add nothing to the recorded file") — the queue fetch's settle lives in `exec_tool/work_item_git_tools/git_work/queue_ports.rs`. The gap that rule leaves — the tool-armed schedule's fetch cannot reach the gate through `DaemonStackTools` — is recorded in `docs/dev/todo/2026-12-10-key-unlock-daemon-git-key-tool-armed-schedule-fetch-settles-nobody.md`, whose fix rides this file's seam A |

## Why it is not split in #1107

The file is the port every stack tool is dispatched through; `#pr-groups` 4/5 and 5/5 edit the same
dispatch and the same struct, so a split here would hand every later node a conflict.

## What would close it

Take the file under 500 with the `code-restructuring` skill, after the `#pr-groups` stack lands.
Candidate seams (re-derive with `restructure anchors` against the tree of the day):

| Seam | Items |
|---|---|
| A | the `DaemonStackTools` construction and its field plumbing into a `work_queue_tools/port.rs` |
| B | the GitHub client ports (`WorkQueueGithub`, `WorkQueueGithubClients`, `RecordingGithubClient`) into `work_queue_tools/github_ports.rs` |
