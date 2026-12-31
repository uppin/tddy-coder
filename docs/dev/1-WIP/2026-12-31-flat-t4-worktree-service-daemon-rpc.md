# flat-t4 n23d: the RPC handlers' worktree operations behind ports (#flat-t4 23d)

**Type**: Refactor
**Complexity**: 4/5
**Snapshot mode:** full

## Responsibility

- Third of four PRs that cut the seven rows #1588 restored; the first is 23b, `feature/flat-t4/worktree-service-leftovers`.
- `tddy-daemon-rpc` runs its git operations, worktree removal and clean, and sync reads through ports of the worktree api,
  and stops naming `tddy-worktree-service`, tests included.
- No behaviour changes in a daemon: every port method calls the function that is called today, with the same arguments.

## Rows cut

| Row | From | To |
|---|---|---|
| P153 | `tddy-daemon-rpc` | `tddy-worktree-service` |

P316, P37 and P256 are 23b's, P278 and P370 are 23c's, P120 is 23e's.

## Boundaries

- Classes touched: `tddy-daemon-rpc`, `tddy-worktree-service`, `tddy-session-lifecycle`, `tddy-agent-launch` (deep modules);
  `//packages/tddy-worktree-service/api:api` (interface); `tddy-worktree-service/rules` (library, made by 23b);
  `tddy-daemon` (wiring); the tests-only wiring parts of `tddy-daemon-rpc`.
- New package: `packages/tddy-daemon-rpc/whole/worktree-tests` (tests-only wiring).
- New edges: `//packages/tddy-worktree-service/api:api` -> `//packages/tddy-projects/api:api` (which does not depend on it);
  the new part -> `tddy-daemon-rpc`, `tddy-worktree-service` and what its suites already use.
- This change adds no edge from a deep module to the implementation of another, and it adds no allowlist row. No external
  crate is new.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, every proto, and how a target or another OS user is
  reached.
- Size (`lines.py`, production / tests; "after" is an estimate and includes #1633, #1634, 23b and 23c):

| Package | Now | After, about |
|---|---|---|
| `tddy-daemon-rpc` | 25,668 / 40,200 (over the limit) | 26,280 / 29,250 |
| `tddy-daemon-rpc/whole/worktree-tests` | - | 0 / 6,400 |
| `tddy-worktree-service` | 6,060 / 4,502 | 4,850 / 3,850 |
| `tddy-worktree-service:api` | 225 / 126 | 680 / 126 |

  Treatment of `tddy-daemon-rpc`: about 6,300 test lines leave it. Of its production growth about 150 lines are this PR's,
  most of them the base-sync cache, which has no other user.

## Placement

**Streak:** `#flat-t4`, node 23b, slice 3 of 4
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/worktree-service-daemon-rpc`
**Why standalone:** all it needs lands on `master` before it is implemented. The draft holds only the plan and the
contract; it is rebased onto `master` before `/green`.

## Dependencies

Landing order: **#1629, #1633, #1634, 23b, 23c, then this PR.** #1634 reshapes the same handler structs and moves nine of
the suites; 23b brings the rules, `HostWorktrees` and `GitPlumbing::{base_freshness, refresh_home}`; 23c brings
`WorktreeFiles`.

| PR | Shared files |
|---|---|
| #1629, #1633, #1634 | `families.rs`, `exec_tool.rs`, `work_queue.rs`, `exec_tool/work_item_git_tools/**`, `work_queue/{branch_reads,land,pr_status,stack_follow}.rs`, `work_queue/schedules/{evaluate,facts}.rs`, `tests/support/mod.rs` |
| #1632 (n42, draft; planned edits) | `code_navigation*.rs`, `code_session*.rs`: whichever lands second is rebased over the other's edits |
| #1620, #1625, #1628 | manifests, `exec_tool.rs`, `families.rs`, `tests/support/mod.rs`, `runtime/mount.rs` |

## Draft PR contract

- [ ] Commit 1: this changeset.
- [ ] Commit 2: `P153.json` is deleted. `guard_test` then fails on exactly that edge.
- No stubs are pushed.

## Green wave

After 23c. One lane.

## Plan

### 1. The api

The bodies stay in `tddy-worktree-service`; the signatures are those of the free functions of the same name.

```rust
pub trait WorktreeInspection: Send + Sync {
    fn clean_worktree_under_repo(&self, git: &GitProgram, repo_root: &Path, worktree_path: &Path) -> Result<(), CleanWorktreeError>;
    fn worktree_path_is_listed(&self, git: &GitProgram, repo_root: &Path, worktree_path: &Path) -> bool;
    fn list_worktree_diff_rows(&self, git: &GitProgram, main_repo: &Path) -> Vec<WorktreeDiffRow>;
    fn read_sync_state(&self, git: &GitProgram, worktree: &Path) -> Result<SyncState, WorktreeSyncError>;
    fn project_main_repo_on_host(&self, projects: &dyn ProjectStore, user_dirs: &dyn UserDirs, tddy_data_dir: &Path,
        os_user: &str, local_id: &str, project_id: &str) -> Result<PathBuf, Status>;
}
#[async_trait] pub trait RemoteKeySettling: Send + Sync {
    async fn settle_the_remote_key(&self, git: &GitProgram, gate: &dyn GitKeyGate, worktree: &Path, remote: &str,
        os_user: &str, asking: KeyAsking) -> Result<(), WorktreeSyncError>;
}
/// A worktree a caller may open code in: the caller's own project lists it.
pub trait ListedWorktrees: Send + Sync {
    fn resolve_listed_worktree(&self, session_token: &str, project_id: &str, worktree_path: &str) -> Result<PathBuf, Status>;
}
```

- `GitHostWorktrees` implements the first two, `SessionGitOpRunner` and `FilesystemSpaceProbe`. `HostWorktrees` names
  `WorktreeInspection`, `RemoteKeySettling` and `FilesystemSpaceProbe` as supertraits, so the host is given nothing more.
- `WorktreeServiceImpl` implements `ListedWorktrees`; `tddy-daemon/src/runtime/mount_entries.rs` passes it to
  `CodeNavigationServiceImpl::new` and the code-session service, which take `Arc<dyn ListedWorktrees>`. The check that
  the project lists the path stays in `WorktreeServiceImpl`.

### 2. Git operations have one way in

Today `session_git_op_runner` is `None` in a daemon and `None` means the free function. `mount_host.rs` installs
`GitHostWorktrees` with `with_session_git_op_runner`, and the three places that run an operation use the installed runner:
`project_home/port.rs`, `work_item_git_tools/git_work.rs` (438), `git_work/queue_ports.rs` (258). Without one the operation
is refused by name. The free function becomes private to its crate.

### 3. Callers in `tddy-daemon-rpc`

| File (`src/`) | What it uses now |
|---|---|
| `exec_tool/project_home/lifecycle.rs` | `remove_worktree_under_repo`, `clean_worktree_under_repo`, `project_main_repo_on_host` |
| `exec_tool/project_home/{port,daemon_home}.rs` | `ProjectWorktreeSizes`, `list_worktree_diff_rows`, `worktree_path_is_listed`, `project_main_repo_on_host`, `worktree_files` (23c) |
| `exec_tool/work_item_git_tools/group_legs/{ports,member_worktree_leg}.rs` | `FilesystemSpaceProbe`, `LOW_FREE_SPACE_BYTES` |
| `exec_tool/work_item_git_tools/git_work/queue_ports.rs` | `RemoteKeySettling` |
| `work_queue/schedules/facts.rs` | `read_sync_state` |
| `code_navigation.rs`, `code_navigation/plan.rs`, `code_session.rs`, `code_session/ask.rs` | `ListedWorktrees`, `WorktreeFiles`, the path rule of the rules library |
| `work_queue/branch_legs.rs` | the base-sync cache |

- **A removal or a clean is never skipped.** `DeleteWorktree` and `CleanWorktree` ask for the port first; without it they
  refuse by name, before anything else is done. Unknown free space without a port is a refusal too, not
  "unknown": today "unknown" lets a worktree be made.
- `base_sync_cache.rs` moves to `tddy-daemon-rpc/src/work_queue/`, with its unit suite: `branch_legs.rs` is its only user.
  The process-wide `shared()` moves as it is.
- What 23b repointed (targets, operation values, claims, key gate, pull requests) is not edited again.

### 4. Suites

They keep every assertion. To the new `whole/worktree-tests`, fixtures named with `#[path]`: `worktree_tools_acceptance`,
`disk_refresh_acceptance`, `project_home_lifecycle_tools_acceptance`, `project_home_git_tools_acceptance`,
`project_home_remote_targets_acceptance`, `project_home_session_tools_acceptance`,
`orchestrator_role_exec_tools_acceptance`, `orchestrator_reach_acceptance`, `workspace_tool_sandbox_acceptance`,
`workspace_sandbox_resume_acceptance`, `work_group_session_acceptance`. The suites #1634 moved stay where it puts them.

- `tests/support/mod.rs` loses the real port that 23b installs there; its host builder takes a hook, and the wiring part
  passes `GitHostWorktrees` and the calculator through it.
- `work_queue_schedules_rpc_acceptance` and `host_tools_acceptance` are read as staying. Before `/green` moves a suite, it
  runs the others once: one that meets a refusal moves too, and is added here. The list comes from reading, not a run.
- **New:** `DeleteWorktree`, `CleanWorktree` and a push without a port are refused, and the worktree is still there.

## Decisions

- **After #1634, not before it.** It rewrites the structs that hold these calls; planning on `master` would do it twice.
- **Supertraits of `HostWorktrees`, not more host fields**: one injection covers every worktree operation of a host.
- **`ListedWorktrees` is apart**: it is a check of the caller by the worktree service, with its own state.
- **A new wiring part**: `whole/wiring-tests` holds 9,635 test lines and #1634 adds nine suites to it.
- **The cache moves to its only user** rather than behind a port that would hide a static.
- **One PR**: P153 is gone only with the last use, and slices would edit the same structs and support file again.
- **Self-review of the contract (2026-12-31):** commit 2 deletes one row file and nothing else; every module of the crate
  that names `tddy-worktree-service` is in the table above or in 23b's path edits; the row needs no change in how a target
  or another OS user is reached.

## TODO

- [ ] Api, adapters, injection in `tddy-daemon`.
- [ ] Callers; the cache; refusals.
- [ ] Suites moved; new refusal tests; support hook.
- [ ] `lines.py`; numbers corrected here.
- [ ] `docs/architecture.md` of `tddy-daemon-rpc`, `docs/worktree-service.md`, README of the new part, `crates.json`, root
      `Cargo.toml` and `BUILD.bazel`.
- [ ] Guard green with the row gone.
