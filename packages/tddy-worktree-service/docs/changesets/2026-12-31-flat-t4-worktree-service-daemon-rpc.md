# 2026-12-31 — Worktree operations of the daemon's RPC handlers are behind ports

**Type:** Refactor (#1637, `#flat-t4` n23d)

- The api has `worktree_inspection::{WorktreeInspection, RemoteKeySettling, ListedWorktrees}`, and
  `SessionGitOpRunner::run_git_op` takes the git program.
- `GitHostWorktrees` implements them; `HostWorktrees` names them and `FilesystemSpaceProbe` as
  supertraits. The free `run_git_op` is private.
- `base_sync_cache` moved to `tddy-daemon-rpc`, its only user.
