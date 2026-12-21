# 2026-12-21 — A supervised session's agent tabs run the user's agent, in a chat they minted
**Type:** Fix

Follow-up to the supervised start (#1288). A new agent tab and a restored agent tab now settle their
agent the same way a start does.

- **New agent tab** — `restore_tabs::new_agent_tab(coding_agents, kind, worktree, os_user)` resolves
  the session user's shell (`session_user_shell`) for `new_agent_tab_as`. With that shell, the agent
  is `resolve_for_user`'s (`command -v` as the user) and the chat is minted with
  `ConversationStart::as_user`. Without one, both run on this host, as before. The guard's
  `new_tab.rs` allowance (`TODO(supervised-agent-tab)`) is removed.
- **Restored agent tab** — `roster.rs` `tab_argv` (now `async`) → `tab_argv_as`, with the same
  choice, so a resumed tab runs the user's binary. A tab relaunched in tmux takes the same path.
- **Tmux-run agents** — `HarnessTmuxLaunch::as_user` (filled by `harness_launch.rs` from
  `session_user_shell`). The main start, its dead-pane resume, the tmux-wrapped agent tab and the
  roster's tmux relaunch all start through `tddy_cli_sessions::tmux::AgentTmuxStart`, so the user
  writes the pane's environment file. The relaunch checks `ensure_reachable_here`, which admits any
  user on a supervised host.

The main terminal's own tmux client attach and its reattach on resume already ran as the user through
the supervisor (`HostTmux::attach_client`, the brokered runner). A host start does not run in tmux by
default (`effective_run_in_tmux`), so the radxa start is #1288's path.

Tests: `restore_tabs/new_tab.rs` (a new cursor tab and a restored one on a host where only the user
has the agent: the argv names the user's binary, and the conversation is the chat the user's shell
minted); `cli_harness_tmux.rs` (a supervised tmux-run agent's pane env is written once by the user,
and nothing is left in a session dir the daemon cannot write).
