# 2026-12-09 — The OS-user shell's supervised seam is wiring-shaped, and its PTY stand-in is `sudo`

**Category:** Deferred work
**Source:** `#key-unlock` agent-key-loader (PR #1187) — `tddy-spawn/src/os_user_shell.rs`

`OsUserShell` (the daemon host as a session's OS user, behind the `RemoteShell` port) carries two
deliberate `TODO(agent-key-loader)` markers:

- **The relay socket's directory is a per-process temp one.** The production wiring should hand the
  daemon's own relay directory (the `RelayEndpoint::socket_dir` the coding-agent relays are given —
  created owner-only, swept) to the shell's `bind_private_relay_socket`, instead of
  `$TMPDIR/tddy-relay-<pid>`. A wiring seam, not a design one: the supervisor path is otherwise the
  same code `coding_agent_relay` uses.
- **`interactive()` runs the command through `sudo -u <user>`.** A PTY runner cannot setuid through
  argv the way the exec path's `pre_exec` can, so the terminal a PTY would drive is an argv-level
  stand-in. The key loader never uses `interactive`; the terminal work that first drives a host
  session's PTY through this shell decides the real mechanism (a relayed PTY, or a setuid helper).

The supervised exec path's missing stderr — which costs the load's failure report and its
wrong-passphrase retry — is recorded in
[the clone passphrase verification-gaps entry](2026-10-17-clone-passphrase-prompt-verification-gaps.md),
not here.

- **Claimed by:** none
