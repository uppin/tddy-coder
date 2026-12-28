# 2026-12-27 — The screen reader leaves the testkit

**Type:** Refactor

`screen_parser` and `input_encoding` are the package `tddy-e2e-screen`, so that a client of a running program can use them
without linking `tddy-service`. The testkit re-exports both, and its users do not change. `tests/large_echo_direct.rs`
came from `tddy-e2e`, and shares the stub presenter in `tests/support` with `tests/virtual_tui.rs`. See the
[cross-package entry](../../../../docs/dev/changesets/2026-12-27-terminal-suites-on-the-coder-rig.md).
