# tddy-daemon-rpc-whole-tool-tests

Flat-dependency class: `wiring_tests_only` (`testonly`). The suites of `tddy-daemon-rpc` that run
real exec tools of `tddy-tool-engine`, so that no suite under `tddy-daemon-rpc/tests` needs the
engine on its host.

They share `tddy-daemon-rpc/tests/support` with `#[path]`. Its hosts get the tool engine when the
`real-tools` feature is on, which this part (and `whole/wiring-tests` and `whole/worktree-tests`)
turns on. A suite that builds its own host passes `tddy_tool_engine::session_tools()` to it.

`real-worktrees` and `session-stores` are off here: `worktree_operations_refusal_acceptance` tests a
host without worktree operations.
