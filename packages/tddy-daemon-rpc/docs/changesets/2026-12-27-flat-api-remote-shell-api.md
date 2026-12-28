# 2026-12-27 — The RPC layer's test shell is the testing part's double

**Type:** Refactor

- The crate's tests now take `InMemoryShell` from `tddy-remote-shell-testing`, the testing part
  (`testonly`), instead of the removed `test-support` feature of `tddy-remote-shell`; the
  production `use` paths of the port are unchanged. The Cargo manifest drops the
  `tddy-remote-shell` test dependency, and `Cargo.lock` loses the edge.
- The dev dependency is `//packages/tddy-remote-shell/testing:tddy-remote-shell-testing`.
- Test-only allowlist row `T12` (`tddy-daemon-rpc → tddy-remote-shell`) is cut, with its
  `MAY_STAY` line; the guard is green without it.
- Tests changed only their `use` paths; every suite kept its assertions and stayed green.

Node n6 of `#flat-api` (#1461).
