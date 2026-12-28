# 2026-12-28 — DiskFs is built at program entry points

**Type:** Refactor

`tddy-fs` keeps one port, `tddy-fs-contract`, and its adapter `DiskFs` is built where a program
starts. `tddy-daemon-rpc`, `tddy-session-lifecycle` and `tddy-telegram-control` take the port from
`tddy-daemon`. The `main` of `tddy-index-daemon`, `tddy-sandbox-runner`, `tddy-supervisor` and
`tddy-sandbox-qemu` lives in a `whole/` wiring part that builds the adapters, and
`tddy-code-restructuring` and `tddy-session-sync` take the git program from their callers.
The allowlist rows P439, P461, P477, P500, P505, P527, P541, P552 and P556 are deleted.
Behaviour is unchanged. See
[filesystem-port.md](../../../packages/tddy-fs/docs/filesystem-port.md) § Where `DiskFs` is built.

Three `crap` code issues of `tddy-index-daemon` (`main`, `serve`, `run_once`) name their files at
the wiring part; their measurements are as first recorded.
