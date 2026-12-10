# 2026-12-10 — Session spawns admit the git ssh routing entry

**Type:** Feature
**PR:** [#1191](https://github.com/uppin/tddy-coder/pull/1191) (`#key-unlock` 4/7)

`SESSION_GIT_ENVIRONMENT_KEYS` admits `GIT_SSH_COMMAND` beside the commit identity and
`TDDY_GITHUB_SOURCE`: the daemon now computes the pair that points a session agent's git at its
session's `git-ssh` wrapper, and the spawn allowlist would have refused every session otherwise.
The value is a non-secret routing entry (`tddy-tools git-ssh`), the same class as the GitHub source.
