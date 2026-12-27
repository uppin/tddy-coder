# 2026-12-26 — The LiveKit suites run under Bazel against one shared server

**Type:** Architecture Change

This crate's two LiveKit suites — `tests/session_room_acceptance.rs` and, in the
`whole/tools-cli-tests` part, `session_sync_livekit_acceptance.rs` — are `livekit` Bazel targets:
`bazel test --config=livekit`, through `scripts/bazel-livekit.sh`, against one shared server, in
CI's `Rust LiveKit e2e tests` and nowhere else. The host-tools half of this crate's exclusion
record (`tmux`, `ssh`, `ssh-keygen`) is untouched.

See the [cross-package entry](../../../../../docs/dev/changesets/2026-12-26-bazel-only-rust-livekit-tests.md).
