# 2026-12-31 — A kept tmux pane ends only once tmux has read its agent's output

**Type:** Fix

tmux closes a pane when its process exits without reading what is left in the terminal, so the last
lines of an agent that exits right after printing them could be lost. For Warp that is the resume
token.

- `tmux/pane.rs`: `KEPT_PANE_SCRIPT` / `kept_pane_command`. A pane started with `remain_on_exit` runs
  its agent under a shell that, after the agent has exited, queries the terminal for the cursor
  position and ends on the answer.
- `AGENT_PID_OPTION` (`@tddy_agent_pid`): the agent records its own pid on the pane. `pane_pid` and
  `pane_pid_and_start` return it when it is there, so stop, delete and liveness act on the agent.
- `start_agent_tmux_session` and `start_agent_tmux_session_via_shell` wait for that pid. A pane that
  ends without recording one is a failed start, and its tmux session is killed.
- Panes started without `remain_on_exit` run as before.

Tests: `tests/tmux_kept_pane.rs`. In `tddy-session-lifecycle`:
`a_hard_stop_of_a_warp_session_in_tmux_kills_the_agent_itself` and
`deleting_a_warp_session_in_tmux_whose_agent_ignores_sighup_leaves_no_agent`.
