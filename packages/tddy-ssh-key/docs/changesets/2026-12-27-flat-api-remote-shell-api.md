# 2026-12-27 — The key settler speaks the port's api

**Type:** Refactor

- The crate now depends on `tddy-remote-shell`'s `:api` (`tddy_remote_shell_api`) instead of its
  implementation: the `RemoteShell` trait, `ShellAddress`, `TDDY_AGENT_LINK` and the exec values
  the key settler names are the interface's; the transports are not named here. `KeyRefusal`
  holds the interface's `ShellAddress`.
- The Bazel dep is `//packages/tddy-remote-shell/api:api`; the tests gain the testing part
  (`tddy-remote-shell-testing`) for the in-memory double, which the removed `test-support`
  feature used to carry. The Cargo manifest drops both `tddy-remote-shell` dependencies, and
  `Cargo.lock` loses the edges.
- Allowlist row `P347` (`tddy-ssh-key → tddy-remote-shell`) is cut, with its `MAY_STAY` line; the
  guard is green without it.
- Tests changed only their `use` paths; every suite kept its assertions and stayed green.

Node n6 of `#flat-api` (#1461; this node's `ShellAddress` is what n8's `KeyRefusal` consumes).
