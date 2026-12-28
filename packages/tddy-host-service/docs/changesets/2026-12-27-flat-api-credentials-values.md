# 2026-12-27 — The host-service tests read the token through the interface

**Type:** Refactor

- The crate's tests now reach `tddy-credentials` through its `:api` (`tddy_credentials_api`):
  the stand-in Coder account's token is the interface's `SecretString`. The tests name no vault.
  The production dep set is unchanged — the edge was already test-only.
- The Bazel `dev_deps` entry is `//packages/tddy-credentials/api:api`; the Cargo dev-dependency on
  `tddy-credentials` is dropped (the api crates have no Cargo packages; Bazel is the only build of
  the interfaces), and `Cargo.lock` loses the edge.
- Allowlist row `T18` (`tddy-host-service → tddy-credentials`) is cut, with its `MAY_STAY` line;
  the guard is green without it.
- Tests changed only their `use` paths; every suite kept its assertions and stayed green.

Node n3 of `#flat-api` (#1458).
