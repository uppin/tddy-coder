# 2026-12-12 — A tmux-new tab ensures its tmux session, then attaches

**Type:** Feature

`svc_terminal_ports/recorded_tabs.rs`'s `start_tmux_new_tab` no longer runs
`tmux -T clipboard new-session -A`: it first makes sure a tmux session by the tab's name exists —
`tddy_cli_sessions::tmux::ensure_tmux_new_tab_session` creates it in the worktree with tddy's
options (`mouse on`, `history-limit` 10,000) only when none lives, leaving an existing one (the
user's own, or an earlier tab's) exactly as it is — then spawns the client as
`tmux -T clipboard attach-session -t =<name>`. The 500-production-line split at wrap moved
`WrappingTmux` / `wrapping_tmux` into `recorded_tabs/wrapping.rs` (29 lines), leaving
`recorded_tabs.rs` at 481.
