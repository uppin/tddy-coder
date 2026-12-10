# 2026-12-10 — A session's identity carries its `ssh-key` handler

**Type:** Feature
**PR:** [#1191](https://github.com/uppin/tddy-coder/pull/1191) (`#key-unlock` 4/7)

`DaemonSessionHost::session_identity` builds the session's `ssh-key` handler beside its
`github-token` handler: the owner is the GitHub user the session token resolves to, the asker is the
daemon's own askpass endpoint, the shell runs as the session's OS user through the daemon's spawn
backend with the user's own agent socket, and the lifetime and askpass site come from `ssh_keys`
config and the installed `tddy-askpass` sibling. A session whose token names no owner, or a host
with no askpass endpoint, starts without the handler — logged — and its agent's `ssh-key` requests
are refused readably rather than answered from an environment fallback.
