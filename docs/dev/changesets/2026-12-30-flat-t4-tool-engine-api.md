# 2026-12-30 — Tool engine callers go through its api

**Type:** Refactor

PR #1594 (`#flat-t4` 31) cuts the allowlist rows `P164` (`tddy-daemon-sandbox`), `P213`
(`tddy-model-registry`), `P233` (`tddy-sandbox-runner`) and `P255` (`tddy-session-activity`), each an
edge to `tddy-tool-engine`, without a behaviour change.

- `tddy-tool-engine/api` holds the tool outcome, the exec catalog, the exec-tool service's names, the
  follow page and its cursor, the watch and inbox limits, and the `ExecTools` port, implemented by
  `EngineExecTools`.
- `tddy-model-registry` and `tddy-sandbox-runner` take the port as a parameter from wiring.
  `tddy-daemon-sandbox` reads it from a process slot, as it does the host relay, because
  `dial_and_bridge` has no room for another parameter. A dial with nothing installed fails with
  `NoExecTools`.
- The session host's builder (`default_agent_tool_sockets` in `tddy-session-lifecycle`) installs it
  beside the stdio framing and the host relay it already installs. The slot keeps the first install,
  so what the daemon installs at startup stands.
- The macOS seatbelt suites that dial a jail install the port; they were built and not run.

`P383` (`tddy-tools` → `tddy-tool-engine`) is not cut and its row is unchanged: see
[the todo entry](../todo/2026-12-30-tddy-tools-reads-the-tool-catalogue-from-the-engine.md).

Durable reference: [`tddy-tool-engine` README](../../../packages/tddy-tool-engine/README.md),
[`flat-dependencies.md`](../guides/flat-dependencies.md).
