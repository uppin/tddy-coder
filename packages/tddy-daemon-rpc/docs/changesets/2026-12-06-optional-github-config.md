# 2026-12-06 — Cross-daemon token test follows the auth builder split

**Type:** Feature

`cross_daemon_session_token_acceptance.rs` dropped the `minter` parameter from its
`build_auth_entries*` call sites — the room-JWT mint moved to the session identity in
`tddy-daemon-auth`. No behaviour change in this crate.
