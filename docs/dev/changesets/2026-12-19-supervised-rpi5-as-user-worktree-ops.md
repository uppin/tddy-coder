# 2026-12-19 — Worktree operations and child log config as the OS user
**Type:** Feature

Fourth node (`4/5`, Wave 3) of the `#supervised-rpi5` stack: every git and
filesystem operation against `os_user`'s local project repository during session
start now runs **as `os_user`** on supervised hosts, and `tddy-coder` child log
configs are written inside daemon-owned `tddy_data_dir` rather than inside
`os_user`'s repository. On a default supervised install (`DAEMON_USER=tddy` !=
`os_user=mantas`, `0700 /home/mantas`), the daemon could neither traverse the
home directory nor connect to `mantas`'s ssh-agent nor write `.git/worktrees`
in-process, so starting any session against a freshly cloned project failed.

`tddy-git::as_user_worktree` (new, 420 production lines) drives repo existence
checks, default base-ref resolution, `git fetch`, existing-worktree lookup
(`git worktree list --porcelain`), `git worktree add` (new branch with collision
retry, existing branch, detached home worktree), `git push -u`, and HEAD/branch
reading through a `RemoteShell` (`OsUserShell`), with POSIX single-quoted
paths/refs, `GIT_TERMINAL_PROMPT=0` on network operations, and git stderr
preserved verbatim in errors. `tddy-session-split::service_util` gains
`set_spawn_backend` (a `OnceLock` installed once by `tddy-daemon` at startup,
matching the `tmux::set_user_runner` / `ssh_agent::set_user_runner` pattern),
`project_repo_root_for_user`, and `create_session_worktree_via_shell`, routing
repo existence, worktree creation, and branch push through `OsUserShell` with
`SSH_AUTH_SOCK` from `WellKnownAgentSockets` when supervised and cross-user;
`tddy-agent-launch::cli_session_worktree` routes `project_repo_root_for_user`,
`cut_session_home_worktree`, `announce_local_cut`, and `WorktreeSource::RepoPath`
verification the same way. `tddy-spawn::spawner::child_logs_base_dir` places
cross-user child log config under `<tddy_data_dir>/sessions/<session_id>/logs/`
instead of `<repo_path>/tmp/logs/child/`. Same-user and unsupervised hosts keep
the existing in-process paths unchanged.

Touched: `packages/tddy-git/src/as_user_worktree.rs` (new),
`packages/tddy-git/src/lib.rs`, `packages/tddy-session-split/src/service_util.rs`,
`packages/tddy-session-split/src/workspace_session.rs`,
`packages/tddy-session-split/Cargo.toml`,
`packages/tddy-agent-launch/src/cli_session_worktree.rs`,
`packages/tddy-agent-launch/src/{orchestrator_start,start_cut_branch,start_task,svc_resume_session,svc_start_session_core}.rs`,
`packages/tddy-agent-launch/Cargo.toml`,
`packages/tddy-spawn/src/spawner.rs`,
`packages/tddy-daemon/src/runtime/mount_host.rs` (`set_spawn_backend` wiring).
New dependencies are workspace-internal only (`tddy-git`, `tddy-remote-shell`,
`tddy-spawn` path edges; `Cargo.lock` accordingly). Supervisor untouched: the
diff names no coding agent and changes no supervisor policy.

Tests: `tddy-git/tests/as_user_worktree.rs` (shell-backed lifecycle against a
real temporary repo), `tddy-session-split/tests/supervised_worktree_ops.rs`
(repo-existence via shell, worktree cut recording `changeset.yaml`),
`tddy-spawn/tests/cross_user_child_logs.rs` (cross-user logs under
`tddy_data_dir`), plus unit tests for shell quoting, the porcelain parser, and
the collision-suffix loop. Scoped local tests were green except the one
unverified `tddy-daemon` `remote_managed_worktree_cross_host_acceptance`
failure, which CI will judge; clippy is deferred to CI (no local build in this
wrap). Open measurements: `spawner.rs` 1855 total lines,
`cli_session_worktree.rs` 1424 total (581 → 667 production lines; open record
updated, still over budget), `service_util.rs` 720 total (378 → 660 production
lines, grown past the 500 budget by this node; no code-issues record exists for
it, and the split is deferred because dependent node `n5` shares the supervised
session-start surface), `mount_host.rs` 536 → 539 (open record updated, still
over budget). No `docs/dev/todo/` entry resolved. No permanent feature doc owns
session-start worktree cutting, so State B lives in the code and the package
records below; `remote-managed-worktree.md` and `session-worktree-sync.md`
already referenced from the changeset describe orthogonal placement/sync
behaviour and are unchanged.

Related PR: [#1252](https://github.com/uppin/tddy-coder/pull/1252).
Stack: `feature/supervised-rpi5/as-user-worktree-ops` on
`feature/supervised-rpi5/brokered-agent-probe` (`3/5`, #1251).
