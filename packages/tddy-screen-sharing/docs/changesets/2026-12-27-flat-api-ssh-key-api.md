# 2026-12-27 — The desktop vault prompt reads the passphrase answer through the key api

**Type:** Refactor

- The crate now names the passphrase answer its host-prompt registry records
  (`Passphrase`) through `tddy-ssh-key`'s `:api` (`tddy_ssh_key_api`) instead of its
  implementation. The loader is not named here.
- The Bazel dep is `//packages/tddy-ssh-key/api:api`; the Cargo manifest drops the
  `tddy-ssh-key` dependency (the interface has no Cargo package; Bazel is the only build), and
  `Cargo.lock` loses the edge.
- Allowlist row `P239` (`tddy-screen-sharing → tddy-ssh-key`) is cut, with its `MAY_STAY` line;
  the guard is green without it.
- Tests changed only their `use` paths; every suite kept its assertions and stayed green.

Node n8 of `#flat-api` (#1463).
