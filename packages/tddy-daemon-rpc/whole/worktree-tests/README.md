# tddy-daemon-rpc-whole-worktree-tests

Flat-dependency class: `wiring_tests_only` (`testonly`). The suites of `tddy-daemon-rpc` that run the
real worktree operations of `tddy-worktree-service`, so `tddy-daemon-rpc` itself depends only on
`//packages/tddy-worktree-service/api` and `rules` (`P153` cut).

They share `tddy-daemon-rpc/tests/support` with `#[path]`. Its hosts install `GitHostWorktrees`, the
git-operation runner and the size calculator when the `real-worktrees` feature is on, which this part
(and `whole/wiring-tests`) turns on. `tddy-daemon-rpc`'s own suites have none, and
`tests/worktree_operations_refusal_acceptance.rs` pins that each refuses by name.
