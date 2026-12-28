# 2026-12-27 — The split's shells are the port's api type

**Type:** Refactor

- The crate now depends on `tddy-remote-shell`'s `:api` (`tddy_remote_shell_api`) instead of its
  implementation: `service_util.rs` and the wiring take `&dyn RemoteShell` of the interface; the
  transports are not named here.
- The Bazel dep is `//packages/tddy-remote-shell/api:api`; the Cargo manifest drops the
  `tddy-remote-shell` dependency (the interface has no Cargo package; Bazel is the only build),
  and `Cargo.lock` loses the edge.
- Allowlist row `P328` (`tddy-session-split → tddy-remote-shell`) is cut, with its `MAY_STAY`
  line; the guard is green without it.
- Tests changed only their `use` paths; every suite kept its assertions and stayed green.
- File-length gate (measured): `service_util.rs` measures 651 production lines, unchanged by this
  PR (its `oversized-file-service-util` record carries the row).

Node n6 of `#flat-api` (#1461).
