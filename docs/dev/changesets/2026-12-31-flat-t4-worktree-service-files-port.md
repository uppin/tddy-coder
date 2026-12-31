# 2026-12-31 — Worktree file reads are injected behind a port

**Type:** Refactor (#1636, `#flat-t4` n23c)

- The api of `tddy-worktree-service` has the port `WorktreeFiles` (the listing, a directory level, a
  UTF-8 read); `HostWorktrees` names it as a supertrait, so a host is given nothing more.
- The values and path checks of a worktree read are `tddy_worktree_service_rules::files`.
- `tddy-session-files` and `tddy-tool-engine` do not name `tddy-worktree-service`. The suites that run
  the real reads are wiring parts.
- A host given no worktree operations refuses a `SESSION_WORKTREE` document, `ReadSessionWorktree` and a
  path in another worktree of an orchestrator's reach, by name. The listing gate is never skipped.
- `ProjectHomePort::run_git_op` has no default body.
- Allowlist rows P278 and P370 are cut.
