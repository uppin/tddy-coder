# 2026-12-12 — A target main agent's tmux session carries tddy's options

A session whose agent runs in tmux **on a Coder/SSH target** gets the same tmux session the host
gives it: `mouse on` and a `history-limit` of 10,000 lines, set before the agent's pane exists —
the session is created the way a target tab makes one, on the placeholder window, and the client
attaches with `attach-session` instead of `new-session -A`. The wheel over a tmux-run agent on a
target then reaches the agent as a wheel report, as it does on the host, instead of becoming arrow
keys the agent reads as prompt history. Resume of a target tmux run keeps its meaning: it attaches
to a live agent, and makes the session again with the options and starts the agent with its resume
arguments when the session is gone. A session already living under that name is attached to exactly
as it is, and nothing on the daemon host changes.

PRD: [Terminal sessions § target sessions](../terminal-sessions.md).
