# 2026-12-27 — The vault-backoff suite names the prompt vocabulary through the key api

**Type:** Refactor

- The crate's `vault_backoff_shared_acceptance` now names the prompt vocabulary it shares with
  the accounts vault gate (`AskpassOutcome`, `Passphrase`, `PromptWait`) through `tddy-ssh-key`'s
  `:api` (`tddy_ssh_key_api`) instead of its implementation. The edge was already test-only.
- The Bazel `dev_deps` entry is `//packages/tddy-ssh-key/api:api`; the Cargo dev-dependency on
  `tddy-ssh-key` is dropped (the interface has no Cargo package; Bazel is the only build), and
  `Cargo.lock` loses the edge.
- Allowlist row `T6` (`tddy-daemon-auth → tddy-ssh-key`, tests) is cut, with its `MAY_STAY`
  line; the guard is green without it.
- Tests changed only their `use` paths; every suite kept its assertions and stayed green.

Node n8 of `#flat-api` (#1463).
