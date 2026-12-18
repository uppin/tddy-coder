# Renew Active Local CLI Session Tokens on Disk for `tddy-tools` - PRD

**Date**: 2026-12-15
**PRD Type**: Enhancement

## Affected Features

- **Primary Feature**: [Session token renewal](../../../packages/tddy-session-tool-client/docs/session-token-renewal.md) — extends renewal beyond long-lived `tddy-tools --mcp` processes to short-lived `tddy-tools` CLI subcommands (`send`, `monitor`, `call-tool`, `list-tools`) in long-running local sessions.
- **Related Feature 1**: [Project concept § Orchestrator sessions](../../ft/daemon/project-concept.md) — orchestrated workers running longer than 24 h keep their back-channel (`tddy-tools send`) authenticated without restarting the agent.

## Summary

Short-lived `tddy-tools` CLI invocations (`tddy-tools send`, `monitor`, `call-tool`, `list-tools`) currently fail `UNAUTHENTICATED` once a session runs past the 24 h `AGENT_TOKEN_TTL`: token renewal only runs in memory inside `tddy-tools --mcp`, which ordinary unmanaged CLI workers do not even run and which shell child processes cannot read. This change has the daemon write each local CLI session's minted agent token to an owner-only (`0600`) file (`<session_dir>/agent-session-token`), export `TDDY_REMOTE_SESSION_TOKEN_FILE` alongside `TDDY_REMOTE_SESSION_TOKEN`, periodically renew active sessions' tokens before the 6 h margin via `SessionTokens::renew_agent` (atomically updating the file), and have `tddy-session-tool-client` read the fresh token from that file on every call.

## Background

Orchestrated workers running longer than 24 h lost their ability to report back to their orchestrator (`tddy-tools send` failed `UNAUTHENTICATED`). PR #1064 added `tddy-tools --mcp` in-memory renewal (`RENEWED_TOKEN`) and `SessionTokens::renew_agent`, leaving two gaps:
1. Short-lived CLI processes spawned from an agent's shell inherit only the immutable spawn-time `TDDY_REMOTE_SESSION_TOKEN` env var.
2. Unmanaged CLI workers do not run `tddy-tools --mcp` at all, so nothing ever triggers renewal for them.

Per `docs/dev/todo/2026-11-28-orchestrator-dead-end-on-expired-token.md`, minting tokens from `hook_token` is explicitly rejected. Daemon-side renewal uses `SessionTokens::renew_agent` on the session's still-valid agent token (and resume re-mints into the same token file, recovering even a still-running tmux session without restarting the agent).

## Proposed Changes

### What's Changing

1. **Owner-only session token file (`<session_dir>/agent-session-token`)** (`tddy-agent-launch`, `tddy-session-tool-client`):
   - Define `SESSION_TOKEN_FILE_ENV = "TDDY_REMOTE_SESSION_TOKEN_FILE"` in `tddy-session-tool-client`.
   - When a local CLI session starts or resumes with a `session_tool_token`, the daemon writes the minted token atomically (`0600`) to `<session_dir>/agent-session-token` and exports `TDDY_REMOTE_SESSION_TOKEN_FILE=<path>` alongside `TDDY_REMOTE_SESSION_TOKEN` in the agent's environment.
   - Resuming a session (including reattaching a live tmux session) overwrites the same file atomically with the freshly minted token, so running processes pick it up immediately without restart.

2. **Daemon-side periodic renewal for active local sessions** (`tddy-agent-launch`, `tddy-session-split`):
   - Expose `SplitSessions::session_tokens_cloned(&self) -> Option<SessionTokens>` so `tddy-agent-launch` can invoke `SessionTokens::renew_agent` without extra wiring.
   - Start a per-session renewal task (tracked on the session's exit hook / cancellation token and `TaskRegistry`) that checks every `RENEWAL_CHECK_INTERVAL` (15 min) and renews whenever the current token has less than `RENEWAL_MARGIN` (6 h) remaining by calling `SessionTokens::renew_agent(&current, session_id)` and atomically updating `<session_dir>/agent-session-token` (`0600`).
   - Stop renewing cleanly when the agent exits, the session is deleted/cancelled, or renewal is refused (e.g. token already expired — never reviving an expired token).

3. **Token resolution in `tddy-session-tool-client`** (`tddy-session-tool-client`):
   - `current_session_token()` reads `TDDY_REMOTE_SESSION_TOKEN_FILE` when set and non-empty; if the file yields a non-empty token, compares or prefers it (when both an in-memory `RENEWED_TOKEN` and a token file exist, picks the token with the later `unverified_expiry` so neither `--mcp` nor the daemon-renewed file can be shadowed by an older token).
   - When `TDDY_REMOTE_SESSION_TOKEN_FILE` is not set (e.g. split sessions or legacy callers), behavior is unchanged (`RENEWED_TOKEN` → `TDDY_REMOTE_SESSION_TOKEN`).

### What's Staying the Same

- `SessionTokens::renew_agent` rules are unchanged: only a still-valid agent access token signed by this daemon for that session is renewed; expired tokens are never revived; `hook_token` never mints tokens.
- `tddy-tools --mcp` in-memory renewal continues working for split sessions and environments without a token file.
- `TDDY_REMOTE_SESSION_TOKEN` stays exported in the agent environment for backward compatibility.

## Impact Analysis

### Technical Impact

- New module `packages/tddy-agent-launch/src/agent_token_renewal.rs` owning the token file path/write helper and the periodic renewal loop (clock/interval injectable for deterministic tests).
- Minor accessor on `SplitSessions` in `packages/tddy-session-split/src/split_ports.rs`.
- `tddy-session-tool-client/src/session_token.rs` reads `TDDY_REMOTE_SESSION_TOKEN_FILE`.

### User Impact

- Long-running local sessions (>24 h) keep `tddy-tools send`, `tddy-tools monitor`, `tddy-tools call-tool`, and `tddy-tools list-tools` working seamlessly without `UNAUTHENTICATED` errors.
- Resuming a session whose token expired while the laptop slept replaces the token file on disk so a live tmux agent recovers without restarting.

## Implementation Plan

1. Add `SESSION_TOKEN_FILE_ENV` and file-backed token lookup to `tddy-session-tool-client::session_token`.
2. Expose `SplitSessions::session_tokens_cloned` in `tddy-session-split`.
3. Add `tddy-agent-launch::agent_token_renewal` (atomic `0600` token file write + cancellable periodic renewal task using `SessionTokens::renew_agent`).
4. Wire token file creation, `TDDY_REMOTE_SESSION_TOKEN_FILE` export, and renewal task start/stop into `cli_agent_steps.rs`, `resumed_wiring.rs`, `opencode_cli_spawn.rs`, and `opencode_cli_spawn/resume.rs`.

## Acceptance Criteria

- [ ] A local CLI session writes its minted agent token (`0600`) to `<session_dir>/agent-session-token` and exports `TDDY_REMOTE_SESSION_TOKEN_FILE`.
- [ ] Before the 6 h renewal margin, the daemon renews the active session's token via `SessionTokens::renew_agent` and atomically replaces `<session_dir>/agent-session-token`; a fresh short-lived `tddy-tools` process reading `current_session_token()` gets the renewed token and succeeds past the original spawn token's expiry.
- [ ] When the session exits or is cancelled, the renewal task stops and no further renewals occur.
- [ ] An already-expired token is never revived by the renewal task (refusal stops renewal cleanly); `hook_token` is never used to mint tokens.
- [ ] Resuming a session writes a fresh token to `<session_dir>/agent-session-token`, immediately picked up by `current_session_token()` without changing process environment variables.

## References

- [2026-11-28 agent session token renewal](../changesets/2026-11-28-agent-session-token-renewal.md)
- [2026-11-28 orchestrator dead end on expired token](../todo/2026-11-28-orchestrator-dead-end-on-expired-token.md)
- Changeset: [2026-12-15-orch-cli-token-renewal.md](./2026-12-15-orch-cli-token-renewal.md)
