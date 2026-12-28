# 2026-12-27 — The Coder shell's secret is the interface's SecretString

**Type:** Refactor

- The crate now depends on `tddy-credentials`' `:api` (`tddy_credentials_api`) instead of its
  implementation: `CoderShell`'s session token is the interface's `SecretString` — redacted in
  `Debug`, wiped on drop. The vault, the throttle and the store are not named here.
- The Bazel dep is `//packages/tddy-credentials/api:api`; the Cargo manifest drops the
  `tddy-credentials` dependency (the api crates have no Cargo packages; Bazel is the only build of
  the interfaces), and `Cargo.lock` loses the edge.
- Allowlist row `P224` (`tddy-remote-shell → tddy-credentials`) is cut, with its `MAY_STAY` line;
  the guard is green without it.
- Tests changed only their `use` paths; every suite kept its assertions and stayed green.

Node n3 of `#flat-api` (#1458).
