# 2026-12-09 — The OS-user shell, and the clone environment goes batch mode

**Type:** Feature

`#key-unlock` node 1 (PR #1187). See [the cross-package entry](../../../../docs/dev/changesets/2026-12-09-key-unlock-agent-key-loader.md).

- `os_user_shell::OsUserShell`: the daemon host as a session's OS user behind the `RemoteShell`
  port — fork + setuid on the forked-worker backend, the supervisor's relayed spawn
  (`SpawnRelayed`) on the supervised one, `SSH_AUTH_SOCK` on every command.
- `CloneSshEnv::in_batch_mode()` replaces the askpass environment: `BatchMode=yes`, the agent
  socket, and no `SSH_ASKPASS*` or `TDDY_ASKPASS_*` variable ever set on a clone again.
- The relayed spawn does not carry the child's stderr, so a supervised load's failure report is
  opaque — recorded in the clone passphrase verification-gaps entry.
