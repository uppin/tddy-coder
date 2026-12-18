# 2026-12-18 — Daemon startup sweep of dead-owner session pointers

`tddy-daemon` removes stale `session.json` pointers owned by dead processes on this host under `<tddy_data_dir>/sessions/`, `<tddy_data_dir>/sessions/*/context/`, and `<tddy_data_dir>/headless/` during startup before serving RPCs or resuming agents, while preserving live, remote-host, ownerless, and unparseable pointers and leaving git repositories untouched ([#1244](https://github.com/uppin/tddy-coder/pull/1244)).

- Updated [Claude Code CLI Session](../claude-cli-session.md) and [Session Agent Roster](../session-agent-roster.md).
