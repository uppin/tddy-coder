# 2026-12-30 — The action and tool callers off tddy-actions' implementation

**Type:** Refactor

PR #1592 (`#flat-t4` 27) cuts the allowlist rows `P428` (`tddy-build`), `P446` (`tddy-coding-agent-specs`),
`P464` (`tddy-daemon-sandbox`) and `P537` (`tddy-session-store`), each an edge to `tddy-actions`.

- `packages/tddy-actions/tools` (`tddy-actions-tools`, a new library part) holds the declared-tool
  vocabulary, `ToolRegistry` and the built-in tool YAML. `tddy_actions::tool` keeps `ProcessToolHost` alone.
- `tddy-actions/api` holds the `ActionRuntime` port and `apply_result_kind`; `ProcessRuntime` implements it.
- `ExecuteOptions`, `TddyBuildEngine` and `ActionServiceImpl` take the runtime (and the tool host) from
  their callers.
- Session actions run on `set_action_runtime`; skipping it is `ActionRuntimeNotInjected`. `tddy-coder`,
  `tddy-daemon` (which the desktop app embeds), `tddy-tools-cli` and `tddy-sandbox-app` call it.
- A `DaemonSessionHost` handed no workspace sandbox provisioner refuses every sandboxed workspace start.
  `tddy-daemon` installs `JailedWorkspaceSandboxProvisioner`.
- Suites that run real processes moved to `whole` parts.

## Decisions

- `ToolRegistry` is a library part, not part of `actions/api`: it validates, merges and resolves, which an
  api may not hold. A registry port was rejected: every spec-loading suite would need a fake.
- `P417` (`tddy-agent-launch`) stands: its last use is `ProcessToolHost` in `host_coding_agents.rs`, and
  passing a host there reaches about 140 call sites. It is the follow-up `n27b agent-launch-process-host`.
- The session host's default provisioner is a refusal, not a new `DaemonSessionHost::new` parameter,
  which about 120 files call.
- `tddy-coder` injects `ProcessRuntime` in `run.rs`, under `P441`, which stays.
- `service::build_json` takes `&ExecuteOptions`.

Durable reference: [`declared-tools.md`](../../../packages/tddy-actions/docs/declared-tools.md),
[`flat-dependencies.md`](../guides/flat-dependencies.md).
