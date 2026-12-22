# 2026-12-22 — Session deletion and cancel teardown route worktree git/rm through OsUserShell

- Added `as_user_session_deletion.rs` (`delete_session_directory_via_shell`,
  `delete_session_directory_as_user`): removes owned user worktrees via `OsUserShell` on
  supervised cross-user hosts, removes the daemon-owned session directory in-process, and prunes
  in-session-dir worktree registrations via `OsUserShell`.
- Wired `svc_start_sandboxed_codebase_session.rs`, `tddy-agent-launch::svc_signal_delete_session`,
  and `tddy-agent-launch::workspace_branch_start` to call `delete_session_directory_as_user`.
- Added 3 acceptance tests in `packages/tddy-agent-launch/tests/supervised_delete_worktree.rs`.
