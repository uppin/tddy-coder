# 2026-11-30 — Remote clone deadline

**Type:** Fix · **Packages:** `tddy-git`, `tddy-agent-launch`

**Why:** a start on Coder workspace `mantasi/remote-big` failed with
`git clone '<url>' '/home/coder/.tddy/repos/solidcraft-web' gave no answer within 60s`: the clone on
the target ran under the remote shell's 60 s `DEFAULT_EXEC_DEADLINE`.

**What changed:**

- `tddy-git` — `git clone` and `git -C <root> fetch --all` on the target run under
  `REMOTE_GIT_TRANSFER_DEADLINE` (4 h; the operator's call, since a clone's time depends on repository
  size and network), as `GIT_TERMINAL_PROMPT=0 GCM_INTERACTIVE=never git …`, so a missing credential
  fails at once with git's own words instead of hanging on the pty `coder ssh` always allocates.
  New `remote_worktree_setup_budget(start_budget) = max(start_budget, REMOTE_GIT_TRANSFER_DEADLINE)`.
- `tddy-agent-launch` — the wrap around `setup_remote_worktree` used `start.timeout`
  (`spawn_worker_request_timeout_secs`, default 300 s); it now uses `remote_worktree_setup_budget`.

**Tests:** `packages/tddy-git/tests/remote_checkout_acceptance.rs` — the clone and the fetch carry the
transfer deadline; both run non-interactively; a hung clone times out after the transfer deadline;
the setup budget never undercuts it.

**Deferred (backlog):**

- [`2026-11-30-session-start-deadline-cuts-a-long-remote-clone.md`](../todo/2026-11-30-session-start-deadline-cuts-a-long-remote-clone.md)
  — the whole start's `session_start_timeout_secs` (600 s) still cancels a first clone over ten minutes.
- [`2026-11-30-coder-exec-that-never-connects-reports-a-timeout.md`](../todo/2026-11-30-coder-exec-that-never-connects-reports-a-timeout.md)
  — a `coder ssh` that hangs before the command starts is reported as the command's timeout, not an
  unreachable target.

**Code issues:** `packages/tddy-agent-launch/docs/code-issues/oversized-file-cli-session-worktree.md`
filed (544 production lines; this change shrank it from 547).
