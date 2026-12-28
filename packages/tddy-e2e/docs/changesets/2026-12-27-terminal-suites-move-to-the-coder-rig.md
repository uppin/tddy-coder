# 2026-12-27 — The terminal suites move to the `tddy-coder` rig

**Type:** Refactor

`grpc_terminal_rpc`, `grpc_concurrent_resize`, `grpc_reconnect_acceptance`, `virtual_tui_sessions`, `virtual_tui_snapshot`,
`pty_full_workflow` and `pty_clarification` are replaced by four suites in `coder/tests/` that start `tddy-coder` and read
its terminal. The screen parser and the input encoding are `screen/` (`tddy-e2e-screen`). `tddy-e2e` itself keeps no
suite, only the presenter that the LiveKit terminal suites use. See the
[cross-package entry](../../../../docs/dev/changesets/2026-12-27-terminal-suites-on-the-coder-rig.md).
