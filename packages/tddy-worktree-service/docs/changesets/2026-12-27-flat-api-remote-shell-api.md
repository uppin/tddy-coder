# 2026-12-27 — The worktree suites stand the port's double in from the testing part

**Type:** Refactor

- The crate's suites (and `target_worktrees.rs`'s test module) now take `InMemoryShell` from
  `tddy-remote-shell-testing`, the testing part (`testonly`), instead of the removed
  `test-support` feature of `tddy-remote-shell`; the production `use` paths of the port are
  unchanged. The Cargo manifest drops the `tddy-remote-shell` test dependency, and `Cargo.lock`
  loses the edge.
- The dev dependency is `//packages/tddy-remote-shell/testing:tddy-remote-shell-testing`.
- Row `P407` (`tddy-worktree-service → tddy-remote-shell`, the transports) is kept for tranche 3.
- Tests changed only their `use` paths; every suite kept its assertions and stayed green.

Node n6 of `#flat-api` (#1461).
