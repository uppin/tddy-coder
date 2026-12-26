# 2026-12-26 — The lib tests run in parallel

**Type:** Fix

Every test that publishes on the agent roster takes its revision from one counter (`crate::next_roster_rev`): the
roster drops an older snapshot, so a fixed revision broke the tests run after it.
`spawn_conversation_errors_when_tddy_socket_is_unset` is `#[serial]`.

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-26-bazel-only-rust-dev-scripts.md).
