# Deferred: the oversized-file splits the host-tools node grew (`#host-roster` 9/10, #1128)

**Date:** 2026-12-06
**Category:** Deferred refactor (operator consent)
**PR:** [#1128](https://github.com/uppin/tddy-coder/pull/1128)

## What was deferred

The `/pr-wrap` step 3.5 file-length gate flagged four files over the 500-production-line budget in
#1128's range (`origin/master...HEAD`). The operator's brief for this run was explicit: **"NO code
restructuring or file splits: where a size or code-issues gate asks for one, write a deferral record
instead."** No split was made; the findings are recorded instead, one per file:

| File | Production lines (base → HEAD) | Record |
|---|---|---|
| `packages/tddy-daemon/src/runtime/mount.rs` | 489 → 505 (pushed past) | `packages/tddy-daemon/docs/code-issues/oversized-file-mount.md` |
| `packages/tddy-daemon-rpc/src/exec_tool/project_home.rs` | 501 → 504 (grew while over) | `packages/tddy-daemon-rpc/docs/code-issues/oversized-file-project-home.md` |
| `packages/tddy-daemon/src/host_roster_wiring.rs` | 597 → 599 (grew while over) | `packages/tddy-daemon/docs/code-issues/oversized-file-host-roster-wiring.md` |
| `packages/tddy-daemon-rpc/src/exec_tool/work_queue_tools.rs` | 529 → 523 (improved) | `packages/tddy-daemon-rpc/docs/code-issues/oversized-file-work-queue-tools.md` |

## Why now was not the time

The node's own changeset forbids restructuring the parents' surfaces, and the growth each file took
from this PR is small and single-purpose (the host-tools attach/dispatch beside the task-tools one;
the lifecycles exposure beside the roster). Splitting `mount.rs`, `project_home.rs` or
`host_roster_wiring.rs` mid-stack would have cascaded rename fallout through the stack's remaining
node (n10, `#host-roster` task-output-view) for a few lines of growth — the same trade-off the
`#pr-groups` stack made in `docs/dev/todo/2026-12-03-pr-groups-group-model-deferred-oversized-file-splits.md`.

## What would close it

Take each recorded split with the `code-restructuring` skill (green baseline before, engine-driven
intents, same green after) — `mount.rs` first (the only file this PR pushed past the budget), then
`project_home.rs`. The `work_queue_tools.rs` improvement came free with the `worktree_disk` removal;
its own seams are already recorded in its file.
