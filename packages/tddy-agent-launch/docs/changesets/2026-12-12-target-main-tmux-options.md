# 2026-12-12 — A target main agent's tmux session carries tddy's options

**Type:** Feature

`remote_agent_launch.rs`'s `remote_agent_tmux_command` makes the target main agent's tmux session
`tddy-<session>` the way a target tab does — `target_tddy_tmux_session_fragment(name,
Some(target_login_exec(argv, env)))`, the placeholder window, `history-limit` 10,000 and `mouse on`
set before the agent's pane exists — when no session by that name lives, then attaches the client
with `tmux -T clipboard attach-session -t =tddy-<session>` in place of `new-session -A`. A session
already living under that name is attached to exactly as it is.

Two real-tmux findings fixed with it: the agent-pid read (`cli_session_pointer.rs`
`RemoteAgentPid::read_command`) now keeps only the panes the session's creation started with a
command (`list-panes -s -F '#{?pane_start_command,#{pane_pid},}' | grep -v '^$'`) — the
current-pane read could catch the placeholder's pid during creation, which `kill-window` then
killed, reading the launch as the agent's death; and the acceptance rig's login-shell stand-in runs
the placeholder pane's default command as a waiting shell, as a real login shell would.

The old stand-in-tmux test moved to `target_tmux_tab/tests.rs`, where the recording tmux lives; its
`new-window` now runs its window command, as tmux would.

Closes the backlog entry *A target main agent's tmux session is created without tddy's options*
(2026-12-12).
