# 2026-12-31 — Workspace jails behind the sandbox api

**Type:** Refactor

PR #1624 (`#flat-t4` 66) takes `tddy-daemon-rpc` and `tddy-session-split` off
`tddy-daemon-sandbox`'s implementation, without a behaviour change. The rows `P132` and `P322` leave
the allowlist.

- `tddy-daemon-sandbox/api` holds `ToolDispatchOutcome`, `WorkspaceSandboxSpec` and the
  `WorkspaceSandbox`, `WorkspaceSandboxProvisioner` and `WorkspaceJails` ports. The first four are
  no longer exported from `workspace_tool_sandbox`.
- The split topic reaches its jails through `WorkspaceJails`; `tddy-session-lifecycle` installs
  `HostWorkspaceJails` over the registry and provisioner that tool dispatch uses.

Durable reference: [the daemon sandbox's architecture](../../../packages/tddy-daemon-sandbox/docs/architecture.md).
