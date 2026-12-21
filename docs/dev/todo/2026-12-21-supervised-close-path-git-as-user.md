# 2026-12-21 — On a supervised host, closing a session runs git in the user's repository as the daemon

**Category:** Known defect
**Source:** the in-process spawn audit for the supervised mint fix (`fix/mint-conversation-as-session-user`)

## What happens

On a supervised host, every process the daemon starts for a user session should be spawned by the
supervisor as that user. The close path still runs git inside the daemon, in the user's worktree
and repository:

- `svc_close_session/worktree_reads.rs` — `git symbolic-ref` and `read_local_worktree_loss`
  (status and diff of the worktree being closed).
- `svc_close_session.rs` — `force_remove_worktree_under_repo`.
- The git status, diff and worktree-remove helpers in `tddy-worktree-service` that these call.

As the daemon's account, git refuses another user's repository (*"detected dubious ownership"*), and
removing the worktree needs write access to the user's checkout.

## Expected

On a supervised host, the close plan's reads and the close task's removal run through the session
user's shell (`supervised_shell_for_user` → `OsUserShell`). The daemon runs git itself only for its
own user, or when no supervisor brokers the host.

## Why deferred

Off the start, resume and tab paths that the mint fix and the tabs PR cover.
