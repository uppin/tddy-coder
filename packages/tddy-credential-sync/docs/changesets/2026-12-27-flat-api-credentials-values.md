# 2026-12-27 — The sync engine reads the credential values through the interface

**Type:** Refactor

- The crate now depends on `tddy-credentials`' `:api` (`tddy_credentials_api`) instead of its
  implementation: the records (`CredentialRecord`, `Tombstone`, `VaultEntry`, `AccountId`,
  `ProviderId`) and the secrets (`SecretString`, `SecretBytes`) it reconciles and seals are the
  interface's values. The vaults, the throttle and the store are not named here.
- The Bazel dep is `//packages/tddy-credentials/api:api`; the Cargo manifest drops the
  `tddy-credentials` dependency (the api crates have no Cargo packages; Bazel is the only build of
  the interfaces), and `Cargo.lock` loses the edge.
- Allowlist row `P99` (`tddy-credential-sync → tddy-credentials`) is cut, with its `MAY_STAY`
  line; the guard is green without it.
- Tests changed only their `use` paths; every suite kept its assertions and stayed green.
- First `oversized-file-engine` record: `engine.rs` measures 529 production lines, unchanged by
  this PR (the file gained only `use`-path and doc-link rewrites).

Node n3 of `#flat-api` (#1458).
