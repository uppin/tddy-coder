# flat-t4 n43: the callers of git take it from the host (#flat-t4 43)

**Type**: Refactor
**Complexity**: 4/5
**Snapshot mode:** full

## Responsibility

- `tddy-session-split`, `tddy-agent-launch` and `tddy-daemon-rpc` stop naming `tddy-git`, tests included. They run git
  through ports the daemon installs once on the session host.
- The git run as another OS user (`as_user_branches`, `as_user_worktree`) and the checkout on a target get ports of their
  own beside `GitPlumbing`.
- No behaviour changes in a daemon: every port method calls the function that is called today, with the same arguments.

## Rows cut

| Row | From | To |
|---|---|---|
| P16 | `tddy-agent-launch` | `tddy-git` |
| P134 | `tddy-daemon-rpc` | `tddy-git` |
| P324 | `tddy-session-split` | `tddy-git` |

P93 (`tddy-core`) stays with n88. `tddy-session-lifecycle` has no edge to `tddy-git` and gets none.

## Boundaries

- Classes touched: `tddy-git`, `tddy-session-split`, `tddy-agent-launch`, `tddy-daemon-rpc`, `tddy-session-lifecycle` (deep
  modules); `tddy-git/contract`; `//packages/tddy-git/api:api` (interface); `tddy-git/testing` (library for tests);
  `tddy-daemon` (wiring); the tests-only wiring parts of the session crates.
- No new package, no external crate new to the workspace, no new allowlist row.
- New edges: `tddy-git/contract` -> `//packages/tddy-remote-shell/contract` (contract to contract; that contract has no
  dependency) and the crate `async-trait`, which `tddy-git` has. Test edges: `tddy-git/testing` for the crates whose suites
  need a repository; `tddy-git` for `tddy-session-split/whole/wiring-tests` and `tddy-session-lifecycle/whole/wiring-tests`.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, every proto. `RemoteShell` is only named, as it is. How a
  shell of another user or of a target is opened (`supervised_shell_for_user`, `set_user_shells`, `SshShell`) does not change.
- Size (`lines.py`, production / tests; "after" is an estimate):

| Package | Now | After, about |
|---|---|---|
| `tddy-git` | 2,460 / 1,797 | 2,480 / 1,800 |
| `tddy-git/contract` | 304 / 0 | 470 / 0 |
| `tddy-git/testing` | 275 / 0 | 620 / 0 |
| `tddy-session-split` | 4,235 / 2,379 | 4,260 / 2,290 |
| `tddy-agent-launch` | 36,255 / 20,762 (over the limit) | 36,290 / 20,500 |
| `tddy-daemon-rpc` | 26,547 / 34,169 (over the limit) | 26,590 / 34,060 |
| `tddy-session-lifecycle` | 20,418 / 39,535 (over the limit) | 20,440 / 36,900 |
| `tddy-session-lifecycle/whole/worktree-tests` | 0 / 5,789 | 0 / 8,250 |
| `tddy-session-lifecycle/whole/wiring-tests` | 0 / 3,742 | 0 / 3,960 |
| `tddy-session-split/whole/wiring-tests` | 0 / 1,557 | 0 / 1,770 |

  Treatment of the packages over the limit: each gains about 40 lines of injection or less, and tests leave all three.
  Splitting them is not this node's work.

## Placement

**Streak:** `#flat-t4`, node 43
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/git-callers`
**Why standalone:** its needs (#1582, #1635) are on `master`.

## Dependencies

Landing order: **#1637, #1641, #1642, then this PR.** None of them is needed. They edit the same files, and this PR's edits
there are one line each, so it is the cheap one to rebase. The two in progress, and the files expected to overlap:

| PR | Files |
|---|---|
| #1637 (n23d) | `tddy-daemon-rpc/src/`: `families.rs`, `exec_tool.rs`, `exec_tool/base_freshness.rs`, `exec_tool/project_home/lifecycle.rs`, `exec_tool/work_item_git_tools/{git_work,item_git_legs}.rs`, `git_work/queue_ports.rs`, `group_legs/{mod,member_worktree_leg}.rs`, `work_queue/branch_legs.rs`; `tests/support/mod.rs` and its hook for wiring parts; `worktree_tools_acceptance` and `orchestrator_*`, `project_home_*`, `workspace_*` suites it moves; `runtime/mount_host.rs`; the `BUILD.bazel` of `tddy-daemon-rpc` |
| #1641 (n70) | `tddy-agent-launch/src/`: `launch_ports.rs`, `session_list_feed_ports.rs`, `session_coordinate_handlers.rs`, `supervised_start_checks.rs`, `svc_ensure_project_home.rs`, `svc_pr_status_for_caller.rs`; `tddy-session-split/src/split_ports.rs`, `tests/split_room_hosting_port.rs`; `handler_state.rs`; `tddy-session-lifecycle/whole/wiring-tests`; three `BUILD.bazel` |

#1642 shares `work_queue/**`, `exec_tool/**` and `tests/support/mod.rs` with #1637's list. n34 (vaults and accounts) shares
`launch_ports.rs`, `handler_state.rs`, `svc_host_groups.rs` and `mount_host.rs`.

`worktree_tools_acceptance.rs` names `tddy_git::ensure_home_worktree_on`. #1637 moves it to `whole/worktree-tests`, where it
may. Without #1637 this PR has to move it.

## Draft PR contract

- [ ] Commit 1: this changeset.
- [ ] Commit 2: `P16.json`, `P134.json` and `P324.json` are deleted. `guard_test` then fails on exactly those three edges.
- No stubs are pushed.

## Green wave

After #1637 and #1641. One lane.

## Plan

### 1. The ports, in `tddy-git/contract`, offered by the api

A contract and not only the api, because `tddy-git/testing` implements them.

```rust
/// Git and path probes run through the shell of the OS user who owns the repository.
#[async_trait] pub trait UserShellGit: Send + Sync + Debug {
    // as_user_branches
    async fn detect_default_remote_name_via_shell(&self, shell: &dyn RemoteShell, repo_root: &Path) -> Result<Option<String>, String>;
    async fn list_recent_remote_branches_via_shell(&self, shell: &dyn RemoteShell, repo_root: &Path, remote: &str, limit: usize) -> Result<Vec<String>, String>;
    async fn canonicalize_dir_via_shell(&self, shell: &dyn RemoteShell, path: &Path) -> Result<PathBuf, String>;
    // as_user_worktree
    async fn check_repo_dir_exists(&self, shell: &dyn RemoteShell, repo_root: &Path) -> Result<bool, String>;
    async fn resolve_default_base_ref_via_shell(&self, shell: &dyn RemoteShell, repo_root: &Path) -> Result<String, String>;
    async fn fetch_ref_via_shell(&self, shell: &dyn RemoteShell, repo_root: &Path, ref_spec: &str) -> Result<(), String>;
    async fn find_existing_worktree_for_branch_via_shell(&self, shell: &dyn RemoteShell, repo_root: &Path, branch: &str) -> Result<Option<PathBuf>, String>;
    async fn create_worktree_via_shell(&self, shell: &dyn RemoteShell, repo_root: &Path, worktree_name: &str, branch: &str, base_ref: Option<&str>) -> Result<(PathBuf, String), String>;
    async fn add_worktree_for_existing_branch_via_shell(&self, shell: &dyn RemoteShell, repo_root: &Path, worktree_name: &str, branch: &str) -> Result<PathBuf, String>;
    async fn ensure_home_worktree_via_shell(&self, shell: &dyn RemoteShell, repo_root: &Path, project_id: &str, session_id: &str, trunk_ref: &str) -> Result<PathBuf, String>;
    async fn push_branch_via_shell(&self, shell: &dyn RemoteShell, worktree_path: &Path, remote: &str, branch: &str) -> Result<(), String>;
    async fn read_worktree_head_and_branch_via_shell(&self, shell: &dyn RemoteShell, worktree_path: &Path) -> Result<(String, String), String>;
}
/// A session's checkout on a target.
#[async_trait] pub trait TargetCheckouts: Send + Sync + Debug {
    async fn setup_remote_worktree(&self, shell: &dyn RemoteShell, request: &RemoteWorktreeRequest) -> Result<RemoteCheckout, RemoteCheckoutError>;
}
/// The git a session host is given, as one object.
pub trait HostGit: GitPlumbing + UserShellGit + TargetCheckouts {}
```

- Values that move from `remote_checkout.rs` to the contract, as they are: `RemoteBranch`, `RemoteWorktreeRequest`,
  `RemoteCheckout`, `RemoteCheckoutError` (its `Display` needs `DEFAULT_BASE_REFS`, which goes with it),
  `REMOTE_GIT_TRANSFER_DEADLINE`.
- Pure rules that move to the api, beside `local_branch_name` and `slugify_for_branch`:
  `batch_mode_ssh_command(configured: Option<&str>) -> String` and
  `remote_worktree_setup_budget(start_budget: Duration) -> Duration`.
- `GitCli` implements the two new traits and `HostGit`; each method is one call of the function of the same name. The
  functions stay in `tddy-git`. An `Arc<dyn HostGit>` is given where an `Arc<dyn GitPlumbing>` is asked for: the pinned Rust
  (1.94.1) upcasts traits.
- `tddy-git` re-exports its api already; `pub use` lines for the moved items go, and callers that are wiring name the api.

### 2. Injection

| Where | Becomes |
|---|---|
| `svc_host_groups.rs`, `svc_host_builders.rs` | `installs.host_git: Option<Arc<dyn HostGit>>`, `DaemonSessionHost::with_host_git(..)`, `TestDaemon::with_host_git(..)` |
| `handler_state.rs` | `host.host_git() -> Option<Arc<dyn HostGit>>`; `launch_sessions()` and `split_sessions()` pass it on |
| `LaunchSessions`, `SplitSessions` | field `host_git: Option<Arc<dyn HostGit>>` and `fn host_git(&self) -> Result<Arc<dyn HostGit>, Status>` |
| `tddy-daemon/src/runtime/mount_host.rs` | `.with_host_git(Arc::new(tddy_git::GitCli))` beside `with_host_worktrees` |

- **Without it, what needs git is refused by name**: `FAILED_PRECONDITION`, "this session host was given no git operations".
  It is asked for before anything is written. This is the form #1635 gave `HostWorktrees`. Nothing falls back to a default.
- The one-shot opener of user shells (`set_user_shells`) stays as it is. The port takes the shell it is given.

### 3. Callers in `tddy-session-split`

| File | Uses today | Becomes |
|---|---|---|
| `service_util.rs` | `check_repo_dir_exists`; ten `shell_git::*` calls; `GitCli` (457, 602, 604); `push_branch_via_shell`; `local_branch_name`, `slugify_for_branch` | `WorktreePorts` gets `host_git: &Arc<dyn HostGit>`; `project_repo_root_for_user[_via_shell]` and `create_session_worktree_via_shell` take `&dyn UserShellGit`; the two pure rules from the api |
| `as_user_project_git.rs` | `detect_default_remote_name_via_shell`, `list_recent_remote_branches_via_shell`, `GitCli` (81, 170, 180) | the `_via_shell` functions take `&dyn UserShellGit`; the `_as_user` ones take `&Arc<dyn HostGit>`. `ProjectBranchesQuery` carries it, and `effective_remote_name_for_project_as_user`, at seven parameters, gets a parameter struct |
| `worktree_cut.rs` | builds `WorktreePorts` | `run_worktree_cut` takes `WorktreePorts` in place of `git` and `fs` |
| `workspace_session.rs` | `GitCli` (218), three calls into `service_util` | `start_workspace_session_on` takes `WorktreePorts` |

### 4. Callers in `tddy-agent-launch`

| File | Uses today | Becomes |
|---|---|---|
| `cli_session_worktree.rs` | `check_repo_dir_exists`, `ensure_home_worktree_via_shell`, `read_worktree_head_and_branch_via_shell` (2), `ensure_session_home_worktree`, `cut_base_of_worktree` (2), `branch_of_worktree`, `GitCli` (244), `setup_remote_worktree`, its budget and values, `CutBase` | `CutHost` carries `host_git`, and the functions that take `git` and `fs` take it; `ensure_session_home_worktree(HomeWorktreeCut)`, `cut_base` and `branch_of_worktree` are `GitPlumbing`'s since #1635; `TargetCheckouts`; values from the api |
| `supervised_start_checks.rs` | five `_via_shell` functions; `GitCli` (317, 349) | the `_via_shell` checks take `&dyn UserShellGit`, the rest `&Arc<dyn HostGit>`. Functions that go past seven parameters get a struct; no new `allow` |
| `orchestrator_start.rs` | `home_worktree_path`, `ensure_session_home_worktree` | api path; `GitPlumbing` |
| `svc_ensure_project_home.rs` | `GitCli` (424), `fast_forward_home_worktree` | `main_branch_ref_of` and `fast_forward_home` take `&dyn GitPlumbing` |
| `session_list_feed_ports.rs` (64, 349) | `GitCli` for the context documents | `OwnSessionLister` holds the port; the own-host listing asks `self.host_git()?` |
| `svc_pr_status_for_caller.rs` (335) | `GitCli.first_free_suffixed_branch_name` | the port |
| `cli_agent_steps/resumed_wiring.rs` (101), `svc_resume_sandboxed_cli_harness_session.rs` (74), `placement.rs` (206) | `GitCli` for the recipe resolver | the port, as a parameter of `recorded_managed_recipe` and `managed_recipe_for` |
| `cli_branch_starts.rs`, `workspace_placement.rs`, `start_cut_branch.rs`, `svc_start_session_core.rs`, `svc_start_sandboxed_cli_harness_session.rs` | call the functions above | pass the port |

### 5. Callers in `tddy-daemon-rpc`

- `crate::git_plumbing()` in `lib.rs` goes. `ProjectRpcHandler`, `WorkQueueRpcHandler`, `ExecToolRpcHandler` and `GitEnv` get
  `host_git` from `host.host_git()` in `from_host`, and refuse by name without it.
- Its 21 uses take that field: `exec_tool/base_freshness.rs` (3), `project_home/lifecycle.rs`, `work_item_git_tools/git_work.rs`
  (2), `git_work/queue_ports.rs`, `work_queue_tools/{github,queue_legs}.rs`, `work_queue/{branch_legs,branch_reads,pull_base_rpc,repoint_rpc}.rs`
  (2 each), `work_queue/{commit_flow,lineage,schedule_watch,status_stream}.rs`. Free functions there get a parameter.
  `GitEnv` is built in two places: `item_git_legs.rs` and `work_queue/land.rs`.
- `group_legs/mod.rs`: `worktree_path_for_branch`, and `member_worktree_leg.rs`: `add_worktree_for_existing_branch_on`, are
  `GitPlumbing` methods.
- `git_work/queue_ports.rs` and `project/git_key_settling.rs`: `batch_mode_ssh_command` from the api.
- `project/{entries,coordinate_handlers}.rs` pass the port to the two `as_user_project_git` functions.

### 6. Suites

They keep every assertion. A host in a suite now needs git given to it. Three kinds:

1. **The subject is the cut, the home worktree or a target checkout: the suite moves** to
   `tddy-session-lifecycle/whole/worktree-tests`, which has `tddy-git`, with `GitCli` installed by `real_worktrees/mod.rs`:
   `unified_worktree_base_acceptance`, `session_branch_conflict_acceptance`, `ensure_project_home_session_acceptance`,
   `ensure_project_home_session_replace_edges`, `target_git_key_session_acceptance`, `ssh_exec_start_acceptance`,
   `orchestrator_target_start_acceptance`, `derived_host_start_acceptance`.
2. **The suite starts a session in a repository, for another reason: it stays**, with a new fixture of `tddy-git/testing`,
   `RepoGit`. It implements `HostGit` with the `git` of the `GitProgram` it is handed: the fetch, the default base, the cut and
   reuse of a worktree, the base commit and the branch. The remaining methods panic, as those of `NoGitPlumbing` do.
3. **The suite only lists sessions, or never reaches git: it stays**, with `no_host_git()`, `NoGitPlumbing` extended by the two
   new traits.

- `DaemonSessionHost::new` is called in 57 suites of `tddy-session-lifecycle`, 13 of `tddy-daemon-rpc`, their wiring parts
  (19 and 25), nine of `tddy-daemon` and three of `tddy-telegram-control`; 88 files in all use `test_host` and its
  siblings. Those that start or list get one line, or get it from their `support/mod.rs`. `test_util` is production code
  and cannot name a fixture, so it takes none by default. Wiring parts install `GitCli`.
- Suites of `_via_shell` functions move to wiring parts, because they assert the commands `tddy-git` sends:
  `tddy-session-split/tests/supervised_worktree_ops.rs` and `tddy-daemon-rpc/tests/list_project_branches_as_user.rs` to
  `tddy-session-split/whole/wiring-tests`; `tddy-agent-launch/tests/supervised_start_checks.rs` to
  `tddy-session-lifecycle/whole/wiring-tests`.
- `cli_session_worktree.rs` (`remote_cut_tests`, `recorded_start_shell_tests`) tests private functions, so it stays, with a
  recording double of `TargetCheckouts`: it asserts the request in place of the commands. `/green` finds each command
  assertion in `tddy-git/tests/remote_checkout_acceptance.rs` first, and adds there what is missing.
- New: a start, a listing and a queue fetch on a host with no git are refused by name, and nothing is written; `GitCli`
  gives a user-shell probe and a target checkout the shell it was handed.

### 7. Manifests and docs

- `BUILD.bazel` of the three callers loses `//packages/tddy-git`; `:api` is there. `Cargo.toml` keeps `tddy-git` with a
  comment where only the api is named.
- `bazel/acceptance/`: the labels of the moved suites. `README.md` and `docs/architecture.md` of `tddy-git`.
- For `/green`: `//tools/flat-dependencies:all`; the units and suites of the three callers and of `tddy-git`; every test
  target of `tddy-session-lifecycle` and `tddy-daemon` built.

## Decisions

- **One port object, three traits.** Each caller needs plumbing, and most need the as-user half too. Three fields on every
  handler would be filled from one place with one value. A function takes only the trait it uses.
- **The as-user functions get a port, not a library part.** They hold no I/O of their own, but choose bases, retry names and
  decide what a failure means. A library takes no such decision.
- **New ports beside `GitPlumbing`, not methods of it.** `GitPlumbing` runs a `GitProgram`, blocking; these run a shell, async.
  Its other implementers would get twelve methods they cannot answer.
- **`Option` and a refusal, not a constructor argument.** `DaemonSessionHost::new` has twelve parameters. #1635 set the form.
- **A fixture that runs git, not 30 more moved suites.** Moving every suite that starts a session would take about 15,000
  lines to a second wiring part, for suites that are about something else. Risk: the fixture differs from `GitCli`. Kind 1
  keeps every suite about the cut on the real one.
- **One PR.** The three rows share the injection. The daemon-rpc step is last and is a commit of its own: if review finds the
  PR too large, P134 is restored and becomes 43b with nothing else to undo.
- **Self-review of the contract (2026-12-31):** commit 2 deletes three files. Each use of `tddy_git` that a grep finds in the
  three crates, tests included, has a line in steps 3 to 6. Not proven until `/green` compiles and runs it: the split of the
  suites between kinds 2 and 3, and the methods `RepoGit` needs.

## TODO

- [ ] Rebase onto `master` after #1637 and #1641; repeat the greps of steps 3 to 5.
- [x] Contract, api, `GitCli`, `NoGitPlumbing` as a `HostGit` (`no_host_git()`).
- [ ] `RepoGit` fixture; host injection.

### State on 2026-12-31: the foundation is done, no caller is cut

No row is cut: `guard_test` fails on exactly the three edges. What the next run has to know:

- `SplitSessions` needs no `host_git` field: none of its methods runs git, and an unused `host_git()` fails `-Dwarnings`.
- `WorktreePorts` carries `host_git`; `run_worktree_cut`, `start_workspace_session_on` and
  `start_agent_clone_session_on` take `WorktreePorts`. `no_git_operations()` is in `session-split`'s `service_util`.
- Past seven parameters: `effective_remote_name_for_project_as_user` takes a `RemoteNameQuery`; the `_via_shell` start
  checks of `agent-launch` should take one `UserShell { git, shell }` in place of `shell`.
- Sizing: 94 `session-lifecycle`, 57 `daemon-rpc`, 13 `daemon` and 3 `telegram-control` files construct hosts or test hosts.
  Which of them need `RepoGit`, and which methods it needs, is only shown by running them.
- [ ] `tddy-session-split`, `tddy-agent-launch`, then `tddy-daemon-rpc`, a commit each.
- [ ] Suites moved; refusal tests.
- [ ] `lines.py`; numbers corrected here.
- [ ] Manifests, acceptance labels, docs; guard green with the three rows gone.
