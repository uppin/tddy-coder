# A supervised session's agent-facing files live in the user's own home - PRD

**Date**: 2026-12-23
**PRD Type**: Bug Fix

## Affected Features

- **Primary Feature**: [tddy-supervisor](../tddy-supervisor.md) — what a supervised host writes as
  the session's user, and where.
- **Related Feature**: `tddy-tools` session resolution
  (`packages/tddy-tools/docs/session-resolution.md`) — where an agent's session pointer is found.
- **Related Feature**: agent token renewal (`packages/tddy-agent-launch/docs/agent-token-renewal.md`)
  — where the renewed token file is.

## Summary

On a supervised (per-user) host, a session's agent runs as the session's OS user, but the files it
needs to reach its daemon — the session pointer, the per-session `tddy-tools` wrapper and the renewed
agent token — are written by the daemon's own account into the daemon's data directory, owner-only.
The agent cannot read them, so no `tddy-tools` route works (`send`, `notify`, `monitor`, MCP tools):
*"the session pointer … could not be read: Permission denied (os error 13)"*.

After this change those files live in **the user's own `~/.tddy/sessions/<session id>/`**, created
and written **as that user**, owner-only. The daemon keeps its own session record where it is.
Single-user hosts (Tddy Desktop, `./install --user`, unsupervised daemons) behave exactly as before.

## Background

Found by the radxa-cm5-io smoke test on 2026-12-23: agent `mantas` (uid 1002); session state in
`/var/lib/tddy/.tddy/sessions/<id>/`, `nobody:nogroup`, files `0600`. The per-user socket
(`/run/tddy-users/mantas/daemon.sock`, `mantas:mantas 0600`) and the worktree (`mantas`) were already
right. The 2026-12-22 per-user audit had left the session-directory layout as an open decision.

## Proposed Changes

**Changing**

- The session pointer `session.json`, the wrapper `bin/tddy-tools` and `agent-session-token` of a
  session whose agent runs as another user than the daemon's are created in
  `~<user>/.tddy/sessions/<id>/` by that user (through the supervisor), directory `0700`, pointer and
  token `0600`, wrapper `0755`. The agent's `PATH` and `TDDY_REMOTE_SESSION_TOKEN_FILE` name them.
- Token renewal rewrites, and a restarted daemon reads, the token file there, as the user.
- Agent exit and session delete remove them, as the user.

**Staying the same**

- The daemon's session record (`.session.yaml`, `changeset.yaml`, task logs) stays in the daemon's
  data directory.
- Single-user hosts: every file stays where it is today.
- The daemon's relay socket directories (`/tmp/tddy-relay-*`) stay daemon-private: only the
  supervisor connects to them, never the agent.
- No new supervisor operation, no `chown`, no shared group.

## Impact Analysis

- **Technical**: one relayed spawn per file write on supervised hosts (≈ 4 per start or resume, one
  per token renewal ≈ every 18 h). A supervised session user with no home directory cannot start a
  session (it is refused, not silently put back in the daemon's directory).
- **User**: agents on per-user hosts can use every `tddy-tools` route; tokens keep renewing past 24 h.

## Out of Scope

- Tool sessions (`tddy-coder --daemon`), which write their whole session record into the daemon's
  directory — a separate design (recorded in `docs/dev/todo/`).
- Headless conversations for another OS user (already refused) and sandboxed agents (still run as the
  daemon's account).

## Acceptance Criteria

- [ ] On a supervised host, a CLI session for user U places `session.json` (`0600`), `bin/tddy-tools`
      and `agent-session-token` (`0600`) in `~U/.tddy/sessions/<id>/`, owned by U, directory `0700`.
- [ ] Nothing agent-facing is written to the daemon's session directory for such a session.
- [ ] The wrapper execs the `tddy-tools` the daemon resolved for the agent, on U's pointer.
- [ ] Renewal rewrites, and a daemon restart resumes from, U's token file.
- [ ] Agent exit removes U's pointer; deleting the session removes U's session home.
- [ ] A supervised session user with no home directory is refused, naming the user.
- [ ] Single-user hosts keep every file in the daemon's session directory, unchanged.
- [ ] radxa-cm5-io: `tddy-tools send` from a `mantas` agent succeeds.

## References

- Changeset: [2026-12-23-session-files-in-users-home.md](../../../dev/1-WIP/2026-12-23-session-files-in-users-home.md)
