# 2026-12-12 — tddy-created tmux sessions carry `mouse on` and a 10,000-line history

**Type:** Feature

`tmux/session_options.rs` holds the options every session tddy creates carries:
`TDDY_TMUX_HISTORY_LIMIT` (10,000), `TDDY_BOOT_WINDOW` (`tddy-boot`), the `mouse_on_args` /
`history_limit_args` builders (`set-option -t =<name>: …`), `tddy_session_creation_steps` — the
session born on a placeholder window (tmux applies `history-limit` only to panes created after it
is set), given the two options, then given the window that runs the agent, and the placeholder
killed — `create_tddy_tmux_session` (runs the steps, ends the half-made session when a later step
fails) and `ensure_tmux_new_tab_session` (creates with the options only when none lives, for the
tmux-new tab, which now attaches with `tmux_attach_argv` instead of `new-session -A`).
`start_agent_tmux_session` creates every agent session through it. A session tddy did not create
is never changed.

The 500-production-line split at wrap moved the session operations (`start_agent_tmux_session`,
`enable_tmux_clipboard`, `kill_tmux_session`, `tmux_session_alive` / `tmux_session_lives`,
`pane_pid` / `pane_pid_and_start`, `kill_tmux_session_logged`) from `tmux.rs` (656 production
lines) into `tmux/session.rs` (247), re-exported from `tmux`; `tmux.rs` is at 398. Tests:
`tests/tmux_mouse.rs` (real tmux on a private `TMUX_TMPDIR`, 10 tests) and
`tests/tmux_clipboard.rs` still green.
