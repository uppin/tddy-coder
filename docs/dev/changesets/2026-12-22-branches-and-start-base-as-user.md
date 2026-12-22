# 2026-12-22 — ListProjectBranches, default-remote detection, and start base checks run as the session user

**Type:** Fix
**Packages:** `tddy-git`, `tddy-session-split`, `tddy-session-lifecycle`, `tddy-agent-launch`, `tddy-daemon-rpc`

On a supervised host, `tddy-daemon` runs under its own unprivileged service account rather than
the session's OS user. Previously, `ListProjectBranches` (and `DescribeSessionStartOptions` which
calls it), default-remote detection across the project RPCs (`ListProjects`, `CreateProject`,
`AddProjectToHost`, `SetProjectDefaultBranch`, `SetProjectAccounts`, `UpdateProject`,
`DeleteProject`, `RestoreProject`, `SetProjectOrchestratorDefaults`), and start-time base-ref chain
and primary-checkout reuse checks all ran `git` or path probes in-process as the daemon user —
triggering git's ownership check or silently degrading to a fallback remote.

These operations now route through the session user's supervised shell (`OsUserShell`):

- **`tddy-git::as_user_branches`**: shell-backed `detect_default_remote_name_via_shell`,
  `list_recent_remote_branches_via_shell`, `canonicalize_dir_via_shell`, and shared
  `parse_recent_remote_branches` (reused by `remote.rs`, shrinking `remote.rs` from 630 to 599
  production lines).
- **`tddy-session-split::as_user_project_git`**: `effective_remote_name_for_project_as_user` and
  `list_project_branches_as_user`, wired into `tddy-daemon-rpc`'s project handlers (`entries.rs`,
  `coordinate_handlers.rs`, `add_to_host.rs`, `orchestrator_defaults.rs`, `soft_delete.rs`,
  `recreate.rs`, `update.rs`).
- **`tddy-agent-launch::supervised_start_checks`**: `resolve_chain_base_ref_via_shell`,
  `the_primary_checkout_via_shell`, `primary_checkout_holder_via_shell`, and
  `resolved_spawned_branch`, wired into `svc_pr_status_for_caller.rs` and `cli_session_worktree.rs`
  (shrinking both files).

Details:
[`packages/tddy-git/docs/changesets/2026-12-22-branches-and-start-base-as-user.md`](../../../packages/tddy-git/docs/changesets/2026-12-22-branches-and-start-base-as-user.md),
[`packages/tddy-agent-launch/docs/changesets/2026-12-22-branches-and-start-base-as-user.md`](../../../packages/tddy-agent-launch/docs/changesets/2026-12-22-branches-and-start-base-as-user.md).
