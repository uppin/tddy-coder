# 2026-12-28 — The sandbox's host effects are injected ports

**Type:** Refactor

- `tddy-sandbox` gains `contract/`, the host-effect ports (`PlanMaterializer`, `ExecReadProbe`,
  `ContextDirBuilder`, `ContextTree`, carried by `SandboxPorts`), re-exported by the `:api` and
  implemented by `SandboxEffects`, and `testing/`, the one fixture over them (`a_sandbox_ports()`).
  The wiring crates construct the implementation; no production fallback exists.
- The egress-log diagnostics and the runner env moved into `tddy-sandbox-runner`, whose protocol
  they are, so no log port is needed.
- Seven allowlist rows are deleted: `P422`, `P466`, `P497`, `P499`, `P504`, `P507`, `P525`.
- Suites that need the real implementation are in wiring-tests packages of `tddy-sandbox-darwin`,
  `tddy-session-files` and `tddy-session-split`, assertions unchanged.
