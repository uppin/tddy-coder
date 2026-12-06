# 2026-12-06 — The agent-tool sockets are counted

**Type:** Feature

`AgentToolSockets::install_metrics` takes the daemon's registry, and every roster the sockets serve
is wrapped with `InstrumentedRpcService` under the `agent` listener — so a tool call an agent makes
over its socket is counted like the same call over any other transport. Sockets on a daemon with no
registry serve exactly as before, counting nothing.
