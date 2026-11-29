# Changeset: remote-clone-deadline

Fix for a remote (SSH / Coder target) start whose first clone failed after the shell's one-minute
default: `coder target mantasi/remote-big: git clone '<url>' '/home/coder/.tddy/repos/solidcraft-web'
gave no answer within 60s; the command was stopped`.

## Responsibility

- `packages/tddy-git/src/remote_checkout.rs`: the target's `git clone` and `git -C <root> fetch --all`
  run under their own deadline, `REMOTE_GIT_TRANSFER_DEADLINE` (4 h), instead of
  `DEFAULT_EXEC_DEADLINE` (60 s).
- Both run non-interactively — `GIT_TERMINAL_PROMPT=0 GCM_INTERACTIVE=never git …` — so a missing
  credential fails at once with git's own words instead of waiting on the pty `coder ssh` always
  allocates.
- `packages/tddy-agent-launch/src/cli_session_worktree.rs`: the wrap around `setup_remote_worktree`
  used `start.timeout` (`spawn_worker_request_timeout_secs`, default 300 s), which would have cut the
  clone short. It now uses `remote_setup_budget(start.timeout)` = `max(start.timeout,
  REMOTE_GIT_TRANSFER_DEADLINE)`.

## Boundaries

- Does **not** change the whole-start deadline (`session_start_timeout_secs`, default 600 s), which
  still cancels a clone longer than ten minutes — see
  [`../todo/2026-11-30-session-start-deadline-cuts-a-long-remote-clone.md`](../todo/2026-11-30-session-start-deadline-cuts-a-long-remote-clone.md).
- Does **not** tell a Coder connection that never comes up from a slow command — see
  [`../todo/2026-11-30-coder-exec-that-never-connects-reports-a-timeout.md`](../todo/2026-11-30-coder-exec-that-never-connects-reports-a-timeout.md).
  A `coder ssh` that *exits* without running the command is already `Unreachable` with the CLI's words.
- `git worktree add`, the base probe and `test -d` keep the 60 s default.
- No fallbacks.

## Package docs to update at wrap

- `packages/tddy-git/docs/architecture.md` — remote checkout: transfer deadline and non-interactive git.
- `packages/tddy-agent-launch` docs — the remote setup budget.

## TODO

- [x] Failing tests — `remote_checkout_acceptance` (3 new), `remote_setup_budget_tests` (2 new)
- [x] Implementation — all new tests pass
- [x] TODO docs for the deferred items
- [ ] Wrap — package docs updated, this changeset removed
