# 2026-12-22 — Shell-routed worktree removal helpers for supervised session users

- Added `force_remove_worktree_via_shell`, `remove_session_worktree_via_shell`,
  `prune_worktree_registration_via_shell`, and `WorktreeRemovalOutcome` to `target_worktrees.rs`.
- Delegated `remove_target_worktree` to `force_remove_worktree_via_shell` while supporting
  arbitrary `<repo>` paths (such as nested `.worktrees/<project>/home`).
- Added 4 unit tests in `target_worktrees.rs`.
