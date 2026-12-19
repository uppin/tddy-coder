# 2026-12-19 — The startup tmux re-attach resumes token-file renewal

**Type:** Feature

`#orch-git-ssh` 2/2 ([#1249](https://github.com/uppin/tddy-coder/pull/1249)).

- `svc_reattach_live_tmux_tabs.rs`: a re-attached `main` calls `LaunchSessions::resume_session_token_file_renewal`,
  so a tmux agent that outlived the daemon keeps its `<session_dir>/agent-session-token` renewed.
- Tests: `session_tool_env_acceptance.rs` (an ordinary session's file is `0600`, holds the minted token and is
  refreshed on resume), `ensure_project_home_session_acceptance.rs` (a project-home main exports the file),
  `token_renewal_constants_agree.rs` (the file variable and renewal margin match `tddy-session-tool-client`'s).
- Docs: [module-layout.md](../module-layout.md), [agent-token-renewal.md](../../../tddy-agent-launch/docs/agent-token-renewal.md).
