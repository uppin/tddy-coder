# 2026-12-10 — The host-session service answers `SshKey` for a registered session

**Type:** Feature
**PR:** [#1191](https://github.com/uppin/tddy-coder/pull/1191) (`#key-unlock` 4/7)

`RegisteredSession` carries an `ssh_key_handler` beside its `github_credential_handler`, and
`HostSessionService` serves the `SSH_KEY_METHOD` beside `GITHUB_TOKEN_METHOD`: the request names the
session, the handler settles the key as that session's OS user, and the `SshKeyResponse` travels
back — a session whose host has no ssh-key handler is refused with `FAILED_PRECONDITION`, never
answered from an environment fallback.
