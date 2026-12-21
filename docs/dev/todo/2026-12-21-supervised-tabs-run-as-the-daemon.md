# 2026-12-21 — On a supervised host, a session's shell and agent tabs run as the daemon

**Category:** Known defect · **Next:** the tabs PR after the supervised mint fix
**Source:** the in-process spawn audit for the supervised mint fix (`fix/mint-conversation-as-session-user`)

## What happens

- [`start_terminal_under_id`](../../../packages/tddy-cli-sessions/src/cli_session_manager/recorded_terminals.rs)
  calls `spawn_tool(…, os_user: None, …)`. With no user, `supervised_pty_backend_for` picks no
  supervisor, so on a supervised host the tab is a local PTY of the daemon's own account. Every new
  shell tab and agent tab goes through it (`start_terminal`, `start_agent_terminal`), and so does
  resume's roster restore (`restore_tabs/roster.rs`).
- [`new_agent_tab`](../../../packages/tddy-agent-launch/src/opencode_cli_spawn/restore_tabs/new_tab.rs)
  and the roster restore resolve the agent binary on this host as the daemon
  (`coding_agents.resolve`). A new agent tab mints its chat with `as_user: None`, in-process
  (`TODO(supervised-agent-tab)`, allowed by name in `tests/user_session_spawn_guard.rs`).

## Expected

The session's OS user is threaded to the tab entry points. A cross-user tab is spawned by the
supervisor as that user (as the main agent is), its binary is resolved with `resolve_for_user`, and
its chat is minted through the user's shell. The guard's `new_tab.rs` allowance is removed.
