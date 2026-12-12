# 2026-12-12 — A target main agent's tmux session is created without tddy's options

**Category:** Future enhancement
**Source:** docs/dev/1-WIP/2026-12-11-term-buffer-tmux-mouse.md (#1218, `#term-buffer` 2/3)

#1218 gives every tmux session tddy creates on the **host** — the main agent's `tddy-<session>`,
agent tabs, tmux-new tabs — `mouse on` and a `history-limit` of 10,000 lines, and the target tab
fragment (`tddy-agent-launch`'s `target_tddy_tmux_session_fragment`) gives the same to the tmux
sessions target **tabs** create on a Coder/SSH target. The target **main agent's** session is not
covered: `tddy-agent-launch`'s `remote_agent_tmux_command`
(`packages/tddy-agent-launch/src/remote_agent_launch.rs`) still runs
`exec tmux -T clipboard new-session -A -s tddy-<id> <target_login_exec>` — no `mouse`, no
`history-limit` — so the wheel over a tmux-run agent on a target still turns into arrow keys and
Claude reads it as prompt history.

**Why deferred:** `remote_agent_tmux_command` is outside the changeset's planned Responsibility
(its discovery lists only `target_tmux_tab.rs`'s tab commands), and the orchestrator confirmed the
scope: record the gap rather than expand #1218 (2026-12-12).

**What closing it takes:** have `remote_agent_tmux_command` create the session the way the target
tab command does — `tmux has-session -t =tddy-<id>` guard, placeholder window, `history-limit`
10,000 and `mouse on`, the agent's window, placeholder killed — then attach, reusing
[`target_tddy_tmux_session_fragment`](`../../packages/tddy-agent-launch/src/remote_agent_launch/target_tmux_tab.rs`)
(the fragment takes the inner command already); a real-tmux string test beside the existing
`target_tmux_tab/tests.rs` ones, and a PRD line in `docs/ft/daemon/terminal-sessions.md`'s target
Run bullet.
