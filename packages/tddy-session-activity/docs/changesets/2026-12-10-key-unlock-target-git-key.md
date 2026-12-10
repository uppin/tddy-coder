# 2026-12-10 — `SettleOwnSshKey`: an agent's git on a target settling its own session's key

**Type:** Feature
**PR:** [#1196](https://github.com/uppin/tddy-coder/pull/1196) (`#key-unlock` 7/7)

The activity service gains `SettleOwnSshKey` (`service/own_session_ssh_key.rs`): the caller is
`tddy-tools git-ssh`, run by a target session's agent, authenticated exactly as `RenameOwnSession`
is — the session-type check (`operator_notify`), then the `hook_token` comparison — so an agent can
settle a key for its own session and no other. The settling itself is the host's, through the
`OwnSessionSshKeys` port (`settle(os_user, session_id, request) -> SshKeyResponse`,
`SharedOwnSessionSshKeys` as the shared handle, installed with
`ActivityServiceImpl::with_own_session_ssh_keys`); with none installed the host refuses. The
answer's outcome — `READY`, `REFUSED` with its reason, `EXPIRED`, `CANCELLED` — carries no secret.
Shipped state: [A target session's git key](../../../docs/ft/daemon/target-session-ssh-key.md).
