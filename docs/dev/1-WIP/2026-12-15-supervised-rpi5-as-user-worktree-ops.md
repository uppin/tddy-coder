# Changeset: As-User Worktree Operations and Daemon-Owned Child Log Config

**Status**: 1-WIP
**Date**: 2026-12-15
**PR**: [#1252](https://github.com/uppin/tddy-coder/pull/1252)
**Branch**: `feature/supervised-rpi5/as-user-worktree-ops`
**Base**: `feature/supervised-rpi5/brokered-agent-probe`
**Complexity**: Medium-High (7 — new `RemoteShell`-backed local-repo worktree module in `tddy-git`, supervised routing in `tddy-session-split` & `tddy-agent-launch`, daemon-owned child log path in `tddy-spawn`, startup wiring in `tddy-daemon`)
**Snapshot mode:** full
**Affected Packages**: `tddy-git`, `tddy-session-split`, `tddy-spawn`, `tddy-agent-launch`, `tddy-daemon`
**Related Feature Documentation**:
- [PRD-2026-12-15-supervised-rpi5-as-user-worktree-ops.md](../../ft/daemon/1-WIP/PRD-2026-12-15-supervised-rpi5-as-user-worktree-ops.md)
- [remote-managed-worktree.md](../../ft/daemon/remote-managed-worktree.md)
- [session-worktree-sync.md](../../ft/daemon/session-worktree-sync.md)

## Initial Discovery

- [2026-12-15-supervised-rpi5-as-user-worktree-ops-initial-discovery.md](./2026-12-15-supervised-rpi5-as-user-worktree-ops-initial-discovery.md)

## Prerequisites

- Depends on `n1` (`feature/supervised-rpi5/relayed-shell-io`) for `OsUserShell` `PATH` and `stderr` relaying.
- Depends on `n3` (`feature/supervised-rpi5/brokered-agent-probe`) for `WellKnownAgentSockets` resolving `os_user`'s live ssh-agent socket on supervised hosts.
- Note: `packages/tddy-session-split/Cargo.toml` will add a workspace-internal dependency on `tddy-spawn` and `tddy-remote-shell` (both already in the workspace DAG without cycles; `tddy-spawn` does not depend on `tddy-session-split`).
- No open `packages/*/docs/code-issues/` item is claimed or breached.

## Responsibility

Ensure every git and filesystem operation against `os_user`'s local project repository during session start runs **as `os_user`** on supervised hosts, and ensure `tddy-coder` child log configs are written inside daemon-owned `tddy_data_dir` rather than inside `os_user`'s repository:
1. `tddy-git::as_user_worktree`: `RemoteShell`-backed git worktree/fetch/push/inspection helpers operating on an existing `repo_root`.
2. `tddy-session-split::service_util` & `tddy-agent-launch::cli_session_worktree`: route repo existence checks, worktree creation, home worktrees, branch push, and cut inspection through `OsUserShell` when supervised and `os_user != daemon_user`.
3. `tddy-spawn::spawner`: place child log config under `<tddy_data_dir>/sessions/<session_id>/logs/` for cross-user spawns instead of `<repo_path>/tmp/logs/child/`.
4. `tddy-daemon`: install `SpawnBackendChoice` into `service_util` at startup.

## Boundaries

- **Owns**:
  - `packages/tddy-git/src/as_user_worktree.rs` (new module, re-exported from `tddy-git/src/lib.rs`)
  - `packages/tddy-session-split/src/service_util.rs` & `Cargo.toml` (`set_spawn_backend`, `project_repo_root_for_user`, supervised path in `create_session_worktree` and `push_new_branch_to_origin_if_requested`)
  - `packages/tddy-agent-launch/src/cli_session_worktree.rs` (supervised path for `project_repo_root_for_user`, `cut_session_home_worktree`, `announce_local_cut`, and `WorktreeSource::RepoPath` check)
  - `packages/tddy-spawn/src/spawner.rs` (`child_logs_base_dir` placing cross-user child log config under `tddy_data_dir`)
  - `packages/tddy-daemon/src/runtime/mount_host.rs` (calling `tddy_session_split::service_util::set_spawn_backend`)
- **Does NOT own**:
  - `tddy-supervisor` relay or `OsUserShell` internals (`n1`)
  - `tddy-host-service` probes or `WellKnownAgentSockets` (`n2`, `n3`)
  - Interactive PTY spawning (`SpawnPty`), tmux `pane_env`, or per-user CLI agent binary resolution (`n5`)

## Placement

- **Unit**: Stack `#supervised-rpi5` (`4/5`)
- **Base**: `feature/supervised-rpi5/brokered-agent-probe` (`n3`)
- **Branch**: `feature/supervised-rpi5/as-user-worktree-ops`
- **Reason**: Depends on `n1` (`OsUserShell` `PATH` + `stderr`) and `n3` (`WellKnownAgentSockets` for SSH-backed git fetches on supervised hosts).

## Dependencies

- **Depends on**:
  - `n1` (`feature/supervised-rpi5/relayed-shell-io`) — `OsUserShell` `PATH` and `stderr` (behaviour).
  - `n3` (`feature/supervised-rpi5/brokered-agent-probe`) — `WellKnownAgentSockets` discovering `os_user`'s live agent socket for `git_remote_ssh_env_for` (behaviour).
- **Depended on by**:
  - `n5` (`feature/supervised-rpi5/supervised-pty-spawn`) — linear stack ordering only (Wave 3 sibling; `n5` completes interactive CLI session launches after worktrees are cut).

## Draft PR contract

- New owned surface (`tddy-git::as_user_worktree::*`, `service_util::set_spawn_backend`, `service_util::project_repo_root_for_user`, `service_util::create_session_worktree_via_shell`, `spawner::child_logs_base_dir`) compiles and passes clippy (`cargo check -p tddy-git -p tddy-session-split -p tddy-spawn -p tddy-agent-launch -p tddy-daemon --all-targets`, `cargo clippy -p tddy-git -p tddy-session-split -p tddy-spawn -p tddy-agent-launch -p tddy-daemon -- -D warnings`).
- New production bodies carry `// TODO(as-user-worktree-ops): implement` markers until `/green`.
- Acceptance and unit tests fail strictly on the missing `as-user-worktree-ops` implementation.

## Green wave

- **Wave**: 3 (unmet behaviour dependencies in Wave 1 `n1` and Wave 2 `n3`; 0 dependents).

## Summary

Moves repo existence checks, git fetch/worktree/push/inspection, and cross-user child log config off in-process daemon filesystem/git calls onto `OsUserShell` (`RemoteShell`) and `tddy_data_dir`, allowing a supervised unprivileged daemon (`tddy`) to start sessions in `mantas`'s repositories without touching `/home/mantas` in-process.

## Background

After `clone_repo_via_supervisor` clones a repo as `mantas`, starting any session (`tddy-coder`, `claude-cli`, `cursor-cli`, `opencode-cli`) still runs `repo_root.exists()`, `git fetch`, `git worktree add`, `git push`, `CutBase::of_worktree`, and `create_child_log_config_and_streams` in-process as `tddy`. On Debian/RPi OS (`0700 /home/mantas`), every one of these fails with `EACCES` or `git` dubious-ownership errors.

## Scope

1. `packages/tddy-git/src/as_user_worktree.rs`:
   - Implement `RemoteShell`-backed equivalents of local git worktree operations on an existing `repo_root`: repo existence check, default base ref resolution, fetch, existing worktree lookup (`git worktree list --porcelain`), `git worktree add` (new branch with collision retry, existing branch, detached home worktree), `git push -u`, and HEAD commit/branch reading.
2. `packages/tddy-session-split/src/service_util.rs`:
   - Add `set_spawn_backend(SpawnBackendChoice)` (`OnceLock`) and `project_repo_root_for_user(project, os_user)` (async, checks via `OsUserShell` when supervised and `os_user != daemon_user`, otherwise `project_repo_root`).
   - Add `create_session_worktree_via_shell(shell, repo_root, session_dir, base_ref)` and route `create_session_worktree` + `push_new_branch_to_origin_if_requested` through `OsUserShell::new(os_user, backend).with_agent_socket(...)` when supervised and `os_user != daemon_user`.
3. `packages/tddy-agent-launch/src/cli_session_worktree.rs` (and other `project_repo_root` callers in `tddy-agent-launch` / `tddy-session-split`):
   - Use `project_repo_root_for_user` and route `cut_session_home_worktree`, `announce_local_cut`, and `WorktreeSource::RepoPath` verification through `OsUserShell` when supervised and `os_user != daemon_user`.
4. `packages/tddy-spawn/src/spawner.rs`:
   - Add `child_logs_base_dir(tddy_data_dir, repo_path, session_id, same_user: bool) -> PathBuf`: returns `repo_path.join("tmp").join("logs")` when `same_user` is true, and `unified_session_dir_path(tddy_data_dir, session_id).join("logs")` when `same_user` is false, so cross-user spawns never write into `os_user`'s repository.
5. `packages/tddy-daemon/src/runtime/mount_host.rs`:
   - Call `tddy_session_split::service_util::set_spawn_backend(self.options.spawn_backend.clone())` at daemon startup.

## Technical Changes

### State A (After `n3`)
- `service_util::project_repo_root` calls `repo_root.exists()` as `tddy`.
- `service_util::create_session_worktree` and `push_new_branch_to_origin_if_requested` run `tddy_core::setup_worktree_for_session_...` and `git push` in-process as `tddy`.
- `cli_session_worktree.rs` runs `ensure_session_home_worktree`, `CutBase::of_worktree`, `branch_of_worktree`, and `fs.canonicalize` in-process as `tddy`.
- `spawner::create_child_log_config_and_streams` always creates `<repo_path>/tmp/logs/child`.

### State B (Target after `/green`)
- Supervised cross-user sessions check `repo_root`, cut/reuse worktrees, push new branches, and read HEAD/branch through `OsUserShell` (`tddy-git::as_user_worktree`), with `SSH_AUTH_SOCK` from `WellKnownAgentSockets`.
- Cross-user `plan_session_child_on` writes child log config under `<tddy_data_dir>/sessions/<session_id>/logs/`.
- Same-user and unsupervised sessions keep existing direct code paths untouched.

### Delta
- `packages/tddy-git/src/as_user_worktree.rs` (new)
- `packages/tddy-git/src/lib.rs`
- `packages/tddy-session-split/Cargo.toml`
- `packages/tddy-session-split/src/service_util.rs`
- `packages/tddy-agent-launch/src/cli_session_worktree.rs`
- `packages/tddy-agent-launch/src/{svc_start_session_core.rs,start_cut_branch.rs,orchestrator_start.rs,svc_pr_status_for_caller.rs}`
- `packages/tddy-session-split/src/workspace_session.rs`
- `packages/tddy-spawn/src/spawner.rs`
- `packages/tddy-daemon/src/runtime/mount_host.rs`

## Implementation Milestones

Numbered green steps for `/green`:
1. Implement all `RemoteShell`-backed local-repo worktree operations in `packages/tddy-git/src/as_user_worktree.rs`.
2. Implement `set_spawn_backend`, `project_repo_root_for_user`, `create_session_worktree_via_shell`, and supervised cross-user dispatch in `packages/tddy-session-split/src/service_util.rs` (and update `workspace_session.rs`).
3. Update `packages/tddy-agent-launch/src/cli_session_worktree.rs` (and sibling `project_repo_root` callers in `tddy-agent-launch`) to use `project_repo_root_for_user` and shell-backed home-worktree / `announce_local_cut` / `RepoPath` verification when supervised cross-user.
4. Implement `child_logs_base_dir` in `packages/tddy-spawn/src/spawner.rs` so cross-user spawns place child log config under `<tddy_data_dir>/sessions/<session_id>/logs/` instead of `<repo_path>/tmp/logs/child/`.
5. Wire `tddy_session_split::service_util::set_spawn_backend` in `packages/tddy-daemon/src/runtime/mount_host.rs`.
6. Run scoped verification: `./test -p tddy-git -p tddy-session-split -p tddy-spawn -p tddy-agent-launch -p tddy-daemon` and `cargo clippy -p tddy-git -p tddy-session-split -p tddy-spawn -p tddy-agent-launch -p tddy-daemon -- -D warnings`.

## Testing Plan

- **Acceptance tests**:
  1. `packages/tddy-git/tests/as_user_worktree.rs`:
     - Using a `RemoteShell` running commands against a real temporary git repo (simulating `OsUserShell` without direct in-process git calls from the caller), verifies `check_repo_dir_exists`, `resolve_default_base_ref_via_shell`, `fetch_ref_via_shell`, `create_worktree_via_shell` (including branch collision suffix), `find_existing_worktree_for_branch_via_shell`, `push_branch_via_shell`, and `read_worktree_head_and_branch_via_shell`.
  2. `packages/tddy-session-split/tests/supervised_worktree_ops.rs`:
     - `create_session_worktree_via_shell` reads/writes `changeset.yaml` in `session_dir` while performing every git operation through the injected `RemoteShell`, recording `worktree`, `branch`, `repo_path`, and `effective_worktree_integration_base_ref`.
     - `project_repo_root_for_user_via_shell` accepts an existing directory reported by the shell even when not present on the daemon's own path, and rejects a missing directory with `INVALID_ARGUMENT`.
  3. `packages/tddy-spawn/tests/cross_user_child_logs.rs`:
     - `child_logs_base_dir` / `plan_session_child_on` places child log config under `<tddy_data_dir>/sessions/<session_id>/logs` for cross-user spawns and never touches `<repo_path>/tmp/logs`.
- **Unit tests**:
  - `tddy-git/src/as_user_worktree.rs`: POSIX shell quoting, porcelain worktree parser, branch collision suffix loop.
  - `tddy-spawn/src/spawner.rs`: `child_logs_base_dir` for `same_user = true` vs `same_user = false`.

## Acceptance Tests

Auto-approved by operator (2026-12-15) and verified failing on missing `as-user-worktree-ops` implementation:
1. `packages/tddy-git/tests/as_user_worktree.rs:116` — `as_user_worktree_lifecycle_checks_repo_cuts_worktree_and_reads_head_through_remote_shell` (fails: `as-user repo existence check not implemented`)
2. `packages/tddy-session-split/tests/supervised_worktree_ops.rs:68` — `project_repo_root_for_user_via_shell_accepts_a_path_only_the_shell_can_stat` (fails: `Status { code: Unimplemented, message: "project_repo_root_for_user_via_shell not implemented" }`)
3. `packages/tddy-session-split/tests/supervised_worktree_ops.rs:88` — `create_session_worktree_via_shell_records_worktree_and_branch_in_changeset` (fails: `Status { code: Unimplemented, message: "create_session_worktree_via_shell not implemented" }`)
4. `packages/tddy-spawn/tests/cross_user_child_logs.rs:10` — `cross_user_spawn_places_child_logs_under_tddy_data_dir_instead_of_repo` (fails: `left: "/home/mantas/repos/demo/tmp/logs", right: "/var/lib/tddy/sessions/01a2-session/logs"`)

## TODO

- [x] Discovery complete and persisted
- [x] Scope & API boundaries defined
- [x] Deferred-work & code-issues cross-check completed
- [x] PRD drafted
- [x] Owned API surface published (Pass 2 step 6d)
- [x] Acceptance tests written, reviewed by operator, and confirmed failing (Pass 2 step 6e)
- [x] Unit/integration tests written and confirmed failing (Pass 2 step 6f)
- [ ] Implementation complete and scoped tests green (`/green`)
- [ ] Validation & PR wrap (`/pr-wrap`)
