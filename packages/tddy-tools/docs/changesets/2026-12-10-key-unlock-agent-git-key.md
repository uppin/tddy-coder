# 2026-12-10 — The `tddy-tools git-ssh` wrapper: a session agent's ssh asks before it runs

**Type:** Feature
**PR:** [#1191](https://github.com/uppin/tddy-coder/pull/1191) (`#key-unlock` 4/7)

Added the `git-ssh` subcommand — the `GIT_SSH_COMMAND` a session's agent runs git with. It parses
git's ssh arguments into an `SshDestination` (the host, the options before it, `user@` as `-l
user`), asks the session host over `TDDY_SOCKET` to make that destination's key usable, and execs
`ssh -o BatchMode=yes` with git's original arguments once the host answers ready. A refusal exits
non-zero with the host's own words; an expired or cancelled prompt exits non-zero naming the host
and the inbox; no session to ask fails readably without running ssh. While the host has not
answered within a short grace (500 ms) it prints exactly one waiting line, naming the host and the
inbox — the request is unary, so never a second line. git's ssh-variant probe (`ssh -G`) is answered
by running ssh itself, without settling: a config query connects to nothing and must not prompt.
