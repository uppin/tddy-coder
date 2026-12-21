# 2026-12-21 — The roster's tabs are started for the session's user
**Type:** Fix

`recorded_tabs.rs` and `jailed_tabs.rs` pass the session's `os_user` to every tab they start:
`start_shell_tab` and `start_agent_tab` give it to `start_terminal` / `start_agent_terminal`, and
`new_agent_tab(kind, worktree, os_user)` resolves and mints as the user. The tmux attach, tmux new
and tmux-wrapped agent tabs check `ensure_reachable_here`, which admits any user on a supervised
host. The tmux-wrapped agent starts through `AgentTmuxStart` with `supervised_shell_for_user`, so the
user writes its pane environment.

Tests: covered at the seams in `tddy-cli-sessions` and `tddy-agent-launch` (see their entries for
this date). This crate's call sites are compile-checked.
