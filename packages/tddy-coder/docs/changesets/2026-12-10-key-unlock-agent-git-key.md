# 2026-12-10 — A tool session relays its agent's `ssh-key` requests to the daemon

**Type:** Feature
**PR:** [#1191](https://github.com/uppin/tddy-coder/pull/1191) (`#key-unlock` 4/7)

`ToolHostHandlers` binds a `DaemonRelaySshKey` beside the `github-token` relay when the daemon
handed the session a host socket and a session id: the agent's `ssh-key` request is forwarded to the
host-session service naming this session, and the `SshKeyResponse` (never a secret) is answered back
to the agent's `git-ssh` wrapper. Without the socket or the id nothing is bound and the listener
refuses the verb — the wrapper then fails the git readably.
