# 2026-12-19 — Local CLI sessions get a daemon-renewed token file

**Type:** Feature

`#orch-git-ssh` 2/2 ([#1249](https://github.com/uppin/tddy-coder/pull/1249)).

- `agent_token_renewal` (new module): `SESSION_TOKEN_FILE_NAME`, `SESSION_TOKEN_FILE_MODE`, `session_token_file_path`,
  `write_session_token_file` (atomic, `0600`), `run_agent_token_renewal_step` / `TokenRenewalStepOutcome`,
  `spawn_session_token_file_renewal`, `cancel_session_token_file_renewal`, `RENEWAL_MARGIN`,
  `SESSION_TOKEN_FILE_ENV`, and `LaunchSessions::resume_session_token_file_renewal`.
- Start and resume (`cli_agent_steps`, `resumed_wiring`, `opencode_cli_spawn`, `resume`, project-home mains)
  write `<session_dir>/agent-session-token`, export `TDDY_REMOTE_SESSION_TOKEN_FILE`, and arm an
  `agent-token-renewal` registry task behind a guard that cancels it when the launch fails; the exit hook
  cancels it on agent exit (not for a tmux agent with no hook), `spawn_termination` on stop and delete.
- `tddy-daemon-auth` becomes a dependency; `SplitSessions::session_tokens_cloned()` supplies the signer.
- Code issues: the start and resume paths grew by a renewal block each; the oversized-file measurements
  are recorded in [the deferral](../../../../docs/dev/todo/2026-12-19-agent-launch-oversized-files-grown-by-token-renewal.md).
- Docs: [agent-token-renewal.md](../agent-token-renewal.md), [module-layout.md](../module-layout.md).
