# Session token file and its renewal (tddy-agent-launch)

A local CLI session's agent token lives `AGENT_TOKEN_TTL` (24 h) and the agent holds no refresh
token. The `tddy-tools` runs the agent starts from its shell (`send`, `monitor`, `call-tool`,
`list-tools`) are short-lived processes: they inherit the spawn-time `TDDY_REMOTE_SESSION_TOKEN` and
share no memory with a `tddy-tools --mcp` that renews in its own. So the daemon keeps the token fresh
**on disk** — the `agent_token_renewal` module — and the client reads it there
([session-token renewal](../../tddy-session-tool-client/docs/session-token-renewal.md)).

## The file

`<session_dir>/agent-session-token` (`SESSION_TOKEN_FILE_NAME`, `session_token_file_path`) holds the
session's agent token, nothing else. `write_session_token_file` writes it atomically with mode
`SESSION_TOKEN_FILE_MODE` (`0600`) through the launch's `Fs` port. It sits in the session directory
beside `.session.yaml` and the session pointer — never in the git worktree, never on an argv, not in
the pointer — so a session's deletion removes it and its path is stable across start, re-attach and
resume.

On a supervised host whose agent runs as another OS user than the daemon's, the file instead lives
in that user's own session home (`~<user>/.tddy/sessions/<session_id>/agent-session-token`), written,
renewed and read back as that user through their shell (`agent_session_home::UserSessionHome`), and
`TDDY_REMOTE_SESSION_TOKEN_FILE` names that path: the daemon's copy would be owner-only to an account
the agent cannot read as. The daemon's own session record stays in its data directory either way.

Every local CLI start and resume that exports a `TDDY_REMOTE_SESSION_TOKEN` writes the file and
exports its path as `TDDY_REMOTE_SESSION_TOKEN_FILE` (`SESSION_TOKEN_FILE_ENV`) in the agent's
process environment, beside the session tool transport. That covers an ordinary session's main, a
project-home or orchestrator main, and a resume — which writes the freshly minted token over the
file, so a live tmux agent picks it up without a restart. A session whose agent runs on another
host is exported no token and so gets no file. A failed start or resume that already wrote the file
leaves it on disk until the token's TTL.

## The renewal task

Alongside the file the launch arms a renewal for the session when the host signs tokens
(`SplitSessions::session_tokens_cloned()`; a host that signs none logs that the file is not renewed).
It is a task on the injected `Tasks` port, of kind `agent-token-renewal` (`RENEWAL_TASK_KIND`), so a daemon shutdown
cancels it with every other task.

- **A check every 15 minutes.** `run_agent_token_renewal_step` reads the token's unverified expiry; with
  more than `RENEWAL_MARGIN` (6 h, a quarter of the TTL) left the outcome is `NotDue` and nothing is
  written. Otherwise it renews through `SessionTokens::renew_agent(current, session_id)` and replaces
  the file atomically (`0600`).
- **`TokenRenewalStepOutcome`** names what a step did: not due, renewed, or refused. A refused step — a
  token already expired, minted for another session, or unreadable — ends the loop for good with a
  warning and leaves the file in place: **an expired token is never revived**, and only a resume
  mints again. `hook_token` never mints tokens. A failed write is retried at the next check. A system
  clock before the Unix epoch skips that check with a warning rather than reading as "not due".
- **`spawn_session_token_file_renewal`** runs the loop under a cancellation token with injectable
  check interval and margin, so tests drive it on a paused tokio clock.

### What ends it

| Event | How |
|---|---|
| The agent exits | the launch's exit hook cancels the task — except for an agent run in tmux without an exit hook of its own (see below) |
| The session is stopped or deleted | `spawn_termination` calls `cancel_session_token_file_renewal(registry, session_id)` before the termination task starts; delete stops through the same path |
| A start or resume fails | the task is armed behind a guard that cancels it unless the launch succeeds |
| The token file disappears | each check ends the task, and never recreates the file |
| A refusal | see above |
| A start or resume of the same session | the earlier task is cancelled **and awaited until it has ended** before the file is written, so an in-flight check cannot overwrite the fresh token; then a new one is armed |
| Daemon shutdown | the registry cancels it |

### After a daemon restart

Tasks are in memory. The daemon's startup tmux re-attach of a session's main calls
`LaunchSessions::resume_session_token_file_renewal(session_id, session_dir)`, which arms renewal from
the token the file holds (the latest the previous daemon wrote); nothing is written, and nothing runs
when the file is missing or blank or the host signs no tokens. A session the startup re-attach does
not re-attach is renewed again only by a resume.

### Limits

- A machine asleep, or a daemon down, past the token's expiry: renewal refuses an expired token by
  design, so only a resume re-mints.
- A tmux agent that ends on its own without an exit hook keeps being renewed until its session is
  stopped or deleted or its token file vanishes.
- The file is written through the daemon's `Fs` port with mode `0600`; an agent that runs as a
  different OS user than that writer could not read it, and the client would fall back to the
  spawn-time token (it logs a warning). No test covers a writer/reader uid split.

Both are recorded in [the expired-token todo](../../../docs/dev/todo/2026-11-28-orchestrator-dead-end-on-expired-token.md).

## Duplicated constants

`tddy-agent-launch` does not depend on `tddy-session-tool-client`, so `SESSION_TOKEN_FILE_ENV` and
`RENEWAL_MARGIN` exist in both crates; the `token_renewal_constants_agree` test of
`tddy-session-lifecycle/whole/wiring-tests` pins them equal.

## Tests

```bash
./test -p tddy-agent-launch --test agent_token_file_renewal
./test -p tddy-session-lifecycle --test session_tool_env_acceptance --test ensure_project_home_session_acceptance
./test -p tddy-session-lifecycle-whole-wiring-tests --test token_renewal_constants_agree
```

`tests/agent_token_file_renewal.rs` — real `SessionTokens` and a temp session directory: the file is
written `0600` in the session directory; the daemon renews it before the 6 h margin so it outlives
the original expiry; an expired token is refused and never revived; cancelling a session's renewal
stops further rewrites (on a paused clock, no sleeps) and cancels only that session's tasks; the
task ends by itself once its file is gone. `src/agent_token_renewal/agent_token_renewal_tests.rs` —
a step with time to spare is not due and writes nothing; a token for another session is refused; a
dropped launch guard cancels the task and a kept one does not; the exit hook cancels the renewal and
still runs the wrapped hook; beginning again waits for the earlier task; a restart resume arms
nothing without a file and one task with it. `session_tool_env_acceptance.rs` — an ordinary local
session's agent gets the file `0600` holding the minted token and a resume refreshes it;
`ensure_project_home_session_acceptance.rs` — a project-home main gets it too.
