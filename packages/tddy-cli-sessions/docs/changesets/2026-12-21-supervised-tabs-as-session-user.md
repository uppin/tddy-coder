# 2026-12-21 — A session's tabs run as its user; a supervised daemon reaches its users' tmux
**Type:** Fix

- **Tabs take the session's user** — `start_terminal_under_id`, `start_terminal` and
  `start_agent_terminal` take `os_user: Option<&str>` and pass it to `spawn_tool`, as the main
  terminal does. On a supervised host a cross-user tab is spawned by the supervisor
  (`supervised_pty_backend_for`). An unprivileged daemon's own-user tab is unchanged. **A root
  daemon now drops a tab to the session's user** (setpriv), where before it ran the tab as root.
  `None` is for the in-process coder and tests.
- **Reachability under a supervisor** — `tmux::ensure_reachable_here(os_user)` /
  `ensure_reachable_on(os_user, current, supervised)`: with a brokered runner set, every user is
  reachable. The supervisor runs their tmux commands and client, and it refuses any user it does not
  map. Unsupervised, it is `ensure_reachable`.
- **One tmux agent start** — `tmux::AgentTmuxStart { … }.start(users_shell)` is the single place that
  decides who writes a tmux-run agent's pane environment: the user's shell
  (`start_agent_tmux_session_via_shell`) or this host (`start_agent_tmux_session`, on the blocking
  pool).

Tests: `recorded_terminals_tests.rs` (on a supervised host whose supervisor is not answering, a
shell tab and a restored agent tab for another user fail and nothing runs locally);
`tmux.rs` (a supervised unprivileged daemon reaches another user; an unsupervised one still refuses).
