# 2026-12-27 — The ssh-key loader gets an api of its key values and the key-settling port

**Type:** Refactor

- `tddy-ssh-key` gains its `:api` (`tddy_ssh_key_api`, built from `api/`): the key values its
  callers name — `SshDestination` (with `of_git_url`), `KeySite`, `KeyLoading`, `GitKey`,
  `KeyRefusal` (its `status()` through `tddy-rpc`), `KeyLifetime`, `Passphrase`,
  `AskpassOutcome`, `PromptWait`, `KeyOperation`, `PromptContext`, `PassphraseRequest`,
  `OperatorPassphrase`, `KeyPrompting`, `MAX_PASSPHRASE_TRIES` — and the new `KeySettler` port
  (the settle-ask-load-check-again work its callers hold as a port; the loader fills it in
  tranche 3, row `P31`). `ShellAddress` comes from n6's remote-shell api; `KeyRefusal` carries
  it. The crate depends on the api and re-exports it.
- A `login-run` library part (`tddy-ssh-key-login-run`, `crates.json` row `library`) holds
  `target_login_run` and the POSIX shell quoting it needs (`shell_single_quote`, once
  `tddy-core`'s, reached through `tddy-git`'s `ssh_exec` re-export); `tddy-ssh-key` drops its
  `tddy-core` edge. The `login-run` crate is registered in the root BUILD's
  `workspace-cargo-files` filegroup, so the workspace `cargo metadata` tests see it.
- `SettlingGitKeyGate` moves from `tddy-daemon-rpc` (`src/git_key_gate.rs`) to `tddy-daemon`
  (`runtime/mount_host/settling_git_key_gate.rs`, beside the code that builds it, re-exported
  from the crate root), with its acceptance suite; the daemon's `test_bins` gains
  `tddy-askpass` and daemon-rpc's loses it, and `askpass_helper_shipping`'s package list, the
  root `e2e-root-files` and the acceptance lists (`daemon-rpc.txt`, `flat-api-actions-api.txt`,
  `flat-api-remote-shell-api.txt`, this node's) name `tddy-daemon`.
- Ten allowlist rows are cut and their `MAY_STAY` lines with them — `P3` (`tddy-accounts`),
  `P110` (`tddy-daemon-kernel`), `P149` (`tddy-daemon-rpc`), `P194` (`tddy-host-service`),
  `P239` (`tddy-screen-sharing`), `P309` (`tddy-session-lifecycle`), `P346` (`tddy-ssh-key` →
  `tddy-core`), `P381` (`tddy-tools`), `P409` (`tddy-worktree-service`), `T6` (`tddy-daemon-auth`,
  its tests) — and the flat-dependency guard is green with the rows deleted. `crates.json` gains
  the `tddy-ssh-key/login-run` row.
- The nine callers depend on the api alone (`//packages/tddy-ssh-key/api:api`); their Cargo
  manifests drop the `tddy-ssh-key` dependency (the interface has no Cargo package; Bazel is the
  only build of the interfaces), and `Cargo.lock` loses the edges. Kept for tranche 3: `P31`
  (`tddy-agent-launch` settles keys; about nine of its test files move with the `KeySettler`
  fill).
- `tddy-agent-launch`'s dead re-export of `key_settle`/`target_git_key` is deleted — no consumer
  anywhere, and the modules are private in the implementation now. The crate keeps the
  implementation (`P31`).
- No behaviour change: every existing test kept its assertions; a test changed only its `use`
  paths and the targets it depends on.
- File-length gate (measured): no file this PR touched crossed the 500-production-line budget.
  Already at or over it: `tddy-daemon`'s `runtime/mount_host.rs` (553 → 556, record row added;
  the split stays deferred — open `#flat-api`/`#flat-ports` nodes share the file), and not grown
  by this PR: `tddy-host-service`'s `host_prompts.rs` (571) and `operator_prompt_store.rs`
  (594), `tddy-screen-sharing`'s `screen_sharing_service_tests.rs` (1401) and
  `tools/flat-dependencies`' `guard_test.py` (1058 → 1048, improved by the row cuts) — record
  rows added where the packages carry the records.

Node n8 of `#flat-api` (#1463), stack `credentials-values` position 3 of 3 (n3 · n6 · n8).
