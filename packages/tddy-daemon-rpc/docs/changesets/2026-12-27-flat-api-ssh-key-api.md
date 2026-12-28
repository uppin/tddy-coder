# 2026-12-27 — The RPC layer names key values through the key api, and its key gate moved to the daemon

**Type:** Refactor

- The crate now names the key values its git legs use (`SshDestination`, `KeyOperation`,
  `PromptWait`) through `tddy-ssh-key`'s `:api` (`tddy_ssh_key_api`) instead of its
  implementation. The loader is not named here.
- `SettlingGitKeyGate` moved out, to `tddy-daemon`'s `runtime/mount_host` — the crate that builds
  it — with its acceptance suite; the crate's `test_bins` loses `tddy-askpass` and its
  `nonhermetic_tests` loses the gate suite, and `askpass_helper_shipping`'s package list and the
  acceptance lists name `tddy-daemon` now.
- The Bazel dep is `//packages/tddy-ssh-key/api:api`; the Cargo manifest drops the
  `tddy-ssh-key` dependency (the interface has no Cargo package; Bazel is the only build), and
  `Cargo.lock` loses the edge.
- Allowlist row `P149` (`tddy-daemon-rpc → tddy-ssh-key`) is cut, with its `MAY_STAY` line; the
  guard is green without it.
- Tests changed only their `use` paths; every suite kept its assertions and stayed green.

Node n8 of `#flat-api` (#1463).
