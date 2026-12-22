# 2026-12-22 — Workspace tools route through the session's OS user shell on supervised hosts

- Added `local_exec_tools/user_tool_shells.rs` (`UserToolShells`, `BackendUserToolShells`): returns
  `Ok(None)` for `ForkedWorker` or a same-user supervised call, `Ok(Some(OsUserShell))` for a
  cross-user supervised call, and `Err(...)` (fail-closed) when a supervised call carries an empty
  or unresolvable OS user.
- Threaded `os_user: &str` through `LocalExecTools::run_exec_tool_locally`, `DaemonSessionHost`,
  `AgentHostCallbacks`, `tddy-session-agents` (`resolve_exec_tool_worktree_for_user`), and
  `tddy-daemon-rpc` (`project_home`, `lsp_roots`, `orchestrator_reach`).
- In `LocalExecTools::route_tool`, `ExecToolRoute::HostWorktree` dispatches through
  `RemoteShell::over(user_shell, worktree_root)` whenever `UserToolShells::shell_for` returns a
  shell, and refuses the call on resolution errors without falling back to `LocalShell`.
- Added 8 unit tests in `local_exec_tools_user_shell_unit_tests.rs`.
