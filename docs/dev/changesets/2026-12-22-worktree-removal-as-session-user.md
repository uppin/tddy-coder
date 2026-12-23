# 2026-12-22 — Worktree preview and removal on close, delete, and cancel run as the session user

**Type:** Fix
**Packages:** `tddy-worktree-service`, `tddy-session-activity`, `tddy-session-split`, `tddy-agent-launch`, `tddy-session-lifecycle`

On a supervised host where `tddy-daemon` runs under its own unprivileged service account, closing,
deleting, or cancelling the start of a session previously ran `git status`, `git log`, `git
symbolic-ref`, `git worktree remove`, `git worktree prune`, and `remove_dir_all` inside the daemon
process against the session user's repository and worktrees. Git refused with *"detected dubious
ownership"*, and the `remove_dir_all` fallback discarded its `PermissionDenied` error while logging
that the worktree was removed.

- Added `force_remove_worktree_via_shell`, `remove_session_worktree_via_shell`, and
  `prune_worktree_registration_via_shell` in `tddy-worktree-service::target_worktrees`.
- Split in-process worktree cleanup into `tddy-session-activity::session_deletion::worktree_cleanup`
  with honest `FallbackRemovalOutcome` reporting (`remove_dir_all` failures are logged as warnings
  and never prune or claim removal), and added `delete_session_directory_keeping_worktree`.
- Added `tddy-session-split::as_user_session_deletion::delete_session_directory_as_user` and wired
  `DeleteSession`, cancelled-start teardown, and failed jailed-codebase teardown through it.
- Routed `PreviewCloseSession` and `CloseSession` host worktree reads, conversation directory
  listings, and worktree removals through `OsUserShell` on supervised cross-user hosts.
- Closed `docs/dev/todo/2026-12-21-supervised-close-path-git-as-user.md` and narrowed
  `docs/dev/todo/2026-12-21-supervised-agent-clone-and-cancel-worktree-as-user.md` to agent clones.

Details:
[`packages/tddy-worktree-service/docs/changesets/2026-12-22-worktree-removal-as-session-user.md`](../../../packages/tddy-worktree-service/docs/changesets/2026-12-22-worktree-removal-as-session-user.md),
[`packages/tddy-session-split/docs/changesets/2026-12-22-worktree-removal-as-session-user.md`](../../../packages/tddy-session-split/docs/changesets/2026-12-22-worktree-removal-as-session-user.md),
[`packages/tddy-session-lifecycle/docs/changesets/2026-12-22-worktree-removal-as-session-user.md`](../../../packages/tddy-session-lifecycle/docs/changesets/2026-12-22-worktree-removal-as-session-user.md).
