# 2026-12-03 — A target session's git key is checked at start and resume, and agent forwarding is opt-in

Fixed a target session's git over SSH dying with the operator's connection: a start or resume now
first asks the target whether the key its git will use is usable without the operator's machine —
no passphrase, or already held by an agent on the target — and refuses `FAILED_PRECONDITION`
naming the target, the key and the fix otherwise, before anything is created. When an agent is
found on the target it is pinned at `~/.ssh/tddy-agent.sock`, which every command of the session
runs with. Forwarding the operator's agent into the target became the opt-in
`forward_ssh_agent` (`StartSessionRequest`, the `StartSession` tool, saved with the session's
target and honoured on resume, tabs and delete): OpenSSH then runs `ForwardAgent=yes` and Coder
`--forward-agent`, and a forwarding tmux run repoints `~/.ssh/tddy-agent-<tmux session>.sock` at
the live socket on every attach. Feature: [target-session-ssh-key.md](../target-session-ssh-key.md).
Closes `2026-11-28-coder-target-no-ssh-agent-forwarding` (both of its open proposals).
