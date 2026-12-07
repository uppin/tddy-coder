# 2026-12-06 — Remote-git LiveKit test follows the auth builder split

**Type:** Feature

`remote_git_livekit_acceptance.rs` dropped the `minter` parameter from its `build_auth_entries*` call
sites (and its now-unused `TheDaemonsMinter` fixture with it) — the room-JWT mint moved to the
session identity in `tddy-daemon-auth`. No behaviour change in this crate.
