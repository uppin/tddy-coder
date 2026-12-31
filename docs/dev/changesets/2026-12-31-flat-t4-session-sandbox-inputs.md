# 2026-12-31 — The exec plan in the runner's api, its host relay installed by the program

**Type:** Refactor

PR #1623 (`#flat-t4` 47) takes `tddy-agent-launch` and `tddy-session-lifecycle` off
`tddy-sandbox-runner`'s implementation, without a behaviour change. The rows `P23` and `P300` leave
the allowlist.

- `tddy-sandbox-runner/api` holds `ExecPlan` and `ExecPlanFile`. The plan's JSON is unchanged; the
  code that reads, writes and unlinks files for a plan stays in the runner.
- `tddy-session-lifecycle` no longer installs the runner's host relay. The daemon already installs it
  before it builds the session host; suites that start a real jail install it themselves.
- `ExecuteToolResponse` is named from `tddy-service-interface`, which owns it.

Durable reference: [the runner's architecture](../../../packages/tddy-sandbox-runner/docs/architecture.md).
