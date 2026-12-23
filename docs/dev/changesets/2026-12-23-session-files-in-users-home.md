# 2026-12-23 — A supervised session's agent-facing files live in the user's own home
**Type:** Fix

On a supervised host the agent runs as the session's OS user, but its session pointer
(`session.json`), its `bin/tddy-tools` wrapper and its renewed `agent-session-token` were written
by the daemon, as the daemon, into the daemon's data directory (`0600`, daemon-owned), so the
agent could not read them and every `tddy-tools` route failed with *Permission denied*
(radxa-cm5-io smoke test, 2026-12-23).

Those files now live in the user's own `~/.tddy/sessions/<id>/`, created and written **as that
user** through the supervisor-relayed shell the launch already holds
(`tddy-agent-launch`'s `agent_session_home::UserSessionHome`). The daemon's own session record
stays in its data directory; single-user hosts are unchanged. A supervised user with no
resolvable home refuses the launch — the files are never put back in the daemon's directory.
`/tmp/tddy-relay-*` stays daemon-private by design: the supervisor connects there, the agent
never does.

## Progress

- [x] `UserSessionHome` — owner-only writes, executable writes, reads and removal of
      `<user home>/.tddy/sessions/<id>/`, all through the user's shell
- [x] `agent_session_home_for` — the user's home on a supervised cross-user host, the daemon's
      session directory otherwise; refused (no fallback) when the user has no home
- [x] Session pointer + wrapper placed in the user's home as the user (`PointerHost::AsUser`)
- [x] Agent token file written, renewed and resumed in the user's home as the user
- [x] Delete and agent exit remove the user-home files as the user
- [x] Start, resume and tmux re-attach resolve the agent session home once and use it
- [x] Docs: `tddy-tools/docs/session-resolution.md`, `tddy-agent-launch/docs/agent-token-renewal.md`,
      supervisor feature doc
- [ ] Radxa-cm5-io smoke re-run: `tddy-tools send` from a `mantas` agent succeeds (operator)

## Verification

- `./dev cargo test -p tddy-agent-launch --lib` — 563 passed, including the 13 red-phase tests
  for the user session home, pointer and token renewal
- `./dev cargo test -p tddy-session-lifecycle --lib` — green once `target/debug/tddy-tools`
  is built (the `./test` script builds it; four `stack_child_spawn` tests need that binary)
- `./dev cargo clippy -p tddy-agent-launch -p tddy-session-lifecycle --all-targets -- -D warnings`
  — clean

Out of scope, recorded in
[2026-12-23-supervised-tool-session-writes-into-the-daemon-data-dir.md](../todo/2026-12-23-supervised-tool-session-writes-into-the-daemon-data-dir.md):
tool sessions, whose whole record the daemon reads.
