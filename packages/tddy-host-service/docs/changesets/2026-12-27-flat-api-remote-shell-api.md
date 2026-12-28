# 2026-12-27 — The Coder credentials the host service hands out are the port's api values

**Type:** Refactor

- The crate now depends on `tddy-remote-shell`'s `:api` (`tddy_remote_shell_api`) instead of its
  implementation: `CoderCredentials` and `CoderWorkspaceRef` are re-exported by the interface
  (`tddy_remote_shell::CoderCredentials` becomes `tddy_remote_shell_api::api::CoderCredentials`).
  The transports are not named here.
- The Bazel dep is `//packages/tddy-remote-shell/api:api`; the Cargo manifest drops the
  `tddy-remote-shell` dependency (the interface has no Cargo package; Bazel is the only build),
  and `Cargo.lock` loses the edge.
- Allowlist row `P191` (`tddy-host-service → tddy-remote-shell`) is cut, with its `MAY_STAY`
  line; the guard is green without it.
- Tests changed only their `use` paths; every suite kept its assertions and stayed green.

Node n6 of `#flat-api` (#1461).
