# 2026-12-30 — Tmux runs and cross-user terminals through ports

**Type:** Refactor

The crate names `tddy-spawn`'s interface alone: `set_user_terminals` replaces `set_spawn_backend`,
`set_user_runner` takes a `UserProcesses`, and `list_tmux_sessions` (no runner) is gone.

[Cross-package entry](../../../../docs/dev/changesets/2026-12-30-flat-t4-cli-sessions-spawn.md).
