# 2026-12-19 — The daemon renews a local CLI session's token on disk for `tddy-tools`

**Type:** Feature

`#orch-git-ssh` 2/2 ([#1249](https://github.com/uppin/tddy-coder/pull/1249)).

`tddy-tools send` / `monitor` / `call-tool` / `list-tools` in a local CLI session failed
`UNAUTHENTICATED` once the session passed the 24 h agent token: only `tddy-tools --mcp` renewed, in
its own memory, and ordinary CLI workers do not run it. The daemon now keeps the token fresh on disk.

- **File and variable** — every local CLI start and resume (project-home and orchestrator mains
  included) writes the agent token atomically, `0600`, to `<session_dir>/agent-session-token` and
  exports `TDDY_REMOTE_SESSION_TOKEN_FILE`; a resume overwrites it, so a live tmux agent recovers
  without a restart ([agent-launch entry](../../../packages/tddy-agent-launch/docs/changesets/2026-12-19-orch-cli-token-renewal.md)).
- **Renewal** — an `agent-token-renewal` `TaskRegistry` task checks every 15 minutes and renews through
  `SessionTokens::renew_agent` inside the 6 h margin. It ends on agent exit, stop or delete
  (`spawn_termination`), a failed start or resume, a vanished token file, a refusal (an expired token
  is never revived) and daemon shutdown; the startup tmux re-attach resumes it from the token on disk.
- **Resolution** — `tddy-session-tool-client` sends the fresher (by unverified expiry) of the file's
  token and the in-memory renewal, the file on a tie, and `TDDY_REMOTE_SESSION_TOKEN` only when neither
  exists ([tool-client entry](../../../packages/tddy-session-tool-client/docs/changesets/2026-12-19-orch-cli-token-renewal.md)).
- **Supporting** — `SplitSessions::session_tokens_cloned()` ([split entry](../../../packages/tddy-session-split/docs/changesets/2026-12-19-orch-cli-token-renewal.md));
  `tddy-tools`' test env guard clears the new variable; the `unverified_expiry` doc names its second
  use; `tddy-agent-launch` gains `tddy-daemon-auth` and `tddy-session-tool-client` gains `tddy-github`
  as workspace dependencies.
- **Backlog** — [`2026-11-28-orchestrator-dead-end-on-expired-token.md`](../todo/2026-11-28-orchestrator-dead-end-on-expired-token.md)
  narrowed (its token-file option is delivered; the machine-asleep, tmux-no-hook and daemon-restart
  remainders stay); [`2026-12-19-agent-launch-oversized-files-grown-by-token-renewal.md`](../todo/2026-12-19-agent-launch-oversized-files-grown-by-token-renewal.md) added.
- Docs: [Claude CLI session](../../ft/daemon/claude-cli-session.md), [session-token renewal](../../../packages/tddy-session-tool-client/docs/session-token-renewal.md), [token file and its renewal](../../../packages/tddy-agent-launch/docs/agent-token-renewal.md).
