# tddy-work-queue architecture

## Overview

The PR-stack data model and its git/GitHub operations: every writer of a session's
PR stack (held in its project's stack store), the read-side views the orchestrator decides from, the per-PR documents, the
syncs that keep a node's branch and pull request in line with its place in the stack. Its interface,
`api/` (`tddy_work_queue_api`, reached as `tddy_work_queue::api`), is the `work_queue.WorkQueueService`
handler trait the daemon implements. What the queue decides without git, GitHub or a store is the
library `rules/` (`tddy-work-queue-rules`). Product
behaviour is specified in [pr-stacking.md](../../../docs/ft/coder/pr-stacking.md) and
[pr-stack-docs.md](../../../docs/ft/coder/pr-stack-docs.md).

None of it is a workflow recipe, and no workflow recipe drives a stack: stacks are planned and driven
through the project stack view and the daemon's `pr_*` tools.

## Dependencies

| Crate | What this crate takes from it |
|---|---|
| `tddy-changeset` (api) | `changeset::{WorkItem, WorkQueue, Changeset}`, `store::{read_changeset_on, read_session_stack, update_stack_atomic, WorkQueueGraph}`, `work_queue_store::WorkQueueStore` |
| `tddy-session-store` (api) | `error::WorkflowError` |
| `tddy-git` (api) | the `GitPlumbing` port (`detect_default_remote_name`, `worktree_path_for_branch`, `checked_out_branch_name`, `run_remote_git`, `count_divergence`), passed in by the caller and implemented by `tddy-git`'s `GitCli`; `local_branch_name_for_remote` |
| `tddy-github` | the PR REST client, `tddy_github::pr_api` (`GithubPrApi`, `GithubPrInsightApi`, `RealGithubPrApi`, `PrState`, `owner_repo_from_remote_url`) |
| `tddy-github-inbox` (api) | the `GithubInboxReads` port and the inbox's value types, taken as `dyn GithubInboxReads` |
| `tddy-workflow` | `pr_docs`, the per-PR document paths and checks, re-exported at `docs` |
| `tddy-service-interface` | the generated `work_queue` proto types |
| `tddy-work-queue-rules` | the decisions over a queue's values (see below) |

`api/` depends on `tddy-rpc` (`Request`, `Response`, `Status`) and `tddy-service-interface`; `rules/`
depends on `tddy-changeset-format` and `tddy-workflow`.

External: `log`, `async-trait`, `uuid` (a journalled operation's id). Dev-only: `tempfile`, `rstest`.

**It must never depend on `tddy-workflow-recipes`.** That crate's acceptance suites still exercise
this one (a dev-dependency), and `recipe_catalogue_acceptance::the_recipes_crate_holds_no_stack_module`
asserts the recipes crate holds no stack module of its own.

**It must never depend on `tddy-session-lifecycle`.** The lifecycle crate names
`WorkQueueHandler` from this crate's interface so that it can reach the PR-stack family without depending on the crate
that implements it (`tddy-daemon-rpc`); a dependency back would be a cycle.
`packages/tddy-daemon-rpc/tests/rpc_handlers_shape.rs` asserts it:

| Test | Asserts |
|---|---|
| `the_pr_stack_handler_trait_is_defined_by_the_pr_stack_crate` | `pub trait WorkQueueHandler` is declared in this crate's `api/` and not in `tddy-session-lifecycle`'s sources |
| `the_work_queue_service_adapter_is_declared_beside_its_handler` | `WorkQueueServiceImpl` is declared in `tddy-daemon-rpc` and nowhere in this crate |
| `the_pr_stack_crate_depends_on_neither_the_lifecycle_crate_nor_the_recipes` | the `[dependencies]` table names neither `tddy-session-lifecycle` nor `tddy-workflow-recipes` |

## Modules

Every top-level module is `pub`; `lib.rs` declares them and re-exports the interface as `api`.
The modules named below without a path under `rules/src/` are in `src/`. In `rules/src/`: `lineage`
(the planned and dependency edges), `waves`, `schedule`, `groups`, `group_session`, `group_stack_sync`
(over `StackOnGithub` / `PullOnStack`, so it names no GitHub type), `internal_status`, `item_links`,
`item_files`, `item_annotations`, `node_views` (`NodeView`, `ChildPhase`, `PrLiveStatus`,
`effective_base_ref`), `line_branches` (`ItemBranch`, `item_branches`), `numbering`
(`assign_missing_display_order`, `next_display_order`, `next_free_node_id`), `pull_numbers`
(`pr_number_from_status_url`, `pull_number_for_node`) and `op_journal`.

### `item_ops/` — the stack operations

Every writer of an orchestrator's stack and the git/GitHub syncs around it. Each reads through
`read_session_stack` and writes through `update_stack_atomic`, both of which resolve the session's
project stack record. The concern modules are
private; `item_ops/mod.rs` re-exports every public item, so `tddy_work_queue::item_ops::*` is the one
path callers name. `mod.rs` also holds the shared private helpers — `read_stack`,
`append_node_atomic`, `validate_parents`, `reject_if_cyclic`, `message_prefix` — and the test
fixtures the concern modules' tests share.

| Module | Owns |
|---|---|
| `order.rs` | display order: `move_work_item` |
| `nodes.rs` | `add_work_item`, `update_work_item`, `delete_work_item`, `set_work_item_parents`, with `AddWorkItemInput`, `UpdateWorkItemInput`, `DeletedNode` |
| `repoint.rs` | `repoint_work_item`; `realign_node_to_effective_base` (`pub(super)`) — the rebase / force-push / PR re-target that `set_work_item_parents` shares with a repoint |
| `adopt.rs` | `adopt_pr_as_stack_node`, `adopt_pr_as_work_item`, `sync_node_to_github_pr`, `AdoptedPrFacts`. An adopted draft PR records `pr_status.phase = "open"` |
| `rules/src/groups.rs` | work item groups (`#pr-groups` 1/5): `create_group`, `make_group`, `add_member`, `remove_member`, `move_member`, `members_in_order`, `member_for_pull` (reuse-or-adopt lookup) and `forget_item` (what delete calls), with `MemberPlacement` and the refusals in `GroupError`. The invariants: an item is a member of at most one group, a group is never a member and owns no PR or branch, a member id appears once across the group |
| `pull_base.rs` | `pull_base_into_node_branch`, `BaseSyncStrategy`, `PullBaseReport` |
| `rules/src/item_files.rs` | a work item's files, as queue data: `record_attached_file` (duplicate basenames refused, at most `MAX_FILES_PER_ITEM`), `record_detached_file`, `files_of`, with `WorkItemFileError` — the pure list ops the attach/detach RPC and tools record through; the bytes live in `tddy_changeset::session_work_queue_files` |

`AddWorkItemInput::child_recipe` is accepted and not stored: `WorkItem` has no field to carry it.

### `docs` — per-PR documents (`tddy_workflow::pr_docs`)

The stack-plan basename (`PR_STACK_PLAN_MD_BASENAME`), the document basenames (`NODE_PRD_BASENAME`,
`NODE_CHANGESET_BASENAME`) and the path convention (`node_doc_paths` →
`<artifacts root>/prs/<node_id>/{PRD.md,changeset.md}`). Paths are derived from `node_id`, not
recorded on `WorkItem`.

### `assess.rs` — the orchestrator's read model

`assemble_views` reads the stack DAG, the child sessions' states and the GitHub PR states into one
`NodeView` per node (`ChildPhase`, `PrLiveStatus`, in `node_views`); `effective_base_ref` resolves a node's base as its
nearest unmerged ancestor's branch, else the default branch. The recipe-era decision loop
(`decide_next_action`, `OrchestratorAction`, `AssessTask`) was deleted in `#workqueue` 14/14: the land
and propagate engines and the daemon's schedule runner act instead.

### `git_ops.rs` — git helpers for stack syncs

`rebase_onto`, `rebase_branch_onto_ref`, `merge_ref_into_worktree`, `merge_base`, `fetch_ref`
(through the bounded remote-git runner: batch-mode ssh, killed at the
`git.network_timeout_secs` bound),
`force_push_with_lease`, `push_branch`, `commit_all_tracked`, `worktree_is_clean`,
`local_branch_exists`, `head_sha`, `ref_sha`, and `SyncOutcome`. Errors are
`WorkflowError`. `build_integration_ref` is an unimplemented placeholder kept
`pub(crate)`, so it is not part of the public API.

### `pr_insight.rs` — PR-inspection reads

Read-side shaping behind the `work_pr_read`, `work_pr_comments` and `work_pr_search` tools: `read_pr`,
`read_pr_comments`, `search_repository_prs` and their view types. Every function takes
`&dyn GithubPrInsightApi`, so each shape the agent sees is testable against a fake; the tool bodies
in `tddy-tools` only resolve environment and serialize. `pr_number_from_status_url` parses a pull
number out of a node's `pr_status.url` — the one identity a node's PR has — and
`pull_number_for_node` (both in `pull_numbers`) applies it to a stack node.

### `lineage.rs` — line edges and dependency edges *(added 2026-11-23)*

`line_edges_through_inbox` / `queue_graph` read each item's open PR base through `GithubInbox` and resolve it
with `line_endpoint_of_base` (`LineEndpoint::{Item, Trunk, External}`); `planned_line_parent` /
`planned_line_edges` give the planned base when no PR is readable. `set_dependencies` replaces an item's
`needs` (refusing unknown items, cycles, and — since `#pr-groups` 1/5 — a group as the item or as a need,
`LineageError::Group`: the members are the units), `dependencies_of` flattens them to sorted
`DependencyEdge`s, `detect_cycle` returns the closing path. Line edges are never stored.

### `waves.rs` — waves, the derived line and readiness *(added 2026-11-23)*

Pure over the queue's items (in order) and its dependency edges: `waves` (cycle → `LineageError::Cycle` via
`detect_cycle`), `derive_line`, `transitive_dependents`, `readiness` (binding needs minus the `done` items),
`line_check`, and `queue_waves`, which derives them in one pass for the RPC, the tool and the status.
`merged_items` names the items the stored record says have landed; the status stream adds the inbox's live
merged PRs before calling `queue_waves`. Since `#pr-groups` 1/5 the waves are derived over `wave_items`
(groups left out — a group has no needs and owns no PR), and `group_waves` reports each group's wave as the
highest wave among its members, 0 for a group with none.

### `group_rollup.rs` — a group's rolled-up status *(added 2026-12-03, `#pr-groups` 1/5)*

Derived from the members on every read, never stored: `rollup(&[MemberFacts]) -> GroupRollup` folds each
member's phase (`MemberPhase`, from the live PR state, else the recorded `pr_status`, else planned), derived
internal status and check counts into the group's phase, counts, summed checks and the `MemberAttention`
list (`conflicts`, `needs-repoint`, `blocked`, `checks-failed` — one entry per member and reason, in member
then reason order). `member_facts` reads a member from the status view's `WorkItemStatus`; `rollup_view`
puts the roll-up on the wire as `GroupRollupView`. `inbox_reads::work_queue_status_view` attaches it to each
group's row, so the status stream and `work_queue_status` carry it without a second read.

### `commit_flow.rs` — own commits, inbox and outbox *(added 2026-11-23)*

`CommitFlow` reads one clone (the queue owner's worktree) after `fetch` (remote-tracking refs only,
through the bounded remote-git runner so a silent remote fails at the bound instead of hanging):
`own_commits`, `inbox` (one `git log` range per line ancestor plus the base; first-seen attribution,
nearest ancestor first; `merge-tree --write-tree --merge-base=<c>^` per commit for the prediction),
`outbox` (successors' inbox entries sourced from the item) and `counts`. The inbox cache holds one entry
per item, keyed by the remote tips of its whole chain, and replaces it when they move. `shared_for` keeps
one `CommitFlow` per clone so the cache outlives a request; `item_branches` joins the queue with n9's line
edges.

### `chain_health.rs`, `chain_health_reads.rs` — leaks and line state *(added 2026-11-23)*

`chain_health` is pure: `leaks(own, ancestors_nearest_first)` matches a commit by SHA or by author, author
date and subject, naming the nearest ancestor; `line_state(behind, mergeable)` gives `Linear`, `Behind`,
`Conflicting` or `Unknown`. `chain_health_reads::queue_chain_health` supplies the inputs: PR commits and
`mergeable` through the inbox for the item and each live line ancestor, and the behind count from remote tips
with `tddy_git::count_divergence` in the owner's clone (fetched first). A merged or planned parent, or no
checkout, reads `Unknown`. The status stream and the `work_queue_status` tool overlay the result on
`WorkItemStatus.{leaks, line}`.

### `schedule.rs` — armed schedules and their conditions *(added 2026-11-23)*

Pure over a `ScheduleSnapshot` of the item's facts: `evaluate` gives a `ScheduleView` of conditions
(`Met`/`Waiting`/`Blocked`, with detail), the worst-condition status and `held_up_on`; `arm`, `disarm` and
`arm_wave` edit `WorkQueue.schedules` (one per item; arming replaces). `arm` refuses a group
(`ScheduleError::Group`, naming its members — a group carries no schedule of its own), and `arm_group`
(`#pr-groups` 1/5) arms a merge on each open member in group order, refusing a propagation the same way.
`check_verdict` and `review_verdict`
fold check runs and reviews into verdicts. The daemon (`tddy-daemon-rpc` `work_queue/schedules/`) gathers
the snapshot — line parent (`lineage`), inbox predictions (`commit_flow`), checks and reviews through the
GitHub inbox, worktree sync state — and the status stream re-evaluates every schedule on each update.

### `engine.rs`, `op_journal.rs` — land and propagate *(added 2026-11-23)*

`engine::propagate` and `engine::land` behind two ports: `QueueGit` (fetch, local-branch state, inbox
count, predicted conflicts, tip, rebase onto, push with lease) and `QueueGithub` (merge, retarget).
`propagate` refuses (`EngineRefusal::LocalBranch { state, actions }`) unless the branch is `InSync` —
`force` never overrides that — then pre-flights the base's checks and, unless `force`, predicted
conflicts (`Preflight`), rebases, pushes with lease and retargets. `land` walks `LandItem`s in line
order: an item `held_up_on` a condition stops the run, else its PR merges and each successor is
propagated before the next item; the `LandReport` lists what landed, what propagated and where it
stopped. A met schedule is fired by `tddy-daemon-rpc`'s `work_queue/schedule_runner.rs`. `op_journal` holds only the types
(`WorkQueueOpJournal`, `MergePhase`) the daemon writes beside a queue during a land;
`execute_stack_merge` / `execute_stack_repoint` and `recover_in_flight_stack_op` were deleted.

### `api/engine.rs`, `port.rs` — the engine port

`WorkQueueEngine` is everything the work queue does with a store, git, GitHub or the inbox, as four
traits: `QueueItems`, `QueueBranches`, `QueueReads` and `QueueLanding`. The values they take and
answer are in `api/` (`items`, `landing`, `commit_flow`, `chain_health`, `pull_requests`). The
caller hands in git, the plumbing, the inbox and the GitHub client, which are resolved per call.
`port::LocalWorkQueueEngine` implements it over this crate's functions; `tddy-daemon` injects it
with `RpcHandlers::attach_work_queue_engine`, so `tddy-daemon-rpc` does not depend on this crate.

### `api/rpc.rs` — the PR-stack RPC family's handler contract

| Item | What it is |
|---|---|
| `WORK_QUEUE_SERVICE` | the coordinate, `"work_queue.WorkQueueService"` |
| `WorkQueueHandler` | one method per RPC of the family, answered by the host process |
| `ChannelStream`, `WorkQueueStatusStream`, `WorkQueueWatchStream` | the server streams it answers |

The daemon's implementation is `tddy_daemon_rpc::WorkQueueRpcHandler`, and the adapter over it
(`WorkQueueServiceImpl`, `build_pr_stack_entry`) is the daemon crate's too
([tddy-daemon-rpc](../../tddy-daemon-rpc/docs/architecture.md)). `tddy-session-lifecycle` names the
trait for session start's stack-base and stack-link paths.

### `state_sync/`, `rules/item_signals.rs` — the queue's own state *(added 2027-01-01, `#queue-truth` 1/12)*

`tddy-work-queue-rules::item_signals` decides, without a store, how a batch of `SignalWrite`s changes an
item (`apply_signal_writes`: validate the whole batch, diff per key, append one `QueueChange` per change
at `revision + 1`, keep the newest `MAX_RECENT_QUEUE_CHANGES`), which tones wake the owner
(`wakes_the_owner`) and how a `SessionLifecycle` reads as the `session.lifecycle` signal
(`lifecycle_signal`). `state_sync::StoreStateSync` runs it inside `SessionWorkQueues::update` and announces
each change through a `QueueActivitySink` after the write; `QueueLifecycleSync` resolves a session's item
through a `SessionItemResolver` and writes its lifecycle through the door as `session-lifecycle`. The
ports (`QueueStateSync`, `QueueActivitySink`, `SessionItemResolver`, `SessionLifecycleRecorder`) are in
`api/state_sync.rs`; the bus adapter that fills them is `tddy-session-lifecycle`'s `queue_state_sync`,
composed per OS user by `tddy-daemon`. The crate takes no dependency on the notification bus.

### `state_sync/` across hosts *(added 2027-01-02, `#queue-truth` 4/12)*

A write for a queue another daemon holds is routed, kept and delivered here; the call itself is the
daemon's (`tddy-daemon-rpc`'s `exec_tool/queue_sync.rs`). The library keeps no timers.

| Item | Owns |
|---|---|
| `RoutedStateSync` (`route.rs`) | `apply(RoutedItemRef, writes, source)`: empty writes change nothing; a queue held here goes to the local `QueueStateSync`; any other is taken a sequence under one lock and put in the `SyncOutbox`, and the daemon's `work_waiting()` is told. `deliver_pending` makes one pass over the outbox through the `QueueHostRoute` port, acknowledges what the host took and feeds each host's outcome to `RouteHealth`, announcing through the `RouteAnnouncer` port (`announce_waiting` names the items a failing route holds) |
| `SyncOutbox` (`outbox.rs`, `outbox_format.rs`) | the durable outbox: the latest write per (queue host, queue owner, item, key), a persisted monotonic `next_sequence`, `pending()` and `acknowledge(origin, sequence)`; an empty batch is dropped and a corrupt file is an error, never an empty outbox. The file's record (`QueueSyncOutboxRecord`, JSON) is `tddy-changeset-format`'s, read and written through the `Fs` port |
| `RemoteSignalsService` (`service.rs`) | the queue host's side: applies a `RemoteItemSignals` through the local door once per (origin, sequence) — a set of the last 4096 per origin, not a high-water mark, since batches of different items may arrive out of order; a duplicate answers no changes |
| `SessionKeyedDoor` (`session_keyed.rs`) | resolves the item id `session:<session id>` to the node whose `session_id` that is in the owner's queue (`NoQueue` for no queue, `Refused` for no linked node); any other item id passes through |
| `RoutedLifecycleSync` (`routed_lifecycle.rs`) | a `SessionLifecycleRecorder` that asks a `RoutedItemResolver` where a session's item and queue are and writes the lifecycle signal through the routed door |

`tddy-work-queue-rules::sync_retry` decides without a clock of its own: `retry_delay(attempt)` (1 s,
doubling to 60 s) and `RouteHealth` (`failed(now)` announces `NowFailing` once after the 120 s
`FAILURE_WINDOW`, `delivered()` announces `Recovered` once, and only if the failure was announced).
`rules::sync_wire` re-exports the call and its codec from `tddy-changeset-format` and converts a
`SignalWrite` to the call's form and back. The ports are in `api/state_sync.rs`: `QueueHostRoute` (one
delivery, `RouteError`), `QueueHostRoutes` (the route for an OS user), `RemoteSignalsApplier` (the host's
side, per OS user), `RoutedItemResolver`, `RouteAnnouncer`.

### `state_sync/pr_source.rs`, `rules/pr_changes.rs` — a PR's state on its item *(added 2027-01-02, `#queue-truth` 7/12)*

`QueuePrSync` follows the PRs the queue's items carry. It reads a PR through the `PrSnapshots` port (one
`PrSnapshot`: state, head, checks, review decision, mergeability), turns it into the item's `pr.*` signal
writes with `rules::pr_changes::pr_signals`, and applies them through a `QueueStateSync` door as source
`github-pr`; a merged PR also sets `pr_status.phase = "merged"`. It is told of a queue edit through the
`QueuePrAssignments::reconcile(owner, &WorkQueue)` port — which starts the PRs an item newly carries, stops
the ones it dropped and clears their signals — and of a PR's change through `on_pr_changed`, which ignores a PR
no item carries. `QueuePrSyncs::for_user` hands the daemon's assignment hooks the sync of a queue's OS user.
The daemon composes it (`tddy-daemon`'s `queue_pr`: one sync per OS user, one inbox subscription per repository
that has an assigned PR, each event handled as it arrives, a burst together) and `tddy-session-lifecycle`'s
`svc_queue_pr_wiring` supplies the snapshots over the host's GitHub inbox. After each PR change it writes,
`QueuePrSync` asks a `HoldsRefresh` (`with_holds_refresh`) to re-evaluate the queue's readiness holds, and
`ReadinessHoldsSync` counts the items whose `pr.checks` reads running as the CI-slot hold's running checks.

### `state_sync/target.rs`, `rules/target_staleness.rs` — item state from a Coder target *(added 2027-01-01, `#queue-truth` 5/12)*

`TargetStateReconciler` is one followed target session's pass: it reads the session's item-state file and
the hook log's size through a `TargetFiles` port (one bounded command each), takes the bytes the follower has
delivered from a `FollowerProgress` port, and writes through a `QueueStateSync` door as `target-state`.
`rules::target_staleness::FeedWatch` decides when the feed counts as stalled — the follower more than 60 s
behind the log, or reads failing for more than 2 minutes — and tells a stall and its end once each; the
reconciler shows it as the `session.events` signal, in a batch of its own so a state file the door refuses
cannot hide a stall, and hands the change to a `FeedAnnouncer`. It remembers what it last applied and writes
only a change, because for a queue on another daemon every write is a batch in the outbox; `RoutedItemDoor`
adapts the routing door to the one item. The file's format and parser are
`tddy-changeset-format`'s `target_item_state`. The daemon side — the port implementations over the remote
shell and the hook-log follower, and the per-session monitors — is `tddy-session-lifecycle`'s
`queue_state_sync`.

### `rules/readiness_holds.rs`, `state_sync/limits.rs` — readiness holds *(added 2027-01-02, `#queue-truth` 6/12)*

`evaluate_readiness(queue, facts, now)` is the pure rule: per item, `NeedsUnmet`, `Ready` or `Held(holds)`.
An unmet need (a direct `needs` not merged) wins over any hold; an item merged, with checks running or with
a running session is `Ready` and counts in the usage instead; the rest are held in the order CI slots, lane
cap, disk floor, host shutdown. `HoldFacts` is what lies outside the queue — the items with running checks,
the host each item would start on, and each host's free disk and shutdown time — and `hold_signals` turns
the holds into the four `limits.*` keys (set or cleared, tone info). `hold_texts` reads them back from an
item for the views, so waves, status and the tool need no facts. `QueueLimits` lives on the queue
(`tddy-changeset-format`); `set_limits` replaces the set, leaving `None` when it is all default.

`state_sync::ReadinessHoldsSync::refresh(queue)` reads the queue, asks a `HoldFactsSource` for the facts,
evaluates, and writes each item's signals through the state door as source `readiness-holds`; the door
writes nothing for an unchanged hold. `HoldsRefreshedAfterLifecycle` wraps a lifecycle recorder so that a
recorded lifecycle also refreshes its queue, through the `HoldsRefresh` port. The daemon fills the
facts from the host roster and calls the refresh on events (lifecycle, roster update, limits edit) —
`tddy-daemon`'s `runtime/queue_sync/holds.rs`.

### `rules/item_signals.rs` — a usage-limited session *(added 2027-01-02, `#queue-truth` 8/12)*

`SessionLifecycle::UsageLimited { resets_at, resets_at_unix_ms }` reads as `session.lifecycle` *stopped by a usage
limit — resets HH:MM* in `danger`. `lifecycle_signals` is what a recorder writes for a lifecycle: `lifecycle_signal`
and the `usage_limit.resets_at` signal — the instant as decimal epoch milliseconds in `info` while the lifecycle is a
usage limit that named one, a clear under every other — so `QueueLifecycleSync` and `RoutedLifecycleSync` write both in
one batch and a clear of an absent signal changes nothing. How a notification becomes the lifecycle, and where the
reset instant is worked out, is `tddy-session-lifecycle`'s `lifecycle_of` and `tddy-session-activity-rules`'s
`usage_limit`.

### `rules/worktree_state.rs`, `state_sync/worktree_source.rs` — an item's worktree *(added 2027-01-02, `#queue-truth` 10/12)*

`worktree_state::cleanup_state` reads a `WorktreeObservation` (exists, session running, dirty, unpushed commits) as one
`WorktreeCleanup` by precedence removed → in use → dirty → unpushed → clean and pushed; `cleanable` is true only for
clean and pushed. `worktree_signal` is the `worktree.state` signal (`binary_size` · state; a removed worktree shows no
size; warning tone for dirty and unpushed).

`QueueWorktreeSync::refresh(item, session)` reads the session's `WorktreeFacts` through the `WorktreeFactsSource` port,
sets `WorkItem.worktree` (`ItemWorktree`, in `tddy-changeset-format`'s `item_worktree.rs`) when anything but its
measurement time moved, then writes the signal through the door. Unchanged facts write nothing. The daemon fills the
port and calls `refresh` on events: `WorktreeRefreshedAfterLifecycle` wraps a lifecycle recorder and, when a session
starts living or ends (its `AliveSessions` set changes), asks the `WorktreeRefresh` port — the daemon's, which reads in
the background — so a session's turns in between read nothing. The daemon side is `tddy-daemon`'s
`runtime/queue_sync/worktrees.rs`: the facts source (the session changeset's worktree, its size by a directory walk, its
loss by `read_local_worktree_loss`; Coder-target sessions return none), the `WorktreeChanges` listener the worktree
service announces removes, cleans and restores to, and the once-at-start sweep of the stored queues.

### `internal_status.rs`, `op_journal.rs`

`internal_status`: `derive_internal_status` / `reconcile_internal_status` — a node's action-needed
signal, which the daemon's `work_queue_status` writes back. `op_journal`: `WorkQueueOpJournal` and
`MergePhase`.

## Tests

The crate's unit tests live beside the code (`item_ops/{nodes,adopt}.rs`, `docs.rs`, `assess.rs`,
`git_ops.rs`, `pr_insight.rs`); the suites of the decisions live in `rules/tests/`; the larger modules keep theirs in a `tests.rs` child (`git_ops/tests.rs`, `item_ops/nodes/tests.rs`, `assess/tests.rs`), sharing fixtures from `item_ops/mod.rs`'s test module.
Acceptance suites that exercise these operations still live in `tddy-workflow-recipes/tests/`, naming
`tddy_work_queue` directly.

## GitHub credential

Every function here that reaches GitHub takes its `GithubPrApi` from the caller; the daemon builds it
with the project account's token. Nothing here reads a token from the environment.
