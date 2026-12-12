# 2026-12-12 — A target tmux tab makes its session with tddy's options when none lives

**Type:** Feature

`remote_agent_launch/target_tmux_tab.rs`'s `target_tddy_tmux_session_fragment(name, inner)` makes
the target's tmux session `name` with tddy's options (`history-limit` 10,000, `mouse on`; the
placeholder-window order, in the target's shell because no tddy binary runs there) only when none
lives, and leaves a person's own session exactly as it is. `target_tmux_tab_command` and
`target_agent_tmux_tab_command` run the fragment, then attach (`attach-session -t =<name>`)
instead of `new-session -A`. Tests: the exact-string and position unit tests beside the fragment.
