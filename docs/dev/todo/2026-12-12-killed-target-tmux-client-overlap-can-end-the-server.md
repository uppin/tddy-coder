# 2026-12-12 — A target tmux client killed inside the re-attach overlap can take the tmux server down

**Category:** Defect (external to tddy — a tmux 3.6a behaviour the daemon can still avoid)
**Source:** docs/dev/1-WIP/2026-12-11-term-buffer-tmux-mouse.md (#1218, `#term-buffer` 2/3) — found while root-causing `a_second_launch_in_tmux_re_attaches_to_the_running_agent`'s flake

## What happens

On tmux 3.6a, a client killed while its terminal is torn down — a dropped transport, a daemon
stop — races a client that connects right then, and the tmux **server** sometimes ends: the
sessions, their panes and the agents inside them die with it. Reproduced standalone, no tddy code
involved: a private-socket tmux 3.6a server holding a session running `exec cat`, an attached
client, the client's process group SIGKILLed, and `tmux new-session -A -s probe` run immediately —
the server was gone in 7 of 30 rounds (`has-session` fails afterwards; the pane's `cat` dies
silently, consistent with the server exiting and hanging its panes up). Waiting ~200 ms before the
second client did not reproduce it in 20 rounds, and `attach-session` after a `has-session` guard
fared no better than `new-session -A` (1/40 each) — the create-or-attach shape is not the
trigger; the overlap is.

## Which product paths can hit it

- **Target tab re-attach**: a `[target, tmux]` or `[target, tmux, agent]` tab's local client is
  killed (a dropped transport, a stop) and the daemon re-attaches — the daemon-start re-attach
  (`#target-reconnect` 3/3) and a Resume both attach a new client to the target's tmux session.
- **Target main-agent relaunch**: Resume of a tmux run on a target runs
  `remote_agent_tmux_command` (`new-session -A`) while the dropped client's teardown may still be
  in flight.

The server dying kills the agent with it — the relaunch then starts the agent anew, which is the
correct recovery, but a live agent was lost without tddy asking for it.

**Candidate mitigation:** before re-attaching (or relaunching) to a target tmux session, have the
daemon wait — polled on `tmux list-clients -t =<name>` through the target's shell, never a sleep —
until the dropped client is reaped from the target's server, the way
`remote_agent_launch_acceptance`'s re-attach test now settles its setup. Whether reaping is early
enough to close the window needs the repro run against the mitigation.

**Why deferred:** the flake itself is fixed in #1218 on the test's side; the product-side wait is
a behaviour change on the re-attach path that #1218's plan does not own, and reproducing it
reliably needs a dedicated harness.
