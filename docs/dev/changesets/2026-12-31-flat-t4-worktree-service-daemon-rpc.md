# 2026-12-31 — The daemon's RPC handlers ask ports for worktree operations

**Type:** Refactor (#1637, `#flat-t4` n23d)

- `tddy-daemon-rpc` runs git operations, worktree removal and clean, sync reads and file reads through
  ports of the worktree api. `GitHostWorktrees` implements them; the daemon installs it, including as
  the session git-operation runner.
- A host given none refuses by name: nothing is skipped.
- Suites that need the real operations are the wiring part `tddy-daemon-rpc/whole/worktree-tests`.
- Allowlist row P153 is cut.
