# 2026-12-23 — A supervised tool session writes its session record into the daemon's data directory

**Category:** Known defect · **Open question for the operator**
**Source:** [2026-12-23-session-files-in-users-home.md](../1-WIP/2026-12-23-session-files-in-users-home.md)

## What happens

A tool session (`tddy-coder --daemon`, spawned by `tddy-supervisor`'s `SpawnSession` as the session
user) is told `--tddy-data-dir <daemon data dir>` and writes its whole session there: `.session.yaml`,
`changeset.yaml`, workflow state, logs (`packages/tddy-spawn/src/spawner.rs`
`child_logs_base_dir`, the spawn argv). On a supervised host that directory belongs to the daemon's
account, so the user's process cannot create anything in it. `write_owner_only_session_file` also
creates the agent def and provider route files as the daemon and `chown`s them to the user, which an
unprivileged daemon is refused.

## Why it was not fixed with the CLI agent files

The CLI-agent fix moves only files the *agent* reads (pointer, wrapper, token) into the user's
`~/.tddy/sessions/<id>/`; the daemon never needs to read those back. A tool session's files are the
opposite: they are the session record the **daemon** lists and reads (dozens of call sites), and the
user writes them. Moving them into a `0700` user home means every daemon read goes through the
supervisor (the audit's option (b)); keeping them in the daemon's tree means a user-writable
directory the daemon makes for the user (option (a) with a supervisor-created directory) or a split
of the tool session's record from its scratch files.

## Question for the operator

Which layout should a supervised tool session use: (a) a per-user directory the supervisor creates,
which the daemon can read; (b) the user's `~/.tddy` with daemon reads routed through the user's
shell; or (c) split the record (daemon-written) from the child's scratch and logs (user-written)?

- **Claimed by:** none
