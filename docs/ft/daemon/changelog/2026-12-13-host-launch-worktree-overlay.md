# 2026-12-13 — A target worktree carries its repository's own scripts

- A worktree on a Coder or SSH target can carry its own script set, cached
  per host and repository: `PutHostWorktreeLaunchScript` stores one bash
  file under the repository's key — its clone URL in any spelling, so the
  https, ssh and `.git` spellings of one repository share one set — and
  `GetHostWorktreeLaunchScripts` reads the set back with that key.
- A one-call start or resume on a new worktree of that repository installs
  the set into `<worktree>/.tddy/bin` inside the same remote call, before
  the agent launches, and the agent's `PATH` finds the worktree's bin
  before the host-wide `~/.tddy/bin`. A repository with no cached set
  starts exactly as before, with no extra remote call, and a host set
  never writes into a worktree.

(#1239, `#host-launch` 5/5)
