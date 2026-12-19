# 2026-12-18 — Session pointers live in tddy home behind per-session PATH wrappers

No session writes `.tddy/session.json` into a repository or worktree anymore, and `tddy-tools` never walks up from the working directory. Each session keeps `session.json` under `<tddy_home>` and hands its agent a per-session `bin/tddy-tools` wrapper on `PATH` that passes `--session-file`, so shell tools (`submit`, `notify`, `rename-session`, `send`, `monitor`, `git-ssh`) work from any directory, never collide across sessions in one repo, and never inherit a parent repo's pointer — with zero `TDDY_*` variables on agent processes.

- Updated: [Claude CLI Session](../claude-cli-session.md), [Cursor CLI Session](../cursor-cli-session.md), [Session Agent Roster](../session-agent-roster.md), [Session Notifications](../session-notifications.md), [Managed Codebase Workflow](../../coder/managed-codebase-workflow.md).
- PR: [#1246](https://github.com/uppin/tddy-coder/pull/1246) (`#session-isolation` 4/5).
