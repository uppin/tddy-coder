# A target main agent's tmux session carries tddy's options - PRD

**Date**: 2026-12-12
**PRD Type**: Enhancement
**Streak**: `#term-buffer` — n4 `target-main-options` (branch `feature/term-buffer/target-main-options`)
**Closes**: [docs/dev/todo/2026-12-12-target-main-agent-tmux-session-lacks-tddys-options.md](../../../dev/todo/2026-12-12-target-main-agent-tmux-session-lacks-tddys-options.md)

## Affected Features

- **Primary Feature**: [Terminal sessions](../terminal-sessions.md) — the target `run_in_tmux` section: its
  **Run** bullet already describes the session made with tddy's options (written by #1218 ahead of
  the code), and **Resume** still says `new-session -A`.

## Summary

A session whose agent runs in tmux **on a Coder/SSH target** gets the same tmux session the host
gives it: `mouse on` and a `history-limit` of 10,000 lines, set before the agent's pane exists. The
wheel over a tmux-run agent on a target then reaches the agent as a wheel report, as it does on the
host, instead of becoming arrow keys the agent reads as prompt history.

## Background

#1218 (`#term-buffer` 2/3) gave every tmux session tddy creates on the host, and every tmux session a
target **tab** creates, `mouse on` and 10,000 lines of history. The target **main agent's** session
was left out: its remote command still runs `exec tmux -T clipboard new-session -A -s tddy-<id>
<agent>`, with neither option. The operator chose to continue the streak with this gap
(TODO gate, 2026-12-12).

## Proposed Changes

### What's Changing

- The target main agent's remote command makes `tddy-<session>` the way a target tab does when no
  session by that name lives: a placeholder window, `history-limit 10000` and `mouse on`, then the
  window that runs the agent, then the placeholder killed. It then attaches the client with
  `tmux -T clipboard attach-session -t =tddy-<session>`.
- Resume of a target tmux run keeps its meaning: it attaches to a live agent, and makes the session
  again (with the options) and starts the agent with its resume arguments when the session is gone.

### What's Staying the Same

- A session already living under that name is attached to exactly as it is: no option is changed on it.
- The pid source (the pane's pid), clipboard forwarding after the start, the re-attach (attach
  only, never a create), Stop and Delete.
- Nothing on the daemon host changes.

## Impact Analysis

### Technical Impact

`tddy-agent-launch` only: `remote_agent_tmux_command` reuses #1218's
`target_tddy_tmux_session_fragment`. No proto change, no new dependency.

### User Impact

Scrolling a tmux-run agent on a target behaves as it does on the host. tmux memory per target agent
pane rises to at most 10,000 lines.

## Acceptance Criteria

1. On a target where `tddy-<session>` does not live, the main agent's remote command makes it on the
   `tddy-boot` placeholder, sets `history-limit 10000` and `mouse on` on it, runs the agent in a new
   window in the worktree with its arguments intact, kills the placeholder, then attaches with
   `-T clipboard attach-session -t =tddy-<session>`, in that order.
2. On a target where `tddy-<session>` already lives, the command makes nothing and sets no option.
   It attaches to that session, and the agent is not started a second time.
3. No pid file is written for a tmux run, as before.

## Success Metrics

The TODO is closed. `terminal-sessions.md`'s Run and Resume bullets match the code.
