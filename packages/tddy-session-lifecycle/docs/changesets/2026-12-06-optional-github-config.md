# 2026-12-06 — Auth re-exports follow the session-identity split

**Type:** Feature

Test support updated for `tddy-daemon-auth`'s builder split: `test_util/signing.rs` and
`session_sync_livekit_acceptance.rs` dropped the `minter` parameter the builders no longer carry (the
room-JWT mint moved to the session identity). No behaviour change in this crate.
