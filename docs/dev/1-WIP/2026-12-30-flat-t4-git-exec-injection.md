# flat-t4 n39: the RPC families take their git from the host (#flat-t4 39)

**Type**: Refactor
**Complexity**: 2/5
**Snapshot mode:** full

## Responsibility

- `tddy-daemon-rpc` stops depending on `tddy-git-exec`. Its handlers are given the contract's `GitResolver`:
  from their session host, or, for code navigation, from `tddy-daemon`.
- Git is still resolved each time it is needed, by the same code. No behaviour changes.

## Rows cut

P462 `tddy-daemon-rpc` -> `tddy-git-exec`.

Left out: P528 `tddy-session-lifecycle` -> `tddy-git-exec`, a cascade of its own (see `## Decisions`).

## Boundaries

- No new edge. `tddy-daemon-rpc` already has `tddy-git-exec/contract`, and it already has the lifecycle (P146).
- No allowlist row is added, and `tddy-git-exec` and its contract do not change.
- Out of scope: P134 (`tddy-git`, n43). `crate::git_plumbing()` stays as it is.
- Size (production lines, `lines.py`): `tddy-daemon-rpc` 25,589, over the 10,000 limit already. The change is
  about +40 lines there and +10 in the lifecycle. Treatment: none here; the RPC stack (n83 to n86) owns it.

## Prerequisites

- [oversized-file: git_work.rs](../../../packages/tddy-daemon-rpc/docs/code-issues/oversized-file-git-work.md),
  [coordinate_handlers.rs](../../../packages/tddy-daemon-rpc/docs/code-issues/oversized-file-project-coordinate-handlers.md)
  and [exec_tool/ports.rs](../../../packages/tddy-daemon-rpc/docs/code-issues/oversized-file-exec-tool-ports.md),
  all unclaimed: `git_work.rs` gains about 6 lines, the other two about none. Proceed; re-measure at wrap.

## Placement

**Streak:** `#flat-t4`, node 39
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/git-exec-injection`
**Why standalone:** it needs no other node. `GitResolver` is on master since `#flat-deps` 7/15 (#1377).

## Dependencies

None. Overlap with the open pull requests of the streak, by file:

| PR | Shared files |
|---|---|
| #1598 (n26, ready) | `Cargo.lock`, the lifecycle's `connection_service/handler_state.rs` |
| #1602 (n59, ready) | `Cargo.lock` |
| #1609 (n56, draft) | `Cargo.lock` |
| #1605 (n37), #1608 (n65) | none |

Whoever lands second rebases. n43 (P134) and n83 to n86 edit the same `tddy-daemon-rpc` files later.

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes `P462.json`, so `guard_test` fails on exactly that edge until `/green`
cuts it. No stub code. Do not merge before `/green`.

## Green wave

**Wave:** ready now.
**Greenable independently:** yes.
**Blocks:** nothing; n39b follows it.

## Plan

### 1. What is injected (exists, unchanged): `tddy-git-exec/contract/src/lib.rs`

```rust
pub struct GitProgram(PathBuf);
impl GitProgram { pub fn command(&self) -> std::process::Command }
pub type GitResolver = std::sync::Arc<dyn Fn() -> std::io::Result<GitProgram> + Send + Sync>;
```

`tddy_git_exec::GitProgramError` converts into `io::Error` and keeps its message, so every message built from it
with `to_string()` stays the same.

### 2. Where it comes from

- `tddy-session-lifecycle`, `connection_service/handler_state.rs`: a new accessor beside `fs()` and `github_cli()`,
  which answers the crate's existing free function `git_resolver()`:

  ```rust
  /// The git this host runs, resolved each time one is needed, for a handler sharing this host's state.
  pub fn git(&self) -> tddy_git_exec_contract::GitResolver
  ```

- `tddy-daemon`, `runtime/mount_entries.rs`: passes `Arc::new(|| tddy_git_exec::resolved_git_program().map_err(Into::into))`
  to `CodeNavigationServiceImpl::new`. The crate is wiring and has the dependency.

### 3. What holds it in `tddy-daemon-rpc`

| Holder | Change | Filled by |
|---|---|---|
| `ProjectRpcHandler`, `WorkQueueRpcHandler`, `ExecToolRpcHandler` | new field `git: GitResolver` | `from_host`: `host.git()` |
| `CodeNavigationServiceImpl` | new field; `new(fs, git, worktrees, index_daemon)` | its caller |
| `DaemonProjectHome` | none: `self.launch.git` is already a `GitResolver` | `LaunchSessions` |
| `DaemonBaseFreshness`, `DaemonStackTools` | new field | `ExecToolRpcHandler::git` |
| `GithubSource` | new field | `DaemonStackTools::git` (`stack_tools.rs`, `queue_legs.rs`) |
| `GitEnv` | new field | `item_git_legs.rs` (`self.stacks.git`), `GitEnvSource::env_of` |
| `GitEnvSource` | new field | `land.rs` (`git_env_source_for`), `queue_legs.rs` |
| `MemberWorktreeEnv` | new field | `self.stacks.git` |
| `ScheduleCtx<'a>` | new field `git: &'a GitResolver` | `land.rs`, `schedules/rpc.rs`, `status_stream.rs` (`git_env_source.git`), `schedule_watch.rs` (`self.source.git`), `queue_legs.rs` (two) |
| `WatchInputs` | none: `trunk()` reads `self.source.git` | |

### 4. Every use of `tddy_git_exec` in the crate

`resolved_git_program` (37 uses) and `git_command` (6 uses) are the only items used. `src/lib.rs` changes to:

```rust
/// The git `git` answers, or why it cannot be resolved, as the RPC families report it.
pub(crate) fn resolved_git(git: &GitResolver) -> Result<GitProgram, tddy_rpc::Status>
```

Its 23 callers pass their holder's resolver: `code_navigation.rs` (3), `exec_tool/orchestrator_reach.rs`,
`exec_tool/ports.rs`, `exec_tool/project_home/daemon_home.rs`, `exec_tool/work_queue_tools/queue_legs.rs`,
`project/add_to_host.rs` (2), `project/coordinate_handlers.rs` (5), `project/orchestrator_defaults.rs`,
`project/soft_delete.rs`, `work_queue/commit_flow.rs` (3), `work_queue/item_files.rs`, `work_queue/lineage.rs`,
`work_queue/pull_base_rpc.rs`, `work_queue/status_stream.rs`.

Methods that read their own field in place of the call, each keeping its `map_err`:

- `exec_tool/base_freshness.rs` (3); `exec_tool/project_home/lifecycle.rs` (3) and `port.rs` (5);
  `exec_tool/work_queue_tools/github.rs`, `queue_legs.rs` (2), `stack_tools.rs`
- `git_work.rs` `GitEnv::realign` (3); `git_work/queue_ports.rs` `rebase_onto` (2) and `push_with_lease`
- `project/coordinate_handlers.rs` `clone_without_deadline`; `work_queue/branch_reads.rs` (2), `pull_base_rpc.rs`,
  `repoint_rpc.rs` (2), `schedule_watch.rs`, `schedules/evaluate.rs` (2)

A closure that runs in `spawn_blocking` or in a lane clones the resolver and calls it where the resolution stands
today, so the order of the refusals stays.

Free functions that gain the resolver, or a program their caller already resolved:

```rust
fn registered_worktrees(git: &GitProgram, repo: &Path) -> Vec<PathBuf>                      // orchestrator_reach.rs
fn project_worktrees(fs: &Arc<dyn Fs>, git: &GitProgram, inputs: &ReachInputs) -> Vec<PathBuf>
fn worktree_is_dirty(git: &GitResolver, path: &Path) -> bool                                // project_home/lifecycle.rs
pub(super) fn git(program: &GitResolver, dir: &Path, args: &[&str]) -> Result<String, String>   // git_work.rs
pub(crate) fn project_default_branch(git: &GitResolver, fs: &Arc<dyn Fs>, projects_dir: &Path, project: &ProjectData) -> String
pub(super) fn merge_tree_conflicts(git: &GitResolver, worktree: &Path, branch: &str, base_ref: &str) -> Result<Vec<String>, String>
pub(super) fn the_branchs_worktree(git: &GitResolver, repo_root: &Path, branch: &str) -> Option<PathBuf>  // group_legs/mod.rs
pub(crate) fn base_sync_through_cache(git: &GitResolver, repo_root: &Path, branch: &str, base_branch: &str) -> Result<BranchBaseSync, String>
pub(crate) fn worktree_leg(git: &GitResolver, repo_root: Option<&Path>, branch: &str) -> BranchWorktree
pub(crate) fn owner_repo_from_repo_root(git: &GitResolver, repo_root: &Path) -> Option<String>  // pr_status.rs
```

`fetch_the_queue_remote` and `run_member_worktree` read `env.git`. `git_work::git` has seven callers: four in
`git_work.rs`, two in `queue_ports.rs`, one in `group_legs/mod.rs`.

### 5. Suites

None moves. `tddy-workspace-bins` (`git_stub.rs`) gains one test helper, over its existing `git_program()`:

```rust
/// [`git_program`], read again at each call, as the resolver a host hands a subsystem.
pub fn git_resolver() -> tddy_git_exec_contract::GitResolver
```

- `GithubSource` literals in unit tests: `work_queue_tools/tests.rs` (2), `ops/delete_cleanup_unit_tests.rs`,
  `group_ops/through_tool_github.rs`.
- `CodeNavigationServiceImpl::new` in `tddy-daemon/tests`: `code_session_acceptance.rs`,
  `code_index_watch_acceptance.rs`, `code_navigation_acceptance.rs`, `plan_dialog_acceptance.rs`.
- `tests/user_session_spawn_guard.rs` names six `tddy_git_exec::git_command()` lines. They become `.command()`
  calls, so `LOCAL_PROCESS` replaces `"git_command("` with `".command()"` and the six `ALLOWED` entries name the
  new lines. The guard must still see all six; a program value must not hide a spawn.
- Suites that build a `DaemonSessionHost` do not change: the host still resolves git itself.

### 6. Manifests and docs

- `//packages/tddy-git-exec` leaves `deps` in `tddy-daemon-rpc/BUILD.bazel`, and `tddy-git-exec` its `Cargo.toml`
  and its entry in `Cargo.lock`. The contract stays in both.
- At wrap: `tddy-daemon-rpc/docs` where it says who resolves git, and the three oversized-file records.

## Decisions

- **P528 is left out; follow-up node n39b.** Its ten production uses could all take a resolver, but the host would
  then have to be given one. 149 `DaemonSessionHost::new` calls in 140 files, and about 180 calls of the two
  `test_util` modules, build a host. `test_util` is library code, so it cannot name the git stub and each caller
  would have to pass it. A `with_git` that refuses until it is called is no smaller in effect: best-effort reads
  (a project's default remote, `QueryBranch`'s legs) turn that refusal into an empty answer, so a suite that forgot
  it could pass on nothing. **n39b session-lifecycle-git-exec (P528): the host takes a `GitResolver` at
  construction; best after n86 moves `test_util` to a test-support part.**
- **The handlers take the resolver from the host,** as they take `fs()` and `github_cli()`. Rejected: a parameter
  on `from_host`, which every suite would fill with what the host already holds.
- **A `GitResolver`, not a resolved `GitProgram`** as the node map says. The crate resolves at every use today,
  and a bad `TDDY_GIT_BIN` is refused, or logged, where git was wanted. A program resolved at construction would
  move that failure to the daemon's start.
- **An accessor on the host, not a call of the lifecycle's public `git_resolver()`:** n39b then changes the host
  and nothing here.
- **`registered_worktrees` takes the `GitProgram`** that `orchestrator_read_reach` has already resolved for the same
  request. The second resolution read the same variable moments later and could only repeat the answer.
- **Contract self-review:** every `tddy_git_exec::` in `src`, `tests` and `whole` was listed by grep and has a line
  in steps 4 and 5; the tests name it only as text in the spawn guard. Each use is one of two functions the resolver
  replaces. P462 does not cascade: no public signature changes but `CodeNavigationServiceImpl::new`.

## TODO

- [x] Create changeset
- [x] Contract commit: delete `P462.json`
- [ ] `/green`: implement `## Plan`; guard green; scoped builds and tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
