# flat-t4 n23b: worktree size, clear and removal behind ports (#flat-t4 23b)

**Type**: Refactor
**Complexity**: 4/5
**Snapshot mode:** full

## Responsibility

- First of four PRs that cut the seven rows #1588 restored. It takes the rows behind disk size, clear and removal.
- `tddy-session-lifecycle`, `tddy-agent-launch` and `tddy-session-activity` stop naming `tddy-worktree-service`, tests
  included. They name its api, a new library of its rules, and `GitPlumbing`.
- `tddy-worktree-service` implements the ports and `tddy-daemon` installs them on `DaemonSessionHost`.
- No behaviour changes in a daemon: every port method calls the function that is called today, with the same arguments.

## Rows cut

| Row | From | To |
|---|---|---|
| P316 | `tddy-session-lifecycle` | `tddy-worktree-service` |
| P37 | `tddy-agent-launch` | `tddy-worktree-service` |
| P256 | `tddy-session-activity` | `tddy-worktree-service` |

The other four rows, each in a PR planned now:

| PR | Branch | Rows |
|---|---|---|
| 23c | `feature/flat-t4/worktree-service-files-port` | P278 `tddy-session-files`, P370 `tddy-tool-engine` |
| 23d | `feature/flat-t4/worktree-service-daemon-rpc` | P153 `tddy-daemon-rpc` |
| 23e | `feature/flat-t4/worktree-service-room-git` | P120 `tddy-daemon-livekit` |

## Boundaries

- Classes touched: `tddy-worktree-service`, `tddy-session-lifecycle`, `tddy-agent-launch`, `tddy-session-activity`,
  `tddy-session-split`, `tddy-tool-engine`, `tddy-daemon-rpc`, `tddy-git` (deep modules); `tddy-git/contract` (contract);
  `tddy-git/testing` (library for tests); `//packages/tddy-worktree-service/api:api` (interface); `tddy-daemon` (wiring);
  the tests-only wiring parts named below.
- New packages: `packages/tddy-worktree-service/rules` (library, crate `tddy_worktree_service_rules`) and
  `packages/tddy-session-lifecycle/whole/worktree-tests` (tests-only wiring).
- New edges:
  - `tddy-worktree-service/rules` -> `tddy-fs/contract`, `tddy-rpc`; external crates `anyhow`, `chrono`, `log` (all in the
    workspace already). It names no interface and no deep module;
  - `//packages/tddy-worktree-service/api:api` -> `tddy-worktree-service/rules`, `tddy-daemon-extensions`,
    `tddy-fs/contract`, `tddy-git-exec/contract`, and the interfaces `tddy-daemon-kernel/api`, `tddy-github-inbox/api`,
    `tddy-ssh-key/api`, `tddy-changeset/api`. None of these may depend on this api: check it before the first compile;
  - the three callers, `tddy-tool-engine` and `tddy-daemon-rpc` -> the api and the rules;
  - `whole/worktree-tests` -> `tddy-session-lifecycle`, `tddy-worktree-service` and what its suites already use.
- This change adds no edge from a deep module to the implementation of another, and it adds no allowlist row. No external
  crate is new to the workspace.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, every proto, and how a target or another OS user is
  reached. The ports take the `&dyn RemoteShell` the caller resolves today.
- Size (`lines.py`, production / tests; "after" is an estimate):

| Package | Now | After, about |
|---|---|---|
| `tddy-worktree-service` | 6,060 / 4,502 | 5,000 / 4,000 |
| `tddy-worktree-service:api` | 225 / 126 | 560 / 126 |
| `tddy-worktree-service/rules` | - | 750 / 420 |
| `tddy-git` | 2,184 / 1,539 | 2,480 / 1,900 |
| `tddy-git/contract` | 201 / 0 | 330 / 0 |
| `tddy-session-lifecycle` | 20,087 / 44,916 (over the limit) | 20,120 / 39,400 |
| `tddy-session-lifecycle/whole/worktree-tests` | - | 0 / 5,600 |
| `tddy-agent-launch` | 36,145 / 20,991 (over the limit) | 36,150 / 20,700 |
| `tddy-session-activity` | 11,315 / 11,692 (over the limit) | 11,320 / 11,620 |

  Treatment of the three packages over the limit: this PR moves about 5,900 test lines out of them and puts no new
  behaviour in. What they gain is the injection, about 40 lines in all. Splitting them is not this node's work.

## Placement

**Streak:** `#flat-t4`, node 23b, slice 1 of 4
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/worktree-service-leftovers`
**Why standalone:** what it needs lands on `master` first. The draft holds only the plan and the contract; it is rebased
onto `master` before `/green`.

## Dependencies

Landing order: **#1629, #1633, #1634, then 23b, 23c, 23d.** 23e needs only 23b and may land any time after it.

| PR | Shared files |
|---|---|
| #1629 (n41, draft) | `handler_state.rs`, `svc_trunk_watch_wiring.rs`, `svc_host_groups.rs`, `runtime/mount*.rs`, `exec_tool.rs`; `with_trunk_watch` gets a fourth argument |
| #1633 (n72, draft) | `launch_ports.rs`, lifecycle `lib.rs`, `svc_agent_host_ports.rs`, `test_util.rs` |
| #1634 (n72b, draft) | the daemon-rpc files whose paths this PR edits; the suites it moves to `whole/wiring-tests` |
| #1632 (n42, draft) | `tddy-daemon-rpc` `code_navigation*.rs`, `code_session*.rs`: only the api path of a stream here |
| #1620, #1625, #1628, #1631 | manifests and `runtime/mount*.rs`; textual only, as far as their file lists show |
| n43 git-callers (no PR yet) | `GitPlumbing`: it gets six methods here, which n43 injects with the rest |

The user is changing how the daemon, the supervisor and the per-user services are spawned, and the SSH and Coder
protocol. Nothing here moves or edits those items.

## Draft PR contract

- [ ] Commit 1: this changeset.
- [ ] Commit 2: `P316.json`, `P37.json` and `P256.json` are deleted. `guard_test` then fails on exactly those three edges.
- No stubs are pushed.

## Green wave

After #1629, #1633 and #1634. One lane; the steps below compile one after the other.

## Plan

### 1. `tddy-worktree-service/rules`, a library

Moved as they are, with their unit tests, unless a change is named. Files reached only through `&dyn Fs`, as in
`tddy-session-worktree/head`.

| Module | Items |
|---|---|
| `session_target` | the whole file: `CodebaseHalf`, `TargetRecord`, `HomeCaller`, `SessionTarget`, `SessionTargetError`, `resolve_session_target` |
| `session_git_ops` | `ResetMode`, `GitOp`, `PushIdentity` (its redacting `Debug` included), `GitOpOutcome`, `GitOpError`, `requires_inactive_target` |
| `removed_marker` | `WORKTREE_REMOVED_MARKER`, `record_worktree_removed_on`, `worktree_removal_recorded_on`, `clear_worktree_removed_on` |
| `removal` | `RemoveWorktreeError`, `CleanWorktreeError`, `path_is_present_on` |
| `loss` | `WorktreeLoss`, `SyncStatus`, `CommitLine`, `DirtyChange`, `DirtyFile`, `SyncState`, `WorktreeSyncError` |
| `sizes` | `WorktreeSizeStatus`, `WorktreeSizeState`, `WorktreeDiffRow`, `WorktreeSnapshotRow`, `WorktreeNumstat`, `projects_stats_cache_root` |
| `branch_owner` | `SessionClaim`, `SessionListing`, `find_session_owning_branch` (changed, below) |
| `primary_checkout_claim` | `SessionClaim`, `SessionListing`, `primary_checkout_holder` (changed, below), `refusal` |
| `pack_execution` | `PackExecution`, `pack_execution_for_session` |

Two signatures change, because a library may not name the changeset, project and kernel interfaces:

```rust
pub trait SessionListing: Send + Sync {                       // branch_owner
    fn sessions_under(&self, sessions_base: &Path) -> anyhow::Result<Vec<SessionClaim>>;
    /// The branch the session's changeset records; `None` when it records none or cannot be read.
    fn recorded_branch(&self, sessions_base: &Path, session_id: &str) -> Option<String>;
}
pub fn find_session_owning_branch(listing: &dyn SessionListing, sessions_base: &Path, branch: &str)
    -> anyhow::Result<Option<SessionClaim>>;
pub fn primary_checkout_holder(fs: &dyn Fs, main_repo_paths: &[&Path], is_live: &dyn Fn(&str) -> bool,
    listing: &dyn SessionListing, path: &Path) -> Option<SessionClaim>;
```

`DaemonSessionListing` (`tddy-session-activity/src/session_reader.rs`) is the only implementer of the first and reads the
changeset as the function does today, an unreadable one skipped. Its callers drop the `fs` argument: `svc_pr_status_for_caller.rs`,
`work_queue/{branch_reads,pull_base_rpc}.rs`, `runtime/telegram_ports.rs`, the Telegram wiring support, `branch_owner_unit.rs`.

### 2. `GitPlumbing` gets the home worktree and the cut's base

`home_worktree.rs` and `base_freshness.rs` move whole to `tddy-git`, beside `as_user_worktree`, which already holds the
same operations through a shell. Values (`HomeWorktreeError`, `BaseFreshness`, `RefreshRefusal`, `CutBase`, the two
`CUT_BASE_*_ARGS`) and the three path functions (`home_worktree_path`, `session_home_worktree_path`,
`session_home_worktrees_root`) go to `tddy-git/contract`; `tddy-git/api` offers them as it offers `worktree_dir`.

```rust
pub struct HomeWorktreeCut<'a> {
    pub main_repo: &'a Path, pub worktrees_root: &'a Path,
    pub project_id: &'a str, pub session_id: &'a str, pub main_branch_ref: &'a str,
}
// on GitPlumbing
fn ensure_session_home_worktree(&self, git: &GitProgram, fs: &dyn Fs, cut: HomeWorktreeCut<'_>) -> Result<PathBuf, HomeWorktreeError>;
fn fast_forward_home_worktree(&self, git: &GitProgram, home: &Path, main_branch_ref: &str) -> Result<(), HomeWorktreeError>;
fn cut_base(&self, git: &GitProgram, worktree: &Path) -> Result<CutBase, String>;
fn branch_of_worktree(&self, git: &GitProgram, worktree: &Path) -> Result<String, String>;
fn base_freshness(&self, git: &GitProgram, home: &Path, trunk_ref: &str) -> Result<BaseFreshness, String>;
fn refresh_home(&self, git: &GitProgram, home: &Path, trunk_ref: &str) -> Result<BaseFreshness, RefreshRefusal>;
```

- `GitCli` implements them; `NoGitPlumbing` panics on them, as on the rest.
- `tddy-agent-launch` calls them on `tddy_git::GitCli`, which `cli_session_worktree.rs` already passes to
  `effective_integration_base_ref_for_project`: `cli_session_worktree.rs` (275, 305, 386, 417, 580),
  `orchestrator_start.rs`, `svc_ensure_project_home.rs`. This is one more use behind the existing row P16; n43 cuts it.
- `tddy-daemon-rpc` calls `base_freshness` and `refresh_home` on its `git_plumbing()`.
- `ensure_home_worktree_on` (the legacy shared home) stays a function of `tddy-git`; only tests call it from outside.
- `cut_base_acceptance.rs` and `base_freshness_acceptance.rs` move to `tddy-git/tests`.

### 3. The api

`session_pull_requests`: `PullRequestSite`, `SessionPullRequests`, `PullRequestSummary`, and the two functions over them,
`pull_request_summary` and `apply_cached_pull_request`. `git_key_gate`: `KeyAsking`, `GitKeyGate`. `session_git_ops`:
`SessionGitOpRunner`. `target_shells`: `TargetShells`. `remote_git`: `UserResolver`, `ProjectsDirResolver`,
`SessionsBaseResolver`, `PackExecutionContext`, `PackExecutionResolver`. All with the signatures they have today.

New, in `host_worktrees`:

```rust
pub trait LocalWorktreeRemoval: Send + Sync {
    fn remove_worktree_under_repo(&self, git: &GitProgram, repo_root: &Path, worktree_path: &Path) -> Result<(), RemoveWorktreeError>;
    fn force_remove_worktree_under_repo(&self, git: &GitProgram, fs: &dyn Fs, repo_root: &Path, worktree_path: &Path) -> Result<(), RemoveWorktreeError>;
    fn release_bazel_cache_on_this_host(&self, worktree: &Path);
}
#[async_trait] pub trait TargetWorktreeRemoval: Send + Sync {
    async fn target_path_is_present(&self, shell: &dyn RemoteShell, path: &str) -> Result<bool, Status>;
    async fn force_remove_worktree_via_shell(&self, shell: &dyn RemoteShell, repo: &str, worktree: &str) -> Result<(), Status>;
    async fn remove_target_worktree(&self, shell: &dyn RemoteShell, worktree: &str) -> Result<(), Status>;
}
#[async_trait] pub trait WorktreeLossReads: Send + Sync {
    fn read_local_worktree_loss(&self, git: &GitProgram, worktree: &Path, base: Option<&str>) -> Result<WorktreeLoss, WorktreeSyncError>;
    async fn read_target_worktree_loss(&self, shell: &dyn RemoteShell, worktree: &str, base: Option<&str>) -> Result<WorktreeLoss, Status>;
}
pub trait WorktreeMeasurement: Send + Sync {
    fn snapshot_worktree_within(&self, git: &GitProgram, worktree_root: &Path, budget: Duration) -> WorktreeSnapshot;
}
/// What a session host asks of worktrees, given as one object.
pub trait HostWorktrees: SessionWorktreeRemoval + LocalWorktreeRemoval + TargetWorktreeRemoval + WorktreeLossReads + WorktreeMeasurement {}

#[async_trait] pub trait ProjectWorktreeSizes: Send + Sync {
    fn project_worktree_snapshot(&self, git: &GitProgram, main_repo: &Path, project_id: &str) -> Vec<WorktreeSnapshotRow>;
    async fn enqueue(&self, project_id: &str, path: &Path);
}
```

`tddy-worktree-service` implements `HostWorktrees` on a unit struct `GitHostWorktrees`, which takes the place of
`ShellSessionWorktreeRemoval`, and `ProjectWorktreeSizes` on `WorktreeSizeCalculator`. Nothing is re-exported at an old
path: every caller names the api, the rules or `tddy-git/api`.

### 4. Injection, and what happens without it

- `DaemonSessionHost::with_host_worktrees(Arc<dyn HostWorktrees>)`, installed in `tddy-daemon/src/runtime/mount_host.rs`;
  handed on by `handler_state.rs` to `LaunchSessions` (`launch_ports.rs`) and `SplitSessions`. The field is an `Option`
  with no default, as `conversation_worktrees` is. One accessor on each holder answers the port or
  `failed_precondition("this daemon was given no worktree operations, so <what> was not done")`.
- **A removal is never skipped without a port.** `delete_session_directory_on` and `AsUserDeletion` take
  `worktrees: Option<&dyn HostWorktrees>`. When the session records a worktree of its own and there is no port, the
  delete is refused before anything is removed, the session directory included. `delete_session_at_session_coordinate`
  asks first, before it ends a process or calls a peer. A close reports the step as failed, in the same words, and
  records no `worktree-removed` marker. A session without a worktree is deleted as today.
- A removal the port attempted and failed keeps today's handling at each site (a warning, or a failed step).
- `with_worktree_size_calculator` takes `Arc<dyn ProjectWorktreeSizes>`. `build_host_stores` no longer builds a
  calculator of its own: `mount_host.rs` always replaces it. Without one, `ListWorktrees`, `GetWorktree` and
  `RefreshWorktreeDiskUsage` refuse by name; they never report "no size".
- `GetWorktreeSnapshot` without the port is a named refusal, not an empty snapshot.

### 5. Callers

- **`tddy-session-lifecycle`**: `connection_service.rs`, `handler_state.rs` (293), `local_exec_tools` not touched,
  `svc_host_builders.rs`, `svc_host_builders/{stores,svc_git_port_builders}.rs`, `svc_host_groups.rs`,
  `svc_git_key_gate_wiring.rs`, `svc_agent_host_ports.rs`, `svc_trunk_watch_wiring.rs`, `svc_activity_ports.rs`,
  `svc_session_agent_ports/svc_peer_routed_session_agents.rs`, `svc_session_files_ports/svc_peer_routed_session_files.rs`,
  `svc_close_session.rs`, `svc_close_session/{close_plan,close_task,close_tabs,worktree_reads}.rs`,
  `svc_reattach_live_tmux_tabs.rs`, `agent_activity_unit_tests.rs`. `lib.rs` drops its six re-exported modules;
  `tddy-daemon/src/runtime/{mount,mount/workspace_roots,mount_entries}.rs` name the crate.
- **`tddy-agent-launch`**: the files of step 2, `harness_from_spec.rs` and its unit tests, `opencode_cli_spawn.rs`,
  `svc_start_sandboxed_cli_harness_session.rs`, `session_coordinate_handlers.rs`, `session_list_feed_ports.rs`,
  `claude_cli_tmux.rs`, `svc_signal_delete_session.rs` and `target_records.rs`, `workspace_branch_start.rs`,
  `supervised_start_checks.rs`, `svc_pr_status_for_caller.rs`, `target_shells.rs`, `launch_ports.rs`.
- **`tddy-session-activity`**: `service.rs`, `service/{conversation_replay,rpc,usage_pollers}.rs`, `session_reader.rs`,
  `session_list_enrichment.rs`, `remote_git_pack_execution.rs`, `session_deletion.rs`, `session_deletion/worktree_cleanup.rs`.
- **`tddy-session-split`**: `as_user_session_deletion.rs`, `split_ports.rs`, `svc_start_sandboxed_codebase_session.rs`.
- **Path edits only**, in a commit of their own: `tddy-tool-engine` and `tddy-daemon-rpc` where they name an item that
  moved, and `tddy-daemon`, `tddy-telegram-control/whole/wiring-tests`. Their rows stay until 23c and 23d.

### 6. Suites

They keep every assertion. What names or runs the real operations moves:

- To the new `tddy-session-lifecycle/whole/worktree-tests`: `close_session`, `close_target_session`,
  `coder_target_session_acceptance`, `delete_session`, `workspace_session_deletion_acceptance`,
  `orchestrator_session_acceptance`, `remote_hooks_session_acceptance`, `remote_target_session_acceptance`. Fixtures stay
  and are named with `#[path]`. The `host-tools` entries move with them.
- `remote_target_tmux_reconnect/mod.rs` writes the marker through the rules and stays.
- The three unit tests of `worktree_reads.rs` assert the exact commands of the real operations through a scripted shell;
  they become a suite of `tddy-worktree-service/whole/wiring-tests` over `GitHostWorktrees`, and `worktree_reads.rs` keeps
  tests of its own branches (reappeared, gone, unreadable) with a scripted port.
- `tddy-agent-launch/tests/supervised_delete_worktree.rs` -> `tddy-worktree-service/whole/wiring-tests`; it names nothing of
  `tddy-agent-launch`.
- `tddy-session-activity/tests/bazel_cache_release_acceptance.rs` -> `tddy-session-activity/whole/wiring-tests`.
- `tddy-daemon-rpc/tests/support/mod.rs` installs the real port and calculator; P153 still allows it until 23d.
- **New:** a delete with a recorded worktree and no port is refused and leaves the directory, the worktree and its marker
  alone (session-activity, session-split, and once through the host); a close without a port reports the failed step.
- Before `/green` moves a suite, it runs each other suite of the three packages once: one that then meets the refusal
  moves too, and is added here. The list comes from reading, not from a run.

## Decisions

- **Three rows in one PR.** They share the deletion chain (`tddy-session-activity` deletes, `tddy-session-split` routes,
  `tddy-agent-launch` calls, `tddy-session-lifecycle` holds the port). Slicing them would change
  `delete_session_directory_on` and `AsUserDeletion` twice. Alternative considered: P37 apart; it needs the same host field.
- **Home worktrees and the cut's base go behind `GitPlumbing`, not behind a host port.** Every local worktree start reads
  the cut's base. Behind a host port, dozens of suites would need the real adapter or a double. `GitPlumbing` is the
  port n43 injects anyway, and `tddy-git` holds the shell counterparts already.
- **A library for the rules**, so that callers get a path change instead of a port where no process is started.
- **One port object of several traits**, injected once, as in #1634.
- **`Option` with a named refusal, not a constructor argument**: 154 test sites build the host and most never remove a
  worktree. The cost is a refusal at run time where a compile error would be possible.
- **Two functions stay in the api**: `pull_request_summary` and `apply_cached_pull_request` read only the api's own ports
  and keep no state, as `parse_df_portable` there. A library could not name those ports.
- **The host's default size calculator goes.** It counted walks nobody else could see, and hid a missing injection.
- **Self-review of the contract (2026-12-31):** the three row files are the only files commit 2 deletes; every use of the
  crate in the three packages, tests included, has a line above; no row here needs a change in how a remote target or
  another OS user is reached.

## TODO

- [ ] Rules library, api, `GitPlumbing` methods, adapters.
- [ ] Callers, injection, refusals; path edits in a commit of their own.
- [ ] Suites moved; new refusal tests.
- [ ] `lines.py` for the packages above; numbers corrected here.
- [ ] `tddy-worktree-service/docs/worktree-service.md`, `tddy-session-activity/docs/session-catalog.md`, the READMEs of the
      two new packages, `crates.json`, root `Cargo.toml` and `BUILD.bazel`.
- [ ] Guard green with the three rows gone.
