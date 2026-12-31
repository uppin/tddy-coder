# An agent whose token expired anyway still has no way out

**Status:** open · **Found:** 2026-11-28 · **Narrowed by:** #1064 (agent token renewal), #1249 (daemon-renewed token file)

#1064 makes `tddy-tools --mcp` renew its agent token before the 24 h TTL runs out
(`packages/tddy-session-tool-client/src/session_token.rs`). #1249 has the daemon keep each local CLI
session's token in an owner-only `<session_dir>/agent-session-token`, renewed before the 6 h margin and
rewritten on every resume, which the short-lived `tddy-tools` runs read
(`packages/tddy-agent-launch/docs/agent-token-renewal.md`) — the token-file option gap 1 asked for.
Two gaps remain:

1. **A token that expires anyway, and renewal that stops.** Renewal refuses an expired token
   (`packages/tddy-daemon-auth/session-tokens/src/agent_token_renewal.rs`, on purpose), so:
   - **(a)** a machine asleep, or a daemon down, past the token's expiry leaves the orchestrator in
     the dead end; only a daemon-side resume re-mints the token (and rewrites the file, so a live
     tmux agent recovers without a restart).
   - **(b)** a tmux agent that ends on its own without an exit hook keeps being renewed until its
     session is stopped or deleted or its token file vanishes. The end signal is
     `CliSessionManager::agent_ends()` (emitted by `detached_agent_ended` in
     `packages/tddy-cli-sessions/src/cli_session_manager/tmux_reattach.rs`, subscribed in
     `packages/tddy-daemon/src/runtime/mount_host.rs`); a cancel subscriber there would race a
     just-resumed session, so it needs a design of its own.
   - **(c)** after a daemon restart, renewal resumes only for mains the startup tmux re-attach
     re-attaches; any other session stays on its 24 h token until a resume.
2. **Nobody is told.** The daemon logs each refusal
   (`packages/tddy-session-agents/src/exec_tool_caller.rs`) but notifies no one. In incident
   `01a20f10` the operator found out ten hours later. Option: on a refusal for a session the daemon
   knows is live, send one operator notification per session per hour ("session X's token expired;
   resume it"). This is not trivial: the exec-tool gate holds no notification port and no
   rate-limit state.

Rejected: a refresh tool authenticated by the session's `hook_token`. It would turn a session-long
secret into a credential that mints tokens.
