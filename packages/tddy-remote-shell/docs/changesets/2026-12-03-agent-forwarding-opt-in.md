# 2026-12-03 — Agent forwarding is a shell's own choice, and a non-forwarding shell pins the target's agent

**Type:** Feature

Node 1 of `#target-key` (PR #1102). The new `AgentForwarding` is off by default: `SshShell` runs
`-o ForwardAgent=no` — an explicit answer on every connection it opens, so the caller's
`~/.ssh/config` never forwards behind the session's back — and `--forward-agent` on Coder
connections only when the session opted in (`forwarding_agent`, on one-shot and interactive
commands alike). `RemoteShell::agent_forwarding()` reports the choice, delegated by `RecordedShell`
and carried by `InMemoryShell`.

The new `PinnedAgentShell` prefixes every command it runs — one-shot, streamed and interactive —
with `SSH_AUTH_SOCK="$HOME/.ssh/tddy-agent.sock"; export SSH_AUTH_SOCK;`, so a session that uses
the target's own agent finds it at one stable path whatever its real socket is, and a tmux pane
keeps working when that path is repointed.
