# 2026-12-30 — `tddy-spawn` still depends on `tddy-remote-shell` (row P344)

**Category:** Deferred — decided in the planning of PR #1603 (`#flat-t4` 50); node n50b
**Source:** `tools/flat-dependencies/allowlist/P344.json`

`packages/tddy-spawn/src/os_user_shell.rs` calls `run_to_end` and `stream` of `tddy-remote-shell`,
which start a child, read its pipes and wait for it under a deadline. That is I/O, so it cannot move
to a library: it needs a port in `tddy-remote-shell/contract`, implemented by `tddy-remote-shell`
and injected. The rest of the row is paths (ten contract types, `command_head` from
`tddy-remote-shell/redact`), not repointed before the port, since that would edit the file without
cutting the row.

**Why deferred:** the injection reaches 12 production sites in four crates and their suites, to cut
one row.

| Constructor | Production sites outside `tddy-spawn` |
|---|---|
| `OsUserShell::new` (5) | `tddy-agent-launch` `clone_planner.rs`, `session_ssh_key.rs`, `target_start_agent.rs`; `tddy-session-lifecycle` `user_tool_shells.rs`; `tddy-daemon` `settling_git_key_gate.rs` |
| `BackendUserRunner::new`, which builds one per run (8) | `tddy-agent-launch` `session_acting_identity.rs`; `tddy-daemon-rpc` `catalog.rs`; `tddy-session-lifecycle` `svc_host_builders.rs`, `svc_terminal_ports.rs` (2); `tddy-daemon` `mount.rs`, `mount_host.rs`, `telegram_ports.rs` |

Tests that build one: `tddy-spawn` `tests/os_user_shell.rs`, `tests/brokered_user_runner.rs` and a
unit test of `brokered_user_runner.rs` (those that run a command move to its `whole/wiring-tests`);
`tddy-agent-launch` `tests/support/rig.rs` and `session_acting_identity_tests.rs`; `tddy-daemon-rpc`
`tests/support/mod.rs` and `whole/wiring-tests/tests/repoint_local_gh_token.rs`;
`tddy-session-lifecycle` `whole/wiring-tests/tests/tool_session_local_gh.rs`; two files of
`tddy-telegram-control/whole/wiring-tests`.

**What closing it takes:** first cut `P30`, `P148` and `P308`, so the callers in
`tddy-agent-launch`, `tddy-daemon-rpc` and `tddy-session-lifecycle` take the `UserShells` and
`UserProcesses` ports instead of building the shell. Then only the wiring of `tddy-daemon` builds it
in production, and the port is one more constructor argument there.
