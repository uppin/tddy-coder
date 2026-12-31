# tddy-work-queue

The PR-stack data model and its git/GitHub operations: everything that reads or writes a session's
`Changeset.stack`, and the syncs that keep a node's branch and pull request in line with it. Its
interface (`api/`) defines the `work_queue.WorkQueueService` handler trait and the engine port
`WorkQueueEngine`, which `port.rs` implements and `tddy-daemon` injects; the adapter and the
transport entry are `tddy-daemon-rpc`'s. What the queue decides without git, GitHub or a store is
`tddy-work-queue-rules`' (`rules/`).

**`tddy-work-queue` depends on the `tddy-changeset` and `tddy-session-store` apis, `tddy-git`,
`tddy-github`, `tddy-workflow`, `tddy-service-interface` and `rules/`, and must never depend on
`tddy-workflow-recipes` or `tddy-session-lifecycle`.** The `pr-stack` workflow recipe is removed;
stacks are planned and driven through the project stack record
and the `pr_*` stack tools, which call everything below.

## Module layout

| Module | Owns |
|---|---|
| `item_ops/` | every writer of `Changeset.stack` and the git/GitHub syncs around it; `mod.rs` re-exports all of it, so callers name only `item_ops::*` |
| `item_ops/order.rs` | display order: `move_work_item` (`assign_missing_display_order` is `rules/src/numbering.rs`) |
| `item_ops/nodes.rs` | add / update / delete planned nodes, `set_work_item_parents` |
| `item_ops/repoint.rs` | `repoint_work_item` and the rebase / force-push / PR re-target it shares with `set_work_item_parents` |
| `item_ops/adopt.rs` | `adopt_pr_as_stack_node`, `adopt_pr_as_work_item`, `sync_node_to_github_pr` |
| `item_ops/pull_base.rs` | `pull_base_into_node_branch`, `BaseSyncStrategy` |
| `docs.rs` | per-node `PRD.md` / `changeset.md` paths, writing and validation |
| `rules/src/` | the queue's decisions: `lineage`, `waves`, `schedule`, `groups`, `group_session`, `group_stack_sync`, `internal_status`, `item_links` / `item_files` / `item_annotations`, `node_views` (`NodeView`, `effective_base_ref`), `line_branches`, `numbering`, `pull_numbers`, `op_journal` (`WorkQueueOpJournal`, `MergePhase`) |
| `engine.rs` | `propagate`, `land` behind the `QueueGit` / `QueueGithub` ports (replaced `execute_stack_merge`, `execute_stack_repoint`) |
| `port.rs` | `LocalWorkQueueEngine`: the engine port, one call of this crate's functions per method |
| `assess.rs` | assembling node views from the queue and its child sessions |
| `git_ops.rs` | rebase / merge-base / force-push / commit / push helpers |
| `pr_insight.rs` | read-side shaping for the PR-inspection tools; `pr_number_from_status_url` |
| `api/rpc.rs` | `WorkQueueHandler`, its stream types, `WORK_QUEUE_SERVICE` (reached as `tddy_work_queue::api::rpc`) |

Dependencies, the seam tests and each module's surface:
[docs/architecture.md](docs/architecture.md).
