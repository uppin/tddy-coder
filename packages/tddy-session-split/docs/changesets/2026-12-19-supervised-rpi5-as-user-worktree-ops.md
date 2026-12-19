# 2026-12-19 — Supervised repo-existence and worktree routing through OsUserShell

**Type:** Feature

`service_util` gains `set_spawn_backend(SpawnBackendChoice)` (a process-global
`OnceLock` installed once by `tddy-daemon` at startup), `project_repo_root_for_user`
(repo existence checked through `OsUserShell` when supervised and
`os_user != daemon_user`, `INVALID_ARGUMENT` when the shell reports it missing),
and `create_session_worktree_via_shell`, and routes `create_session_worktree`
plus `push_new_branch_to_origin_if_requested` through
`OsUserShell::new(os_user, backend).with_agent_socket(...)` (socket from
`WellKnownAgentSockets`) on supervised cross-user hosts. Changeset reads/writes
stay in the daemon-owned `session_dir`; same-user and unsupervised calls keep
the direct `tddy-session-worktree` path. `workspace_session.rs` updated to the
new routing. New `Cargo.toml` edges are workspace-internal (`tddy-git`,
`tddy-remote-shell`, `tddy-spawn`).

Cross-package record: [2026-12-19-supervised-rpi5-as-user-worktree-ops](../../../../docs/dev/changesets/2026-12-19-supervised-rpi5-as-user-worktree-ops.md).
Package records: `tddy-git`, `tddy-session-split`, `tddy-spawn`,
`tddy-agent-launch`, `tddy-daemon`.

Covered by `tests/supervised_worktree_ops.rs` (shell-only repo acceptance,
missing-repo `INVALID_ARGUMENT`, worktree cut recording `changeset.yaml`).
Open measurement: `service_util.rs` 378 → 660 production lines (720 total) —
grown past the 500 budget by this node; no code-issues record exists for it and
the split is deferred because dependent node `n5` shares the supervised
session-start surface.
