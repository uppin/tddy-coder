# 2026-12-27 — The terminal suites leave for the `tddy-coder` rig

**Type:** Refactor

`livekit_terminal_rpc` and `terminal_service_livekit` are replaced by one suite in `packages/tddy-e2e/livekit`, which
starts the program instead of a participant inside the test. 22 contract suites stay pinned by `livekit_test_placement`.
The `rpc_demo` example came from `tddy-e2e`. See the
[cross-package entry](../../../../docs/dev/changesets/2026-12-27-livekit-terminal-suites-on-the-coder-rig.md).
