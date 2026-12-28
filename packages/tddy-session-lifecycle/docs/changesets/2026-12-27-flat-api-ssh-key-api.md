# 2026-12-27 — The session wiring names key values through the key api

**Type:** Refactor

- The crate now names the key values its sessions' git legs use (`SshDestination`,
  `KeyOperation`, `PromptWait`, the prompt answer types) through `tddy-ssh-key`'s `:api`
  (`tddy_ssh_key_api`) instead of its implementation. The loader is not named here.
- The Bazel dep is `//packages/tddy-ssh-key/api:api`; the Cargo manifest drops the
  `tddy-ssh-key` dependency (the interface has no Cargo package; Bazel is the only build), and
  `Cargo.lock` loses the edge.
- Allowlist row `P309` (`tddy-session-lifecycle → tddy-ssh-key`) is cut, with its `MAY_STAY`
  line; the guard is green without it.
- Tests changed only their `use` paths; every suite kept its assertions and stayed green.

Node n8 of `#flat-api` (#1463).
