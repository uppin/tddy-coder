# 2026-12-27 — The vault gate names the prompt vocabulary through the key api

**Type:** Refactor

- The crate now names the prompt vocabulary it shares with the key gate (`AskpassOutcome`,
  `Passphrase`, `PromptWait`, `#vault-prompt` 3/5) through `tddy-ssh-key`'s `:api`
  (`tddy_ssh_key_api`) instead of its implementation: `vault_gate.rs` reaches the interface.
  The loader itself is not named here.
- The Bazel dep is `//packages/tddy-ssh-key/api:api`; the Cargo manifest drops the
  `tddy-ssh-key` dependency (the interface has no Cargo package; Bazel is the only build), and
  `Cargo.lock` loses the edge.
- Allowlist row `P3` (`tddy-accounts → tddy-ssh-key`) is cut, with its `MAY_STAY` line; the
  guard is green without it.
- Tests changed only their `use` paths; every suite kept its assertions and stayed green.

Node n8 of `#flat-api` (#1463).
