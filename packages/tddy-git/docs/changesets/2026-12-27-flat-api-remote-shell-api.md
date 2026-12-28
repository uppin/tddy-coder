# 2026-12-27 — A remote checkout runs its commands through the port's api

**Type:** Refactor

- The crate now depends on `tddy-remote-shell`'s `:api` (`tddy_remote_shell_api`) instead of its
  implementation: `remote_checkout.rs`'s `ExecRequest`, `ExecOutput` and the `RemoteShell` trait
  the remote worktree setup takes are the interface's. The transports are not named here.
- The Bazel dep is `//packages/tddy-remote-shell/api:api`; the Cargo manifest drops the
  `tddy-remote-shell` dependency (the interface has no Cargo package; Bazel is the only build),
  and `Cargo.lock` loses the edge.
- Allowlist row `P176` (`tddy-git → tddy-remote-shell`) is cut, with its `MAY_STAY` line; the
  guard is green without it.
- Tests changed only their `use` paths; every suite kept its assertions and stayed green.

Node n6 of `#flat-api` (#1461).
