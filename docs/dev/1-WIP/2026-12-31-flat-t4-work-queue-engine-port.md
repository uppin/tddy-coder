# flat-t4 n72b: the work queue's engine behind a port (#flat-t4 72b)

**Type**: Refactor
**Complexity**: 4/5
**Snapshot mode:** full

## Responsibility

- Second of two PRs. The first is n72, `feature/flat-t4/work-queue-api`: the RPC contract as an api, the rules as a library.
- `tddy-work-queue/api` gets the port `WorkQueueEngine`: everything the work queue does with a store, git, GitHub or the
  inbox. `tddy-work-queue` implements it, `tddy-daemon` hands it to `tddy-daemon-rpc`.
- `tddy-daemon-rpc` then names only the api and the rules, its tests included.
- No behaviour changes in a daemon: the port's methods call the functions that are called today, with the same arguments.

## Rows cut

| Row | From | To |
|---|---|---|
| P152 | `tddy-daemon-rpc` | `tddy-work-queue` |

P35 and P314 are n72's. No row of node n72 is left without a PR.

## Boundaries

- Classes touched: `tddy-work-queue`, `tddy-daemon-rpc` (deep modules); `//packages/tddy-work-queue/api:api` and
  `//packages/tddy-github-inbox/api:api` (interfaces); `tddy-daemon` (wiring); `tddy-daemon-rpc/whole/wiring-tests`
  (tests-only wiring). No new package, no class changes.
- New edges:
  - `//packages/tddy-work-queue/api:api` -> `//packages/tddy-work-queue/rules:tddy-work-queue-rules`,
    `//packages/tddy-changeset/format:tddy-changeset-format` (libraries), `//packages/tddy-fs/contract:tddy-fs-contract`,
    `//packages/tddy-git-exec/contract:tddy-git-exec-contract` (contracts), and the interfaces
    `//packages/tddy-git/api:api`, `//packages/tddy-github/api:api`, `//packages/tddy-github-inbox/api:api`,
    `//packages/tddy-session-store/api:api`. None of those interfaces depends on this one;
  - `tddy-daemon` (wiring) -> `//packages/tddy-work-queue` and its api;
  - `tddy-daemon-rpc/whole/wiring-tests` -> `//packages/tddy-work-queue`.
- This change adds no edge from a deep module to the implementation of another, and it adds no allowlist row. No external
  crate is new.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`; every proto; the bodies of the engine, the git
  operations, the item operations and the inbox reads.
- Size (`lines.py`, production / tests; "now" is `master`, "after" includes n72):

| Package | Now | After, about |
|---|---|---|
| `tddy-work-queue` | 5,487 / 5,282 | 2,730 / 3,240 |
| `tddy-work-queue:api` | - | 640 / 0 |
| `tddy-daemon-rpc` | 25,668 / 40,200 (over the limit) | 26,130 / 35,550 |
| `tddy-daemon-rpc/whole/wiring-tests` | 0 / 9,635 | 0 / 14,650 |
| `tddy-daemon` | 6,883 / 18,029 (over the limit) | 6,890 / 18,029 |
| `tddy-github-inbox:api` | 138 / 0 | 150 / 0 |

  Of the growth of `tddy-daemon-rpc`, about 150 lines are this PR's: the injection, `schedule_runner.rs` and two helpers.

## Placement

**Streak:** `#flat-t4`, node 72, slice 2
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/work-queue-engine-port`
**Why standalone:** both PRs it needs land on `master` before it is implemented. Its draft holds only the plan and the
contract, so it is not stacked on n72; it is rebased onto `master` before `/green`.

## Dependencies

Landing order: **#1629, then n72, then this PR.** It needs both:

- **n72** (`feature/flat-t4/work-queue-api`): the api, the rules, and callers that name the crate only for work.
- **#1629** (n41): `WorkQueueGithubClients` as the only way to GitHub, its cell shared by the RPC handler and the tools, the
  attach before any watcher starts, and `work_queue/scripted_inbox.rs`. This plan follows the same design for the engine.

| PR | Shared files |
|---|---|
| #1629 (n41, draft; planned edits) | `families.rs`, `exec_tool.rs`, `work_queue.rs`, `exec_tool/work_item_git_tools{,/git_work}.rs`, `exec_tool/work_queue_tools/{group_ops,shape,stack_tools,tests}.rs`, `.../ops/delete_cleanup_unit_tests.rs`, `work_queue/{pr_status,stack_follow,status_stream,status_stream_wake_unit_tests,lineage,land,repoint_rpc}.rs`, `work_queue/schedules/{evaluate,facts}.rs`; `tddy-daemon/src/runtime/mount.rs`; the suites `group_stack_follow`, `stack_plan_tools`, `work_group_tools`, `work_item_git_tools`; `tddy-github-inbox/api` |
| #1620 (n52, draft; planned edits) | `exec_tool.rs`, `families.rs`, `tests/support/mod.rs`, `runtime/mount.rs` (another attach); manifests of `tddy-daemon-rpc`, its wiring-test part and `tddy-daemon` |
| #1625 (n48, ready) | manifests of `tddy-daemon-rpc` and its wiring-test part; `Cargo.lock` |
| #1628 (n33, draft; planned edits) | `runtime/mount.rs`, `tests/support/mod.rs`; manifests of `tddy-daemon-rpc`, its wiring-test part and `tddy-daemon` |
| #1632 (n42, draft; planned edits) | manifests of `tddy-daemon-rpc` and `tddy-daemon`; `Cargo.lock` |
| #1631 (n54b, draft; planned edits) | `Cargo.lock` only |

No open PR moves this edge.

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes `P152.json`, so `guard_test` fails on exactly that edge until `/green` cuts it. No
stub code. Do not merge before `/green`.

## Green wave

**Wave:** 2, after #1629 and n72 have landed.
**Greenable independently:** no; see Dependencies.
**Blocks:** no node.

## Plan

Order: 1, 2, 3, 4, 5. Steps 1 and 2 compile by themselves.

### 1. `tddy-work-queue/api`

**Values, moved as they are** (definitions, derives, `Display`, `From`, and the methods named):

| New module | Items | From `tddy-work-queue/src/` |
|---|---|---|
| `items.rs` | `AddWorkItemInput`, `UpdateWorkItemInput`, `DeletedNode`, `AdoptedPrFacts`, `BaseSyncStrategy` (`from_wire`), `PullBaseRequest<'a>`, `PullBaseReport`, `RepointRequest<'a>`, `SessionWorkQueue<'a>`, `StoredWorkQueue<'a>` | `item_ops/` |
| `landing.rs` | `LocalBranchState`, `EngineError`, `EngineRefusal`, `PropagateRequest`, `Propagated`, `LandItem`, `LandReport`, the traits `QueueGit`, `QueueGithub` | `engine.rs` |
| `commit_flow.rs` | `FlowCommit`, `CommitSource`, `Prediction`, `InboxEntry`, `OutboxEntry`, `ItemCounts`, `CommitFlowError` | `commit_flow.rs` |
| `chain_health.rs` | `Leak`, `LineState`, `ItemChainHealth` | `chain_health.rs`, `chain_health_reads.rs` |
| `pull_requests.rs` | `ReviewerState`, `PrReviewThread`, `PrThreadComment`, `PrReadView`, `PrCommentsView`, `PrSearchInput` | `pr_insight.rs` |

`BaseSyncStrategy::name` is private to the crate and becomes a function there.

**The port**, in `api/engine.rs`. `api` below is `tddy_github_api::api`; results and arguments are those of today's functions:

```rust
/// The queue an item is added to: a session's own, or a record of the project's store.
pub enum QueueHome<'a> { Session(SessionWorkQueue<'a>), Stored(StoredWorkQueue<'a>) }

/// Edits of a queue's items, each one write of its store.
pub trait QueueItems: Send + Sync {
    fn add_work_item(&self, home: QueueHome<'_>, input: AddWorkItemInput) -> Result<WorkItem, String>;
    fn update_work_item(&self, home: &StoredWorkQueue<'_>, input: UpdateWorkItemInput) -> Result<WorkItem, String>;
    fn delete_work_item(&self, home: &StoredWorkQueue<'_>, node_id: &str) -> Result<DeletedNode, String>;
    fn adopt_pr_as_stack_node(&self, home: &StoredWorkQueue<'_>, facts: AdoptedPrFacts, parents: Vec<String>)
        -> Result<WorkItem, String>;
    fn adopt_pr_as_work_item(&self, home: &StoredWorkQueue<'_>, pull_number: u64, parents: Vec<String>,
        gh: &dyn GithubPrInsightApi) -> Result<WorkItem, String>;
    fn sync_node_to_github_pr(&self, home: &StoredWorkQueue<'_>, node_id: &str, title: Option<&str>, body: Option<&str>,
        gh: &dyn GithubPrInsightApi) -> Result<u64, String>;
    fn move_work_item(&self, session: &SessionWorkQueue<'_>, node_id: &str, direction: &str) -> Result<WorkQueue, String>;
}

/// Git work on the branches of a queue.
pub trait QueueBranches: Send + Sync {
    fn merge_base(&self, git: &GitProgram, repo_root: &Path, a: &str, b: &str) -> Result<String, WorkflowError>;
    fn rebase_onto(&self, git: &GitProgram, plumbing: &dyn GitPlumbing, repo_root: &Path, new_base: &str, old_base: &str,
        branch: &str) -> Result<(), WorkflowError>;
    fn worktree_is_clean(&self, git: &GitProgram, dir: &Path) -> Result<Vec<String>, WorkflowError>;
    fn pull_base_into_node_branch(&self, git: &GitProgram, plumbing: &dyn GitPlumbing, session: &SessionWorkQueue<'_>,
        repo_root: &Path, request: &PullBaseRequest<'_>) -> Result<PullBaseReport, String>;
    fn repoint_work_item(&self, git: &GitProgram, plumbing: &dyn GitPlumbing, session: &SessionWorkQueue<'_>,
        repo_root: &Path, request: &RepointRequest<'_>, gh: &dyn GithubPrApi) -> Result<WorkItem, String>;
    /// The commit flow of the clone at `repo_dir`: one per clone, its cache shared by every reader.
    fn commit_flow(&self, git: &GitProgram, plumbing: &Arc<dyn GitPlumbing>, repo_dir: &Path) -> Arc<dyn CommitFlowReads>;
}

pub trait CommitFlowReads: Send + Sync {
    fn fetch(&self) -> Result<(), CommitFlowError>;
    fn inbox(&self, queue: &[ItemBranch], item_id: &str) -> Result<Vec<InboxEntry>, CommitFlowError>;
    fn outbox(&self, queue: &[ItemBranch], item_id: &str) -> Result<Vec<OutboxEntry>, CommitFlowError>;
    fn counts(&self, queue: &[ItemBranch]) -> Result<Vec<ItemCounts>, CommitFlowError>;
}

/// Where the chain health of a queue is read.
pub struct ChainHealthSite<'a> {
    pub git: &'a GitProgram,
    pub plumbing: &'a Arc<dyn GitPlumbing>,
    pub inbox: &'a dyn GithubInboxReads,
    pub repo: &'a RepoSlug,
    pub repo_root: Option<PathBuf>,
}

/// What GitHub says about a queue, through the inbox or a client.
#[async_trait]
pub trait QueueReads: Send + Sync {
    async fn pr_status_view_through_inbox(&self, inbox: &dyn GithubInboxReads, repo: &RepoSlug, branch: &str) -> PrStatusView;
    async fn assemble_views_through_inbox(&self, fs: &dyn Fs, parent_dir: &Path, sessions_root: &Path, queue: &WorkQueue,
        inbox: &dyn GithubInboxReads, repo: &RepoSlug) -> Result<Vec<NodeView>, WorkflowError>;
    async fn work_queue_status_view(&self, inbox: &dyn GithubInboxReads, repo: &RepoSlug, queue: &WorkQueue)
        -> WorkQueueStatusView;
    async fn line_edges_through_inbox(&self, inbox: &dyn GithubInboxReads, repo: &RepoSlug, queue: &WorkQueue, trunk: &str)
        -> Vec<(String, LineEndpoint)>;
    async fn queue_graph(&self, inbox: &dyn GithubInboxReads, repo: &RepoSlug, queue: &WorkQueue, trunk: &str) -> QueueGraph;
    async fn queue_chain_health(&self, site: ChainHealthSite<'_>, queue: &WorkQueue, line: &[(String, LineEndpoint)])
        -> Vec<ItemChainHealth>;
    /// Folds each group's roll-up into its row.
    fn attach_to_rows(&self, queue: &WorkQueue, derived: Option<&QueueWaves>, rows: &mut [WorkItemStatus]);
    fn read_pr(&self, gh: &dyn GithubPrInsightApi, number: u64, include_files: bool) -> Result<PrReadView, WorkflowError>;
    fn read_pr_comments(&self, gh: &dyn GithubPrInsightApi, number: u64) -> Result<PrCommentsView, WorkflowError>;
    fn search_repository_prs(&self, gh: &dyn GithubPrInsightApi, repo: &str, input: PrSearchInput)
        -> Result<Vec<PrSearchHit>, WorkflowError>;
}

/// Landing and propagating, over the git and GitHub the caller hands in.
#[async_trait]
pub trait QueueLanding: Send + Sync {
    async fn propagate(&self, git: &dyn QueueGit, gh: &dyn QueueGithub, request: &PropagateRequest)
        -> Result<Propagated, EngineRefusal>;
    async fn land(&self, git: &dyn QueueGit, gh: &dyn QueueGithub, line: &[LandItem]) -> LandReport;
}

/// All of it, as one injection.
pub trait WorkQueueEngine: QueueItems + QueueBranches + QueueReads + QueueLanding {}
impl<T: QueueItems + QueueBranches + QueueReads + QueueLanding> WorkQueueEngine for T {}
```

- `queue_chain_health` takes its site as a value: with `self` it would have eight parameters, one more than clippy allows.
- `inbox_error_reason(&InboxError) -> String` maps a value to text. It becomes `InboxError::reason(&self) -> String` in
  `tddy-github-inbox/api`, with the same three texts.

### 2. `tddy-work-queue`

- `src/port.rs`, new: `pub struct LocalWorkQueueEngine;`, a unit struct that implements the four traits. Each method is one call
  of today's function; `add_work_item` matches on `QueueHome`; `commit_flow` calls `shared_for`, whose registry stays here.
  `impl CommitFlowReads for CommitFlow` calls the inherent methods.
- The trait `WorkQueueHome` and its three `impl`s stay here. The functions, their unit tests and suites stay; the suites take
  the moved values from the api. `set_work_item_parents`, `item_check_summaries`, `held_up_on` and `CommitFlow::own_commits`
  have no caller outside and are not in the port.
- `schedule_runner.rs` leaves for `tddy-daemon-rpc`, its only user (step 3).

### 3. `tddy-daemon-rpc` (P152)

**The injection.** `RpcHandlers::attach_work_queue_engine(&self, engine: Arc<dyn WorkQueueEngine>)`, beside
`attach_stack_github` and like it: a second attach is logged and keeps the first. The cell is made in
`ExecToolRpcHandler::from_host` and shared with `WorkQueueRpcHandler`.

```rust
/// The engine this host was given, asked for where it is used.
#[derive(Clone, Default)]
pub(crate) struct AttachedEngine(Arc<OnceLock<Arc<dyn WorkQueueEngine>>>);
impl AttachedEngine {
    /// Refused, saying that this host was given no work queue engine, while none is attached.
    pub(crate) fn get(&self) -> Result<Arc<dyn WorkQueueEngine>, String>;
}
```

- It is a field of `ExecToolRpcHandler`, `WorkQueueRpcHandler`, `DaemonStackTools`, `DaemonStackGitTools`, and of the values
  they build: `OpEnv`, `GitEnv`, `GitEnvSource` (`WatchInputs` holds one), `ScheduleCtx`, `FlowInputs`, `FollowedQueue`.
- `get()` is asked at the call, after the checks that come first today, so today's refusals keep their text and order.
- An RPC maps the refusal to `Status::failed_precondition`; a tool answers it as its error; a stream sends it and ends; a
  watcher or follower logs it as an error and stops. `QueryBranch` asks before its legs start, once a checkout is known:
  its worktree leg answers "clean" for what it cannot read, and a missing engine must not read as clean. The two places
  that answer nothing by design, `add_chain_health` and the chain health of the status stream, log it as an error.

**Every remaining use**

| File in `src/` | Uses | Becomes |
|---|---|---|
| `exec_tool/work_item_git_tools/git_work.rs` | `git_ops::{merge_base, rebase_onto}` | port |
| `.../git_work/queue_ports.rs` | the same two; implements `QueueGit`, `QueueGithub` | port; api |
| `.../git_work/land_ops.rs` | `engine::{land, propagate}` and their values | port; api |
| `exec_tool/work_queue_tools/ops.rs` | `add_work_item`, `delete_work_item`, `adopt_pr_as_work_item`, `read_pr`, `read_pr_comments`, `search_repository_prs`, `update_stack` | port; `OpEnv::update_queue` |
| `.../ops/item_edits.rs` | `update_work_item`, `sync_node_to_github_pr`, `update_stack` | port; `OpEnv::update_queue` |
| `.../ops/{annotation_edits,lineage_ops}.rs`, `.../item_file_ops.rs` | `update_stack` | `OpEnv::update_queue` |
| `.../group_ops.rs` | `adopt_pr_as_stack_node`, `update_stack` | port; `OpEnv::update_queue` |
| `.../group_ops/status_rows.rs` | `group_rollup::attach_to_rows` | port; `stored_status_rows` takes the engine |
| `.../group_status.rs` | `work_queue_status_view` | port |
| `.../queue_legs.rs` | `queue_graph`, `line_edges_through_inbox`, `queue_chain_health`, `assemble_views_through_inbox` | port |
| `.../shape.rs` | the `pr_insight` views | api |
| `work_queue/branch_legs.rs` | `git_ops::worktree_is_clean` | port |
| `work_queue/chain_health.rs` | `Leak`, `LineState`, `ItemChainHealth` | api |
| `work_queue/commit_flow.rs` | `shared_for`, `queue_graph`, the flow's values | port; `read_flow`'s closure takes `&dyn CommitFlowReads`; api |
| `work_queue/item_writes.rs`, `pull_base_rpc.rs`, `repoint_rpc.rs`, `work_queue_queries.rs` | `add_work_item`, `pull_base_into_node_branch`, `repoint_work_item`, `move_work_item`, each on a `SessionWorkQueue` | port |
| `work_queue/lineage.rs`, `schedules/evaluate.rs` | `queue_graph` | port |
| `work_queue/pr_status.rs` | `pr_status_view_through_inbox` | port; the refusal is an *unavailable* view that says so |
| `work_queue/status_stream.rs` | `work_queue_status_view`, `line_edges_through_inbox`, `queue_chain_health` | port |
| `work_queue/schedules/{evaluate,facts}.rs` | `InboxEntry`, `Prediction`, `inbox_error_reason` | api; `InboxError::reason` |
| `work_queue/stack_follow.rs` | `adopt_pr_as_stack_node`, `StoredWorkQueue`'s `update_stack` | port; `WorkQueueStore::update` |
| `work_queue/land.rs`, `land/tests.rs` | `EngineRefusal`; `ScheduleRunner`, `FireSchedule` | api; `work_queue/schedule_runner.rs` |

- `OpEnv::update_queue(&self, edit: impl FnOnce(&mut WorkQueue)) -> Result<(), WorkflowError>` is what
  `StoredWorkQueue::update_stack` does today: `WorkQueueStore::update`, its error as
  `WorkflowError::ChangesetInvalid(e.to_string())` (named as the crate names it today). `stack_follow.rs` does the same on its own store.
- `work_queue/schedule_runner.rs`: `FireSchedule` and `ScheduleRunner` as they are, `pub(crate)`. The suite
  `schedule_runner_acceptance` comes with it as its unit tests. A new runner per firing, as today.

**Unit tests** reach private items, so they stay and take a stand-in, `work_queue/scripted_engine.rs` (`#[cfg(test)]`),
where every method that a test did not script panics by name:

| Module | Scripted |
|---|---|
| `exec_tool/work_queue_tools/tests.rs` (two tests that read a PR) | `read_pr` asks the client for the PR and answers its view |
| `exec_tool/work_queue_tools/ops/delete_cleanup_unit_tests.rs` (2) | `delete_work_item` takes the item out of the store |
| `work_queue/stack_follow.rs`, `mod tests` (3) | `adopt_pr_as_stack_node` appends the item |
| `work_queue/status_stream_wake_unit_tests.rs` (1) | `work_queue_status_view` answers a row per item |
| `work_queue/schedule_watch.rs`, `mod tests` (1) | nothing; its queue cannot be evaluated |
| `work_queue/add_work_item_unit_tests.rs` | the three refusals need none; the two tests of an accepted item move to the wiring part, as `add_work_item_rpc_acceptance.rs` |

**Suites that move to `tddy-daemon-rpc/whole/wiring-tests/tests/`**, because they run the real engine. They keep every
assertion, share `tests/support` with `#[path]`, and attach `LocalWorkQueueEngine` to `handlers()`: `group_stack_follow`,
`query_branch_resolution`, `orchestrator_repo_root_resolution`, `planned_pr_mutation_rpc`, `work_queue_watch_rpc`,
`work_item_git_tools`, `stack_plan_tools`, `work_queue_commit_flow_rpc`, `work_group_tools` (each `_acceptance.rs`).

**Suites that stay** reach only the rules, the store or a refusal that comes first: `link_stack_node_rpc`,
`project_stacks_rpc`, `project_home_session_watch` (both address a stored queue), `repoint_local_gh_token`,
`repoint_target_validation`, `rpc_handlers_acceptance`, `work_group_session`, `work_item_{annotations,files,links,lifecycle_status,session_files}_rpc`,
`work_queue_{land,lineage,schedules}_rpc`. If `/green` finds one that does reach the engine, it moves too.

### 4. `tddy-daemon`

`src/runtime/mount.rs`: `hosted.rpc_handlers.attach_work_queue_engine(Arc::new(tddy_work_queue::port::LocalWorkQueueEngine))`,
beside `attach_stack_github` of #1629, before a watcher or follower starts. It is the one place that builds `RpcHandlers`
outside tests. The suites of `tddy-daemon` and `tddy-room-testkit` that build them call no method that needs the engine.

### 5. Manifests and checks

- `BUILD.bazel` of `tddy-daemon-rpc`: `//packages/tddy-work-queue` goes. An api has no Cargo package, so its `Cargo.toml`
  keeps `tddy-work-queue`. `tddy-daemon` and the wiring-test part gain it.
- What only the nine moved suites need leaves the test dependencies of `tddy-daemon-rpc` and joins the wiring part's.
- `bazel/acceptance/`: the labels of the moved suites.
- For `/green`: `//tools/flat-dependencies:all`; units and suites of `tddy-work-queue` and its wiring part; the units of
  `tddy-daemon-rpc`; the nine moved suites and the new one; the suites that stay; every test target of `tddy-daemon-rpc`,
  `tddy-daemon` and `tddy-room-testkit` built.
- By reading: `tddy-daemon` attaches the engine on every path that builds a session host.

## Decisions

- **One port object, four traits.** The traits group what is used together; one injection keeps the wiring at one line.
  Rejected: four injections, which would give four ways to forget one.
- **The caller still hands in git, plumbing, inbox and GitHub.** They are resolved per call and per token, so an engine built
  once at start could not hold them.
- **An attach cell, not a constructor argument.** `RpcHandlers::install` is called from about fifteen places in tests, most of
  which need no engine, and #1629 injects GitHub the same way. The cost is a refusal at run time instead of a compile error;
  it has a name and no fallback.
- **`ScheduleRunner` moves to its only user.** As a port method it would hide a `FireSchedule` that only `tddy-daemon-rpc`
  implements. It keeps a map between calls, so it cannot be in the library.
- **`attach_to_rows` is a port method though it is pure.** It writes proto rows; `tddy-service-interface` is an interface, so
  the library may not name it.
- **Edits of the caller's own go through `WorkQueueStore`.** It is in the library `tddy-changeset-format` already. A port
  method could not take today's generic closure without boxing it.
- **Moved suites, not doubles, for the nine.** They prove the RPCs and tools over the real store, git and rules; a double
  would replace what they test.
- **One PR.** It could be cut into items, branches, reads and landing, but P152 is gone only with the last use, and each
  slice would edit the same structs and suites again.
- **Contract self-review:** every use of `tddy-work-queue` in `tddy-daemon-rpc`, tests included, was listed by grep. Each is
  in n72's step 4 or in the table above. The row does not cascade: every type in a port signature is in an api, a library or
  a contract that exists or that n72 adds. The guard result is in the PR.

## TODO

- [x] Create changeset
- [x] Contract commit: delete `P152.json`
- [ ] `/green`, after #1629 and n72 have landed: rebase, implement `## Plan`; guard green; scoped builds and tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
