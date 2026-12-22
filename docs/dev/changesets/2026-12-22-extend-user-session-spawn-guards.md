# 2026-12-22 — Extend user-session spawn guards to remaining daemon git/tool crates

**Type:** Test / Guard
**Packages:** `tddy-worktree-service`, `tddy-work-queue`, `tddy-tool-engine`, `tddy-session-worktree`, `tddy-daemon-rpc`

Extends the `user_session_spawn_guard` pattern from `tddy-agent-launch` to the five remaining
daemon crates that touch user repositories or workspaces (`tddy-worktree-service`,
`tddy-work-queue`, `tddy-tool-engine`, `tddy-session-worktree`, `tddy-daemon-rpc`).

Each test scans production source code via `tddy_fs::testing::production_code_in` for
`Command::new(`, `CommandBuilder::new(`, `.spawn_command(`, and `git_command(` (covering
`tddy_git_exec::git_command`, `tokio_git_command`, and `remote_git_command`). Any new unapproved
in-process spawn fails the build; existing sites scheduled for the per-user service (`tddy-userd`)
follow-up are recorded explicitly in each crate's `ALLOWED` table alongside
`every_allowed_site_is_still_there` so debt entries are removed as they are migrated.
