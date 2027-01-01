# 2026-11-07 — Leftovers of the daemon's one coding-agent registry

**Category:** Deferred from `#agent-tools` 22/28 (`feature/agent-tools/host-registry`, PR #830) — for the stack's sweep node
**Source:** PR #830

## What is there

The registry is loaded once per daemon start, and `DaemonCodingAgentLauncher` is handed it. Three
narrower leftovers of the same change remain:

- `DaemonSessionHost::launch_coding_agents()` returns an owned `Arc` clone, not the `&Arc` the #830
  contract text named: a reference forced a clone at three call sites for no gain. Keep or change
  deliberately.
- `HarnessRouteSupport::new(Option<Arc<CodingAgentRegistry>>)`
  (`packages/tddy-daemon/src/provider_route_support.rs`) still takes an `Option`; its only production
  caller (`account_linking.rs`) now always passes `Some`. Only its own unit test passes `None`.
- `tddy_agent_launch::claude_cli_tmux::reattach_recorded_main` and the `harness_from_spec` dispatch
  family (`cli_launcher`, `recorded_cli_session_type`, `child_session_type`) still take
  `Option<&HostCodingAgents>`; `TmuxMainReattach` now always passes `Some`.

## What would close it

`HarnessRouteSupport::new` and the agent-launch dispatch functions take the registry
non-optionally, and their "no coding agents" refusals read an empty registry instead of `None`.
