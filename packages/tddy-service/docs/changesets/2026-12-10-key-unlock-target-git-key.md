# 2026-12-10 — `SettleOwnSshKey` on the activity service

**Type:** Feature
**PR:** [#1196](https://github.com/uppin/tddy-coder/pull/1196) (`#key-unlock` 7/7)

`activity.proto` gains `rpc SettleOwnSshKey(SettleOwnSshKeyRequest) returns (SettleOwnSshKeyResponse)`:
`SettleOwnSshKeyRequest { session_id, hook_token, os_user, host, options }`,
`SettleOwnSshKeyResponse { outcome, reason }` and `OwnSshKeyOutcome` (`READY`, `REFUSED`,
`EXPIRED`, `CANCELLED`). The target agent's wrapper reaches its daemon over the same own-session
path `tddy-tools rename-session` and `notify` use, authenticated by the hook token. Nothing secret
crosses it in either direction. Shipped state:
[A target session's git key](../../../docs/ft/daemon/target-session-ssh-key.md).
