# 2026-12-10 — A session's `ssh-key` handler settles its agent's git key; the agent's git runs through the wrapper

**Type:** Feature
**PR:** [#1191](https://github.com/uppin/tddy-coder/pull/1191) (`#key-unlock` 4/7)

Added `session_ssh_key.rs`: `SessionSshKeyHandler` answers a local session's agent's `ssh-key`
request by settling the key as the session's OS user — `settle_key_for_ssh_host` over `OsUserShell`,
the owner asked with `PromptWait::MidSession` and the `{session, AgentGit}` context, the key loaded
for the configured lifetime — and answers `Ready`, `Refused` (the refusal's own words), `Expired` or
`Cancelled`. `agent_git_ssh_environment()` returns the `GIT_SSH_COMMAND` routing pair, and
`session_git_environment_of` now appends it, so a daemon-launched local agent's git reaches ssh
through the wrapper with no askpass helper, URL or token in its environment. The handler is threaded
beside `github-token` wherever that flows: `SessionIdentity.ssh_key`, the host-socket registration,
and the jail relay's identity (a sandboxed session reaches the same handler through its host-side
relay). The relay carries it regardless of which user's `gh` the relay reaches — it settles as the
session's OS user through the daemon's spawn backend.
