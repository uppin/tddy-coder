# 2026-12-19 — A local CLI session's `tddy-tools send` and `monitor` keep working past 24 hours

`#orch-git-ssh` 2/2 ([#1249](https://github.com/uppin/tddy-coder/pull/1249)).

- A locally-launched CLI session (ordinary, project-home or orchestrator main) gets
  `TDDY_REMOTE_SESSION_TOKEN_FILE`, naming an owner-only `<session_dir>/agent-session-token` written
  at every start and resume; the daemon renews it before the 6 h margin, so short-lived
  `tddy-tools send`, `monitor`, `call-tool` and `list-tools` runs no longer fail `UNAUTHENTICATED`
  once the session outlives the 24 h token.
- Renewal ends with the agent, a stop or delete, a failed launch, a vanished file, a refusal or
  daemon shutdown, never revives an expired token, and resumes after a daemon restart for the mains
  the startup tmux re-attach re-attaches.
- `tddy-tools` takes the fresher (by expiry) of the file's token and its in-memory renewal, and the
  spawn-time `TDDY_REMOTE_SESSION_TOKEN` only when neither exists.
- Docs: [Claude CLI session](../claude-cli-session.md), [project concept](../project-concept.md).
