# A new client never races a dropped one into a target's tmux - PRD

**Date**: 2026-12-12
**PRD Type**: Defect mitigation
**Streak**: `#term-buffer` — n5 `target-client-overlap` (branch `feature/term-buffer/target-client-overlap`)
**Closes**: [docs/dev/todo/2026-12-12-killed-target-tmux-client-overlap-can-end-the-server.md](../../../dev/todo/2026-12-12-killed-target-tmux-client-overlap-can-end-the-server.md)

## Affected Features

- **Primary Feature**: [Terminal sessions](../terminal-sessions.md): the target `run_in_tmux` section
  (Run, Dropped connection, Resume, Daemon start) and the target tmux tabs (agent kind).

## Summary

Before tddy attaches a new client to one of its own tmux sessions on a Coder/SSH target, it waits
until that session has no client attached. This covers a re-attach after a dropped connection, a
Resume relaunch, and an agent tab's start or restore. The wait is bounded. A client still listed
when it runs out is attached to anyway, and the terminal shows one warning line. tddy then no longer
attaches while the dropped client is still being torn down. On tmux 3.6a that overlap can end the
whole tmux server, and the agents with it.

## Background

#1218 found the race while root-causing a flaky re-attach test. On tmux 3.6a, a client that is
killed while another one connects can end the tmux server. A standalone repro lost the server in
7 of 30 rounds. Waiting for the dropped client to be reaped before the second client attached did
not reproduce it, and #1218's test now settles that way: 20 solo and 8 full-suite runs under load,
all green. The product paths have no such wait. The operator chose **continue** at the TODO gate
(2026-12-12) and decided the two forks:

- **Wait on:** the session lists no client (`tmux list-clients -t =<name>` is empty). This also covers
  a client still being torn down. A person's own client attached to tddy's session delays the
  attach until the bound.
- **At the bound:** attach anyway, with a warning. This consent is recorded here, as AGENTS.md
  requires for a fallback.

## Proposed Changes

### What's Changing

- The target commands that attach to **tddy's own** tmux sessions first poll `tmux list-clients -t
  =<name>` on the target, inside the same remote command (no extra remote call). They wait while it
  lists a client, every 0.1 s, for up to 100 polls (10 s). The commands are the main agent's
  (start, Resume), the re-attach (dropped connection, daemon start, first stream), and an agent tab's
  (start, Resume).
- When a client is still listed at the bound, the command writes `tddy: a client is still attached
  to tmux session <name> after 10s; attaching anyway` to its stderr, which the terminal shows. It
  then attaches.
- A session that does not exist, or a target with no tmux server, ends the wait at once.

### What's Staying the Same

- A tab on a person's own tmux session (`kind = "tmux"` attach, `tmux-new`) never waits: a person's
  client there is normal.
- What is created and with which options (n4, #1218), clipboard forwarding, the pid source, Stop,
  Delete.
- The host's tmux paths. The overlap was seen only on target paths. The host's re-attach after a
  daemon restart reaches tmux long after its clients ended.

## Impact Analysis

### Technical Impact

`tddy-agent-launch` only: one shell fragment in `target_tmux_tab.rs`, prepended to three commands.
No proto change, no new dependency.

### User Impact

A re-attach or Resume on a target no longer risks killing the live agent. When the dropped client
is gone, the attach costs one `list-clients` call. If a person's own client is attached to tddy's
session, the attach waits up to 10 s and the terminal shows a warning.

## Acceptance Criteria

1. A re-attach to a target tmux session waits while the session lists a client, polling every 0.1 s.
   It attaches as soon as none is listed.
2. With no client listed, the re-attach attaches after one `list-clients`, with no wait.
3. A client still listed after 100 polls: the command warns on stderr, naming the session, then
   attaches.
4. The main agent's command, at start and Resume, waits the same way before it makes or attaches
   to `tddy-<session>`.
5. An agent tab's command waits the same way before it makes or attaches to its session.
6. A tmux tab on a person's own session never lists clients and never waits.

## Success Metrics

The TODO is closed. The re-attach acceptance test no longer needs a test-side settle: the product
does it.
