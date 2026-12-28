# 2026-12-27 — The launch suites stand the port's double in from the testing part

**Type:** Refactor

- The crate's suites now take `InMemoryShell` from `tddy-remote-shell-testing`, the testing part
  (`testonly`), instead of the removed `test-support` feature of `tddy-remote-shell`; the
  production `use` paths of the port are unchanged. The Cargo manifest drops the
  `tddy-remote-shell` test dependency, and `Cargo.lock` loses the edge.
- The dev dependency is `//packages/tddy-remote-shell/testing:tddy-remote-shell-testing`.
- Row `P21` (`tddy-agent-launch → tddy-remote-shell`, the `ShellFactory`) is kept for tranche 3;
  the touched test targets joined the `#flat-api` 6/9 node's acceptance list.
- Tests changed only their `use` paths; every suite kept its assertions and stayed green.

Node n6 of `#flat-api` (#1461).
