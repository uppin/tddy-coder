# 2027-01-02 — The session host is given what serves its terminals

**Type:** Refactor

`#flat-t4` 45b, row P312 (`tddy-session-lifecycle` → `tddy-terminal-rpc`). The generated protocol of
`terminal_session.proto` is the interface crate `tddy-terminal-rpc-interface`; the host ports are in
`tddy-terminal-rpc`'s `api/`, with a new `TerminalServing` port; `DaemonSessionHost` publishes
`terminal_session_ports` and takes the service through `with_terminal_serving`, which `tddy-daemon` installs.
36 suites moved to the wiring parts `whole/terminal-tests` and `whole/cli-agent-tests`. Documented in
[terminal-session-service.md](../../../packages/tddy-terminal-rpc/docs/terminal-session-service.md) and
[module-layout.md](../../../packages/tddy-session-lifecycle/docs/module-layout.md#the-terminal-surface).
