# 2026-12-09 — The key loader lands in tddy-ssh-key, and the target key route goes

**Type:** Feature

`#key-unlock` node 1 (PR #1187). See [the cross-package entry](../../../../docs/dev/changesets/2026-12-09-key-unlock-agent-key-loader.md).

- The start clone settles its key before the clone runs (`ClonePlanner::settle_the_key` — in the
  cloner closure, awaited through the runtime handle) and clones in batch mode
  (`CloneSshEnv::in_batch_mode`: no askpass variables, no OpenSSH version gate).
- Target starts and resumes settle through `tddy_ssh_key::settle_git_key` with the configured
  lifetime (`LaunchSessions::the_target_key_loading`); the prompting carries the wait and the
  operation.
- The `target_git_key` and `target_key_passphrase` modules — the probe, the ssh-add load and the
  old prompting route — moved into `tddy-ssh-key` by the restructure engine and are deleted here;
  `remote_agent_launch`'s login-shell helper moved with them (`login_run`). Old-route tests
  deleted with the route; `target_git_key_acceptance` rewritten onto `settle_git_key` with every
  pinned behavior kept.
