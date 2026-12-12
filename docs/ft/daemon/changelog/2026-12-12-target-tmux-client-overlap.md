# 2026-12-12 — A new client never races a dropped one into a target's tmux

Before tddy attaches a new client to one of its own tmux sessions **on a Coder/SSH target**, the
attach command first waits until the session lists no client: `tmux list-clients -t =<name>` every
0.1 s, for at most 100 polls (10 s). This covers a re-attach after a dropped connection (including
the daemon-start one), a Resume relaunch, and an agent tab's start or restore. On tmux 3.6a a
client killed while another connects can end the whole tmux server, and the agents in it with it.
When a client is still listed at the bound, the attach goes on anyway and the terminal shows one
warning line (`tddy: a client is still attached to tmux session …; attaching anyway`). A session
that does not live, or a target with no tmux server, ends the wait at once, and a tab on a
person's own tmux session never waits.

PRD: [Terminal sessions § target sessions](../terminal-sessions.md).
