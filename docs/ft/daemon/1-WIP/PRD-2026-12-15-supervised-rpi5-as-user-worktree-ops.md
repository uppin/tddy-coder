# PRD: As-User Worktree Operations and Daemon-Owned Child Log Config

**Status**: Draft (`1-WIP`)
**Date**: 2026-12-15
**Product Area**: `daemon`
**Related Changeset**: [2026-12-15-supervised-rpi5-as-user-worktree-ops.md](../../../dev/1-WIP/2026-12-15-supervised-rpi5-as-user-worktree-ops.md)
**Streak**: `#supervised-rpi5` (`4/5`)

## Problem

On a default supervised install (`DAEMON_USER=tddy` != mapped `os_user=mantas`), `clone_repo_via_supervisor` clones the repository into `/home/mantas/repos/<repo>` owned by `mantas:mantas` inside `/home/mantas` (mode `0700` on Debian/RPi OS Bookworm). Immediately afterwards, starting any session against that project fails at four in-process steps executed as `tddy`:

1. **`service_util::project_repo_root` (`packages/tddy-session-split/src/service_util.rs:69`)** calls `repo_root.exists()` as `tddy`, returning `false` on `0700 /home/mantas` and failing with `INVALID_ARGUMENT: project main repo path does not exist`.
2. **`service_util::create_session_worktree` (`service_util.rs:226`)** and **`push_new_branch_to_origin_if_requested` (`service_util.rs:318`)** run `git fetch`, `git rev-parse`, `git worktree list`, `git worktree add`, and `git push` in-process as `tddy`, failing with `EACCES` traversing `/home/mantas`, `git` dubious-ownership errors, `EACCES` connecting to `mantas`'s `/run/user/<uid>` ssh-agent, and `EACCES` writing `.git/worktrees` / `.worktrees`.
3. **`cli_session_worktree.rs`** (`cut_session_home_worktree`, `announce_local_cut`, `WorktreeSource::RepoPath`) inspects `repo_root` and runs `git` in-process as `tddy`.
4. **`spawner::create_child_log_config_and_streams` (`packages/tddy-spawn/src/spawner.rs:320`)** writes `<repo_path>/tmp/logs/child/<session_id>.yaml` in-process as `tddy`, failing with `EACCES` inside `mantas`'s repository.

## Goals

- Execute repository existence checks, default base-ref resolution, `git fetch`, `git worktree add` (and reuse / detached home worktree), `git push`, and worktree branch/base inspection **as `os_user`** through `OsUserShell` (via `tddy-supervisor` with `os_user`'s settled `SSH_AUTH_SOCK`) whenever the daemon is supervised and `os_user != daemon_user`.
- Keep changeset reads/writes in the daemon-owned `session_dir` unchanged, and keep same-user / unsupervised local git calls unchanged.
- Write spawned `tddy-coder` child log configuration and streams under the daemon-owned `tddy_data_dir` (`<tddy_data_dir>/sessions/<session_id>/logs/`) rather than `<repo_path>/tmp/logs/child/` when `os_user != daemon_user` (so `tddy` never needs write permission inside `os_user`'s repository).

## Non-Goals

- Changing remote target checkouts (`tddy-git::remote_checkout`, SSH/Coder hosts).
- Brokering interactive PTY sessions (`#supervised-rpi5 5/5`).

## Requirements

1. **Shell-backed local-repository worktree operations (`tddy-git::as_user_worktree`)**:
   - Provide `RemoteShell`-backed operations operating on an existing `repo_root`:
     - `check_repo_dir_exists(shell, repo_root) -> Result<bool, String>`
     - `resolve_default_base_ref_via_shell(shell, repo_root) -> Result<String, String>`
     - `fetch_ref_via_shell(shell, repo_root, ref_spec) -> Result<(), String>`
     - `find_existing_worktree_for_branch_via_shell(shell, repo_root, branch) -> Result<Option<PathBuf>, String>`
     - `create_worktree_via_shell(shell, repo_root, worktree_name, branch, base_ref) -> Result<(PathBuf, String), String>`
     - `add_worktree_for_existing_branch_via_shell(shell, repo_root, worktree_name, branch) -> Result<PathBuf, String>`
     - `ensure_home_worktree_via_shell(shell, repo_root, project_id, session_id, trunk_ref) -> Result<PathBuf, String>`
     - `push_branch_via_shell(shell, worktree_path, remote, branch) -> Result<(), String>`
     - `read_worktree_head_and_branch_via_shell(shell, worktree_path) -> Result<(String, String), String>`
   - All paths/refs are POSIX single-quoted; `GIT_TERMINAL_PROMPT=0` is set on network operations; git stderr is preserved verbatim in errors.
2. **Supervised routing in `tddy-session-split::service_util` and `tddy-agent-launch::cli_session_worktree`**:
   - Register the daemon's `SpawnBackendChoice` once at daemon startup (`service_util::set_spawn_backend`, matching `tmux::set_user_runner` and `ssh_agent::set_user_runner`).
   - When supervised and `os_user != daemon_user`, `project_repo_root_for_user`, `create_session_worktree`, `push_new_branch_to_origin_if_requested`, `cut_session_home_worktree`, and `announce_local_cut` run through `OsUserShell::new(os_user, backend)` (with `with_agent_socket` from `WellKnownAgentSockets` when present).
   - Unsupervised or same-user calls keep the existing direct `tddy-session-worktree` path unchanged.
3. **Daemon-owned child log config (`tddy-spawn::spawner`)**:
   - When `target` differs from the daemon's own effective uid (cross-user supervised spawn), `create_child_log_config_and_streams` places `<session_id>.yaml` and child log streams under `<tddy_data_dir>/sessions/<session_id>/logs/` (readable by the target user) instead of `<repo_path>/tmp/logs/child/`.

## Acceptance Criteria

- Driving `tddy-git::as_user_worktree` through a `RemoteShell` (`InMemoryShell` / `OsUserShell`) against a repository verifies existence, fetches, cuts a new branch worktree (with collision retry), reuses an existing branch worktree, pushes to a remote, and reads HEAD/branch without any in-process filesystem access to `repo_root`.
- `project_repo_root_for_user` succeeds via a shell check even when `repo_root` is unreadable by the daemon process, and returns `INVALID_ARGUMENT` when the shell reports it does not exist.
- `plan_session_child_on` for a cross-user target writes child log config under `<tddy_data_dir>/sessions/<session_id>/logs/` and never creates or writes under `<repo_path>/tmp/logs/`.
