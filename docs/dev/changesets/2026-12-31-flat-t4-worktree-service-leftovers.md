# 2026-12-31 — Worktree removal, loss reads, measurement and sizes are injected behind ports

**Type:** Refactor (#1635, `#flat-t4` n23b)

- `tddy-worktree-service/rules` (crate `tddy_worktree_service_rules`) holds what a caller decides without
  starting a process. The api holds the session host's ports (`HostWorktrees`, `ProjectWorktreeSizes`);
  `tddy-worktree-service` implements them and `tddy-daemon` installs them.
- The home worktree and a cut's base commit are part of `tddy-git`'s `GitPlumbing`.
- A host given no worktree operations refuses by name. A removal is never skipped.
- `tddy-session-lifecycle`, `tddy-agent-launch` and `tddy-session-activity` do not name
  `tddy-worktree-service`. The suites that run the real operations are wiring parts.
- Allowlist rows P316, P37 and P256 are cut.
