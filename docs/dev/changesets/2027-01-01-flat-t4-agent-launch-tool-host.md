# 2027-01-01 — Agent launch is given its tool host

**Type:** Refactor (#1678, `#flat-t4` 27b)

- `tddy-agent-launch` no longer names `ProcessToolHost`: `host_coding_agents` and `no_coding_agents`
  take an `Arc<dyn ToolHost>`. `tddy-daemon` and `tddy-session-driver` hand it in.
- `DaemonCodingAgentLauncher` is given the daemon's coding agents (`new`, `with_identity`,
  `DaemonLauncherDeps.coding_agents`), so it no longer loads the registry a second time.
- `tddy-session-lifecycle`'s `builtin_coding_agents` resolves on a host with no environment and an
  empty `PATH`.
- Allowlist row P417 is cut. No RPC changes.
