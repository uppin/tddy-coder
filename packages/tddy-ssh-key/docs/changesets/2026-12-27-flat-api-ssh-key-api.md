# 2026-12-27 — The crate gets an api of its key values, the key-settling port and a login-run library

**Type:** Refactor

- The crate gains its `:api` (`tddy_ssh_key_api`, built from `api/`): `SshDestination` (with
  `of_git_url`), `KeySite`, `KeyLoading`, `GitKey`, `KeyRefusal` (its `status()` through
  `tddy-rpc`), `KeyLifetime`, `Passphrase`, `AskpassOutcome`, `PromptWait`, `KeyOperation`,
  `PromptContext`, `PassphraseRequest`, `OperatorPassphrase`, `KeyPrompting`,
  `MAX_PASSPHRASE_TRIES`, and the new `KeySettler` port — the settle-ask-load-check-again work
  its callers hold as a port, filled by the loader in tranche 3 (row `P31`). `ShellAddress`
  comes from the remote-shell api; `KeyRefusal` carries it. The key modules moved from `src/`
  into `api/`; the crate depends on the api and re-exports it.
- A `login-run` library part (`tddy-ssh-key-login-run`, `crates.json` row `library`) holds
  `target_login_run` and `shell_single_quote` (once `tddy-core`'s, reached through `tddy-git`'s
  `ssh_exec` re-export); the crate keeps the `login_run::` path its callers use and drops its
  `tddy-core` edge. The `login-run` crate is registered in the root BUILD's
  `workspace-cargo-files` filegroup.
- `tddy-ssh-key`'s own allowlist row `P346` (to `tddy-core`) is cut, with its `MAY_STAY` line;
  the guard is green without it.
- No behaviour change: every existing test kept its assertions; a test changed only its `use`
  paths and the targets it depends on.

Node n8 of `#flat-api` (#1463), stack `credentials-values` position 3 of 3 (n3 · n6 · n8).
