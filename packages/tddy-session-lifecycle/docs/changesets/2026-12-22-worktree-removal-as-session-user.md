# 2026-12-22 — Close preview and close removal route worktree git through OsUserShell

- Added `read_host_worktree_via_shell`, `read_host_worktree_for_user`,
  `remove_local_worktree_via_shell`, `remove_conversation_worktree_without_base_for_user`, and
  `conversation_directory_names_via_shell` in `svc_close_session/worktree_reads.rs`.
- Wired `close_plan.rs`, `conversation_worktrees.rs`, `svc_close_session.rs`, and `close_task.rs`
  to route host worktree reads, conversation directory scans, and forced removals through
  `OsUserShell` on supervised cross-user hosts.
- Added 3 unit tests in `svc_close_session/worktree_reads.rs`.
