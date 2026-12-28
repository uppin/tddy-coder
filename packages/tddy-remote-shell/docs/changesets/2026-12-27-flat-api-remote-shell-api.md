# 2026-12-27 — The remote-shell port gets an api, a redaction library and its in-memory shell

**Type:** Refactor

- The crate is now three parts beside its transports. `contract` (`tddy-remote-shell-contract`)
  holds the port itself: the `RemoteShell` trait and the values its signature names —
  `ExecRequest`, `ExecOutput`, `ShellAddress`, `ShellStdin`/`ShellOutput`, `FileMode`,
  `StreamedExec`/`StreamedExit`, `InteractiveCommand`/`InteractiveExit`, `RemoteShellError`,
  `UnreachableKind`, `AgentForwarding`, `ExecObserver`, `DEFAULT_EXEC_DEADLINE` and the
  recorded-call values (`RemoteCallSink`, `InteractiveCall`, `RemoteCallId`/`Start`/`Report`/
  `Outcome`). `api` (`tddy_remote_shell_api`, built from `api/`) re-exports the contract and adds
  the Coder values — `CoderCredentials` (its token the credentials api's `SecretString`),
  `CoderWorkspaceRef` — and `TDDY_AGENT_LINK`. `redact` (`tddy-remote-shell-redact`) holds
  `command_head`, `scrub_credentials`, `tail` and `STDERR_TAIL_CHARS`. The transports
  (`SshShell`, `CoderShell`, `LocalShell`, `RecordedShell`, `PinnedAgentShell`) stay in the
  crate, which depends on the api and re-exports it.
- `testing` (`tddy-remote-shell-testing`, `testonly`) holds `InMemoryShell`, the scriptable
  double of the port, and `contract::assert_behaves_like_a_remote_shell`, the contract suite
  every transport is held to. A library for tests may depend on a contract but never on an
  `:api` (the flat-dependency guard), which is why the port trait and the values its signature
  names live in the contract part; the testing part depends on the contract and the redaction
  library only. The crate's `test-support` feature is gone.
- Seven allowlist rows are cut and their `MAY_STAY` lines with them — `P62`
  (`tddy-cli-sessions`), `P176` (`tddy-git`), `P184` (`tddy-host-roster`), `P191`
  (`tddy-host-service`), `P328` (`tddy-session-split`), `P347` (`tddy-ssh-key`), `T12`
  (`tddy-daemon-rpc`, its tests) — and the flat-dependency guard is green with the rows deleted.
  `crates.json` gains the three part rows (`contract`, `library`, `library_for_tests`).
- The callers that need only the port and its values now depend on the api alone
  (`//packages/tddy-remote-shell/api:api`); their Cargo manifests drop the `tddy-remote-shell`
  dependency (the interface has no Cargo package; Bazel is the only build), and `Cargo.lock`
  loses the edges. Kept for tranche 3: `P21` (`tddy-agent-launch`, `ShellFactory`), `P344`
  (`tddy-spawn`, `ChildRunner`), `P368` (`tddy-tool-engine`, the transports and redaction), `P407`
  (`tddy-worktree-service`, the transports), `P299` (`tddy-session-lifecycle`, its tests move to a
  wiring package).
- The kept-row callers whose suites stood on the removed `test-support` feature move their tests
  onto the testing part; their production `use` paths of the port are unchanged. Their touched
  test targets joined this node's acceptance list.
- No behaviour change: every existing test kept its assertions; a test changed only its `use`
  paths and the targets it depends on.

Node n6 of `#flat-api`, stack `credentials-values` position 2 of 3 (#1461; n8 consumes
`ShellAddress` and the port).
