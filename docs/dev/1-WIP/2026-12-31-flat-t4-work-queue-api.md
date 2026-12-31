# flat-t4 n72: the work queue's RPC contract as an api, its rules as a library (#flat-t4 72)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- First of two PRs. The second is n72b, `feature/flat-t4/work-queue-engine-port`, which cuts P152.
- `tddy-work-queue` gets an `api/` with the handler contract of `work_queue.WorkQueueService`. `tddy-agent-launch` and
  `tddy-session-lifecycle` then name only that api.
- What the work queue decides without git, GitHub or a store moves to a library part, `tddy-work-queue/rules`.
- `WorkQueueServiceImpl`, which only forwards to the handler, moves to `tddy-daemon-rpc`, where the handler is.
- After this PR `tddy-daemon-rpc` still names `tddy-work-queue`, but only for calls that do work. Those are n72b's.
- No behaviour changes. Everything moves verbatim but for paths, except the two input values of step 2.4.

## Rows cut

| Row | From | To |
|---|---|---|
| P35 | `tddy-agent-launch` | `tddy-work-queue` |
| P314 | `tddy-session-lifecycle` | `tddy-work-queue` |

P152 (`tddy-daemon-rpc` -> `tddy-work-queue`) is n72b's. With it, all three rows of node n72 have a planned PR.

## Boundaries

- Classes touched: `tddy-work-queue`, `tddy-agent-launch`, `tddy-session-lifecycle`, `tddy-daemon-rpc` (deep modules);
  `tddy-daemon` (wiring); `tddy-work-queue/whole/wiring-tests` and `tddy-tool-engine/whole/wiring-tests` (tests-only
  wiring). New: `//packages/tddy-work-queue/api:api` (interface) and `tddy-work-queue/rules` (library). No class changes.
- New edges:
  - `//packages/tddy-work-queue/api:api` -> `//packages/tddy-rpc`, `//packages/tddy-service-interface`;
  - `//packages/tddy-work-queue/rules:tddy-work-queue-rules` -> `//packages/tddy-changeset/format:tddy-changeset-format`
    (library), `//packages/tddy-workflow` (contract);
  - `tddy-work-queue`, `tddy-agent-launch`, `tddy-session-lifecycle`, `tddy-daemon-rpc` -> the new api;
  - `tddy-work-queue`, `tddy-daemon-rpc` and the two wiring-test parts -> the new library;
  - `tddy-daemon-rpc` -> `tddy-changeset-format` (today a test dependency), `//packages/tddy-service-interface`.
- This change adds no edge from a deep module to the implementation of another, and it adds no allowlist row. No external
  crate is new.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`; every proto; the engine, the git operations, the item
  operations and the inbox reads.
- Size (`lines.py`, production / tests):

| Package | Now | After, about |
|---|---|---|
| `tddy-work-queue` | 5,487 / 5,282 | 2,930 / 3,300 |
| `tddy-work-queue:api` | - | 220 / 0 |
| `tddy-work-queue/rules` | - | 2,080 / 1,960 |
| `tddy-daemon-rpc` | 25,668 / 40,200 (over the limit) | 25,980 / 40,210 |
| `tddy-session-lifecycle` | 20,087 / 44,916 (over the limit) | 20,085 / 44,916 |
| `tddy-agent-launch` | 36,145 / 20,991 (over the limit) | unchanged |
| `tddy-daemon` | 6,883 / 18,029 (over the limit) | unchanged |

  `tddy-daemon-rpc` grows by the service adapter: 287 lines of one-line forwards. See Decisions.

## Placement

**Streak:** `#flat-t4`, node 72, slice 1
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/work-queue-api`
**Why standalone:** what it needs (n59, #1602) is on `master`.

## Dependencies

Landing order: **#1629, then this PR, then n72b.**

It needs no surface of #1629. It is implemented after #1629 because both edit the import lines of the same files, and this
plan is written on top of #1629's design (`WorkQueueGithubClients` as the only way to GitHub, the scripted inbox).

| PR | Shared files |
|---|---|
| #1629 (n41, draft; planned edits) | `tddy-daemon-rpc/src/`: `families.rs`, `exec_tool/work_item_git_tools/git_work.rs`, `exec_tool/work_queue_tools/{group_ops,tests}.rs`, `work_queue/{schedule_watch,stack_follow,status_stream,lineage,land}.rs`, `work_queue/schedules/{evaluate,facts}.rs`; `tddy-session-lifecycle/src/test_util.rs`; manifests of the three callers |
| #1620 (n52, draft; planned edits) | `families.rs`; manifests of the three callers; root `BUILD.bazel`, `Cargo.lock` |
| #1625 (n48, ready) | manifests of `tddy-session-lifecycle` and `tddy-daemon-rpc`; root `BUILD.bazel`, `Cargo.lock`. It also edits `tddy-workqueue-web`, which this PR does not |
| #1628 (n33, draft; planned edits) | manifests of the three callers; `tddy-session-lifecycle/src/lib.rs` (another `pub use`); `crates.json`, `Cargo.lock` |
| #1632 (n42, draft; planned edits) | manifests of `tddy-daemon-rpc`; root `BUILD.bazel`, `Cargo.lock` |
| #1631 (n54b, draft; planned edits) | `Cargo.lock` only |

No open PR and no recently pushed branch moves one of the three edges or changes the work queue itself.

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes `P35.json` and `P314.json`, so `guard_test` fails on exactly those two edges until
`/green` cuts them. No stub code. Do not merge before `/green`.

## Green wave

**Wave:** 1, after #1629 has landed.
**Greenable independently:** yes.
**Blocks:** n72b.

## Plan

Order: 1, 2, 3, 4, 5. Step 2 compiles without step 1.

### 1. `tddy-work-queue/api` (new)

`BUILD.bazel` (`tddy_rust_api(crate_name = "tddy_work_queue", ..)`, crates `futures-util` and `tokio`, proc macro
`async-trait`), `lib.rs`, `mod.rs` with `pub mod rpc;`, and `rpc.rs`: `tddy-work-queue/src/rpc.rs` as it is, without
`mod service` and its unit test. The parent gets `has_api = True` and `pub use tddy_work_queue_api::api;`.

```rust
pub const WORK_QUEUE_SERVICE: &str = "work_queue.WorkQueueService";

pub struct ChannelStream<T> { rx: tokio::sync::mpsc::UnboundedReceiver<Result<T, Status>> }
impl<T> From<tokio::sync::mpsc::UnboundedReceiver<Result<T, Status>>> for ChannelStream<T>;
impl<T> futures_util::Stream for ChannelStream<T>;
impl<T> std::fmt::Debug for ChannelStream<T>;
pub type WorkQueueStatusStream = ChannelStream<WorkQueueStatusView>;
pub type WorkQueueWatchStream = ChannelStream<WorkQueueSnapshot>;

#[async_trait]
pub trait WorkQueueHandler: Send + Sync { /* every method as today */ }
```

- Each method is `async fn <rpc>(&self, request: Request<<Rpc>Request>) -> Result<Response<..>, Status>`, one per RPC of
  the family: `add_work_item`, `get_pr_status`, `query_branch`, `resolve_work_item_base`, `link_work_item`,
  `repoint_work_item`, `reorder_work_item`, `pull_base_into_branch`, `list_project_work_queues`, `get_work_queue`,
  `assign_work_item_pr`, `unassign_work_item_pr`, `link_work_item_session`, `unlink_work_item_session`,
  `set_work_item_labels`, `set_work_item_badge`, `clear_work_item_badge`, `set_work_item_status`, `attach_work_item_file`,
  `detach_work_item_file`, `set_work_queue_dependencies`, `get_work_queue_graph`, `get_work_queue_waves`,
  `get_work_item_inbox`, `get_work_item_outbox`, `get_work_queue_commit_counts`, `schedule_work_item`,
  `schedule_work_queue_wave`, `unschedule_work_item`, `list_work_queue_schedules`, `propagate_work_item`,
  `land_work_queue`, `stream_work_queue_status`, `watch_work_queue`.
- Those that have a default body today (`Err(Status::unimplemented(..))`) keep it, word for word.

### 2. `tddy-work-queue/rules` (new, package `tddy-work-queue-rules`)

`BUILD.bazel`, `Cargo.toml`, `README.md`, `src/`, `tests/`; a member in the root `Cargo.toml`, two lines in the root
`BUILD.bazel`, a `library` row in `crates.json`. It names the queue's values through `tddy_changeset_format::changeset`.

**2.1 Whole files, moved**

| From `tddy-work-queue/src/` | To `rules/src/` | Public items |
|---|---|---|
| `waves.rs` | `waves.rs` | `LineCheck`, `QueueWaves`, `waves`, `queue_waves`, `wave_items`, `group_waves`, `merged_items`, `derive_line`, `transitive_dependents`, `readiness`, `line_check` |
| `schedule.rs` | `schedule.rs` | `ConditionState`, `Condition`, `ScheduleView`, `ChecksVerdict`, `ReviewVerdict`, `WorktreeVerdict`, `ScheduleSnapshot`, `ScheduleError`, `RunOutcome`, `evaluate`, `schedule_wave`, `arm`, `disarm`, `arm_wave`, `arm_group`, `checks_verdict`, `review_verdict`, `iso8601_utc` |
| `group_session.rs` | `group_session.rs` | `BriefMember`, `first_unmerged_member`, `brief_members`, `group_session_brief` |
| `internal_status.rs` | `internal_status.rs` | `ExplicitStatus`, `StatusRequest`, `NoSuchItem`, `derive_internal_status`, `reconcile_internal_status`, `parse_status_request`, `apply_status_request`, `set_item_status` |
| `op_journal.rs` | `op_journal.rs` | `MergePhase`, `WorkQueueOpJournal` |
| `item_ops/groups.rs` | `groups.rs` | `GroupError`, `MemberPlacement`, `create_group`, `make_group`, `add_member`, `remove_member`, `move_member`, `members_in_order`, `member_for_pull`, `forget_item` |
| `item_ops/item_annotations.rs` | `item_annotations.rs` | the four `MAX_*` limits, `AnnotationError`, `set_labels`, `set_badge`, `clear_badge`, `labels_of`, `badges_of` |
| `item_ops/item_links.rs` | `item_links.rs` | `ItemLinkError`, `assign_pr`, `unassign_pr`, `link_session`, `unlink_session`, `assigned_pr_of`, `linked_sessions_of` |
| `item_ops/item_files.rs` | `item_files.rs` | `MAX_FILES_PER_ITEM`, `WorkItemFileError`, `record_attached_file`, `record_detached_file`, `files_of` |

Their `pub use` of changeset values (`Schedule`, `ScheduleKind`, `GroupStack`, `BadgeTone`, `WorkItemBadge`, `AssignedPr`,
`LinkedSession`) is not carried over: users name `tddy_changeset_format::changeset`.

**2.2 The pure part of a file; the rest stays**

| From | To | Moves | Stays |
|---|---|---|---|
| `lineage.rs` | `lineage.rs` | `DependencyEdge`, `LineEndpoint`, `QueueGraph`, `LineageError`, `line_endpoint_of_base`, `planned_line_parent`, `planned_line_edges`, `set_dependencies`, `dependencies_of`, `detect_cycle` | `line_edges_through_inbox`, `queue_graph` |
| `assess.rs` | `node_views.rs` | `ChildPhase`, `PrLiveStatus`, `NodeView`, `effective_base_ref` | `assemble_views`, `assemble_views_with` |
| `commit_flow.rs` | `line_branches.rs` | `ItemBranch`, `item_branches` | `CommitFlow`, its answers, `shared_for` |
| `item_ops/order.rs`, `item_ops/mod.rs` | `numbering.rs` | `assign_missing_display_order`, `next_display_order`, `next_free_node_id` (the last two become `pub`) | `move_work_item` |
| `pr_insight.rs` | `pull_numbers.rs` | `pr_number_from_status_url(Option<&GithubPrStatus>) -> Option<u64>`, `pull_number_for_node(&WorkQueue, &str) -> Result<u64, String>` | the three GitHub reads |

**2.3** `lineage::trunk_branch_of(&str) -> &str` has users only in `tddy-daemon-rpc`, and calls `tddy-git/api`, which a
library may not. It moves to `tddy-daemon-rpc/src/work_queue/lineage.rs` as `pub(crate)`.

**2.4** `item_ops/group_stack_sync.rs` moves whole: `StackChange`, `stack_change`, `apply_stack_change`,
`stack_sync_badge_text`, `followed_stacks`. It reads three fields of `tddy-github/api` values, which a library may not
name, so it gets two values of its own:

```rust
/// A GitHub stack as a group is compared with it, its pull requests bottom first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackOnGithub { pub number: u64, pub pulls: Vec<PullOnStack> }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullOnStack { pub number: u64, pub head_branch: String }

pub fn stack_change(queue: &WorkQueue, group_id: &str, stack_index: usize, github: Option<&StackOnGithub>)
    -> Result<StackChange, GroupError>;
pub fn apply_stack_change(queue: &mut WorkQueue, group_id: &str, stack_index: usize, github: Option<&StackOnGithub>,
    change: &StackChange, item_for_pull: &BTreeMap<u64, String>) -> Result<(), GroupError>;
```

`StackChange.added` becomes `Vec<(usize, PullOnStack)>`. The one caller, `work_queue/stack_follow.rs`, converts the
`GithubStack` it read in one private function; it uses only `number` and `head_branch` of an added pull.

**2.5 Suites that move to `rules/tests/`**, assertions unchanged: `waves_unit`, `schedule_unit`, `schedule_ops_unit`,
`group_rules_unit`, `group_session_unit`, `group_stack_change_unit` (its fixtures build the two new values),
`item_links_unit`, `lifecycle_status_unit`, `lineage_unit`, `pr_stack_internal_status_acceptance`,
`pr_stack_internal_status_table`, `work_item_annotations_unit`, `work_item_files_unit`, `work_item_groups_unit`. With them
go the unit test of `op_journal.rs` and the three `effective_base_ref_*` tests of `assess/tests.rs`.

**2.6 Suites that stay**: `chain_health_unit`, `fs_port`, `group_rollup_unit`, `land_propagate_engine_acceptance`,
`pr_stack_branch_link_acceptance`, `pr_stack_display_order_acceptance`, `pr_stack_pr_adoption_acceptance`,
`pr_stack_pr_insight_acceptance`, `pr_stack_pr_sync_acceptance`, `schedule_runner_acceptance`, `user_session_spawn_guard`.
In `whole/wiring-tests`, four suites change paths: `commit_flow_acceptance` (`ItemBranch`, `LineEndpoint`),
`lineage_through_inbox_acceptance` (`LineEndpoint`), `inbox_reads_acceptance` (`PrLiveStatus`) and
`group_rollup_through_inbox_acceptance` (`groups`).

`tddy-work-queue` uses the library and re-exports nothing of it.

### 3. `tddy-agent-launch` (P35) and `tddy-session-lifecycle` (P314)

| File | Uses | Becomes |
|---|---|---|
| `tddy-agent-launch/src/launch_ports.rs`, `src/work_item_start_files.rs` | `rpc::WorkQueueHandler` | `tddy_work_queue_api::api::rpc::WorkQueueHandler` |
| `tddy-agent-launch/tests/work_item_start_files_acceptance.rs` | `rpc::{WorkQueueHandler, ChannelStream}` | the same api |
| `tddy-session-lifecycle/src/work_queue_rpc.rs` | re-exports `build_pr_stack_entry`, `WorkQueueHandler`, `WorkQueueServiceImpl` | deleted, with the two lines in `src/lib.rs` |
| `tddy-session-lifecycle/src/rpc_families.rs`, `src/test_util.rs`, `src/connection_service/svc_agent_host_ports.rs`, `tests/rpc_families_port_acceptance.rs` | `crate::WorkQueueHandler` | the api |

These are all uses in the two packages, tests included.

### 4. `tddy-daemon-rpc` and `tddy-daemon`

- `src/work_queue/service.rs`, new: `tddy-work-queue/src/rpc/service.rs` as it is, with
  `WorkQueueServiceImpl<H> { host: Arc<H> }`, `new`, and
  `build_pr_stack_entry<S: WorkQueueService + Send + Sync + 'static>(service: S) -> tddy_rpc::ServiceEntry`; plus the unit
  test of `rpc.rs` that compares `WORK_QUEUE_SERVICE` with the generated name. The crate root exports
  `WorkQueueServiceImpl`.
- Its users: `src/families.rs`, `src/work_queue/add_work_item_unit_tests.rs`, `tests/rpc_handlers_acceptance.rs`, and
  `tddy-daemon/src/runtime/tasks.rs`, which names `tddy_daemon_rpc::WorkQueueServiceImpl`. `tddy-daemon` gets no new edge.
- The api instead of the crate: `work_queue/{ports,queue_watch,status_stream}.rs`, `test_util/work_queue_service.rs`,
  `tests/work_queue_watch_rpc_acceptance.rs` (the streams); `work_queue/{branch_reads,item_writes,project_stacks,work_queue_queries}.rs`
  (`WORK_QUEUE_SERVICE`).
- The library instead of the crate, import lines and paths only:
  - `exec_tool/work_item_git_tools/`: `git_work.rs` (`pull_number_for_node`), `git_work/journal.rs`, `git_work/land_ops.rs`
    (lineage, journal, waves), `group_legs/spawn_leg.rs`;
  - `exec_tool/work_queue_tools/`: `group_ops.rs` (groups, `assign_pr`), `group_ops/status_rows.rs` (waves, lineage),
    `group_status.rs`, `item_file_ops.rs`, `ops.rs`, `ops/{annotation_edits,item_edits,lineage_ops,waves_ops}.rs`,
    `queue_legs.rs` (`QueueGraph`, `planned_line_edges`, `dependencies_of`, and `trunk_branch_of` from step 2.3);
  - `work_queue/`: `annotations.rs`, `commit_flow.rs` (`ItemBranch`, `item_branches`, `planned_line_edges`),
    `item_files.rs`, `land.rs`, `land/tests.rs`, `lineage.rs`, `links.rs`, `schedule_watch.rs`,
    `schedules/{evaluate,facts,mod}.rs`, `stack_follow.rs`, `waves.rs`, `work_queue_queries.rs`
    (`assign_missing_display_order`).
- What still names `tddy_work_queue` afterwards is the table of n72b's step 3.
- `tests/rpc_handlers_shape.rs`: `the_pr_stack_handler_trait_is_defined_by_the_pr_stack_crate` scans `api/` of
  `tddy-work-queue`. `the_pr_stack_crate_serves_its_own_rpc_family` states what this PR changes; it becomes a test that
  `WorkQueueServiceImpl` is declared in `tddy-daemon-rpc/src` and nowhere in `tddy-work-queue`.

### 5. Manifests and checks

- `tddy-tool-engine/whole/wiring-tests/tests/work_item_link_access.rs` takes `link_session` from the library and
  `LinkedSession` from `tddy-changeset-format`; that part drops `tddy-work-queue`.
- `BUILD.bazel` of `tddy-agent-launch` and `tddy-session-lifecycle`: the implementation goes, the api comes. An api has no
  Cargo package, so their `Cargo.toml` keeps `tddy-work-queue`. `tddy-work-queue` drops `tddy-rpc`,
  which only its `rpc` module names.
- `bazel/acceptance/`: the moved suites' labels, in the six lists that name them.
- For `/green`: `//tools/flat-dependencies:all`; units and suites of `tddy-work-queue`, `tddy-work-queue/rules` and
  `tddy-agent-launch`; the units of `tddy-session-lifecycle` and `tddy-daemon-rpc`; the suites named above; every test target
  of `tddy-daemon-rpc`, `tddy-daemon` and the wiring-test parts built.

## Decisions

- **Two PRs for the node.** P152 needs a port of about two dozen calls, a new injection and twelve suites moved. With the
  2,000 lines that only move here, a reviewer could not tell a move from a change. The order is this PR, then n72b.
- **A library for the rules, not api items.** An api holds no behaviour. As port methods they would be some sixty more
  calls through a trait, for functions that map a value to a value.
- **The rules go in the first PR.** They cut no row by themselves, but they leave n72b with nothing but calls that do work.
- **What stays out of the library.** `item_ops` reads and writes a store and answers `WorkflowError` (an interface);
  `group_rollup` is pure but reads and writes proto rows, and `tddy-service-interface` is an interface.
- **`group_stack_sync` takes its own two values.** Rejected: a port method, because the follower's unit tests would then
  test a stand-in instead of the rule.
- **`WorkQueueServiceImpl` moves to `tddy-daemon-rpc`.** An api may not hold it, and `RpcHandlers::entries()` builds it and
  cannot fail, so a port would turn a missing injection into a missing family. Rejected: leaving it for n72b, which would
  change `tddy-daemon` twice. Cost: 287 lines in a package over the limit.
- **`rpc_handlers_shape.rs` changes with the structure it pins.** The rule it guards, that the lifecycle crate does not
  define the handler trait, stays.
- **`tddy-session-lifecycle`'s re-exports go, with no replacement.** Every user is named in steps 3 and 4.
- **Contract self-review:** every use of `tddy-work-queue` outside itself, tests included, was listed by grep; each is in
  step 3, 4 or 5 or in n72b. Neither row cascades. The guard result is in the PR.

## TODO

- [x] Create changeset
- [x] Contract commit: delete `P35.json` and `P314.json`
- [ ] `/green`: implement `## Plan`; guard green; scoped builds and tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
