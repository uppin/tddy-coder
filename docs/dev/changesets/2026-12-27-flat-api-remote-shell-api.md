# 2026-12-27 — The remote-shell port gets an api, a redaction library and its in-memory shell

**Type:** Refactor

- `tddy-remote-shell` gains its `:api` (`tddy_remote_shell_api`, built from `api/`): the
  `RemoteShell` port and the values its callers name, re-exported from the crate's new
  `contract` part (`tddy-remote-shell-contract`), plus the Coder values `CoderCredentials` (its
  token the credentials api's `SecretString`, n3) and `CoderWorkspaceRef`, and `TDDY_AGENT_LINK`.
  A `redact` library part (`tddy-remote-shell-redact`) holds `command_head`,
  `scrub_credentials`, `tail` and `STDERR_TAIL_CHARS`; the transports stay in the crate, which
  re-exports the api.
- A `testing` part (`tddy-remote-shell-testing`, `testonly`) holds `InMemoryShell` and the
  contract suite every transport is held to. Because the guard lets a library for tests depend on
  a contract but not on an `:api`, the port trait and the values its signature names moved into
  the contract part, re-exported through the api; the testing part depends on the contract and
  the redaction library only. The removed `test-support` feature is replaced by it: a suite that
  needs the double names `tddy-remote-shell-testing`.
- Seven allowlist rows are cut and their `MAY_STAY` lines with them — `P62`
  (`tddy-cli-sessions`), `P176` (`tddy-git`), `P184` (`tddy-host-roster`), `P191`
  (`tddy-host-service`), `P328` (`tddy-session-split`), `P347` (`tddy-ssh-key`), `T12`
  (`tddy-daemon-rpc`, its tests) — and the flat-dependency guard is green with the rows deleted.
  `crates.json` gains the three part rows.
- The seven callers depend on the api alone (`//packages/tddy-remote-shell/api:api`); their Cargo
  manifests drop the `tddy-remote-shell` dependency (the interface has no Cargo package; Bazel is
  the only build), and `Cargo.lock` loses the edges. Kept for tranche 3: `P21` (`ShellFactory`),
  `P344` (`ChildRunner`), `P368` (the transports and redaction), `P407` (the transports), `P299`
  (its tests move to a wiring package).
- The kept-row callers whose suites stood on the removed `test-support` feature — `tddy-agent-launch`,
  `tddy-spawn`, `tddy-tool-engine`, `tddy-worktree-service` — move their tests onto the testing
  part; their production `use` paths of the port are unchanged, and their touched test targets
  joined this node's acceptance list.
- No behaviour change: every existing test kept its assertions; a test changed only its `use`
  paths and the targets it depends on.
- File-length gate (measured): no file this PR touched crossed the 500-production-line budget.
  Already at or over it and not grown: `tddy-agent-launch`'s `cli_agent_steps_tests.rs` (907),
  `cli_session_pointer_unit_tests.rs` (716), `target_tmux_tab/tests.rs` (763),
  `target_start_agent/tests.rs` (560), `cli_session_worktree.rs` (637, record row added),
  `remote_agent_launch.rs` (1090 total, record row added) and `tddy-session-split`'s
  `service_util.rs` (651, record row added); three new `oversized-file-*` records (the four test
  modules) carry the alert.

Node n6 of `#flat-api`, stack `credentials-values` position 2 of 3 (#1461; n8 consumes
`ShellAddress` and the port).
