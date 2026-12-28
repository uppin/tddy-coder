# 2026-12-28 — The launcher and roster surfaces reach discovery through its api

**Type:** Refactor

- The crate now depends on `tddy-discovery`'s `:api` (`tddy_discovery_api`) instead of its
  implementation: the coding-agent launcher and relay, the roster delegators and the session
  agent port adapters name the discovery vocabulary — agent and harness-profile definitions,
  `SpecializedAgentDef`, the `SubagentSession` / `TurnCancelling` / `PermissionAnswering`
  traits, `AcpUpdate` — and read it through the interface.
- The `agent_list_mapping` this crate re-exports is now `tddy-daemon-kernel`'s own module
  (moved from `tddy-discovery`); the old `tddy_session_lifecycle::agent_list_mapping` path is
  unchanged for its callers.
- Allowlist row `P292` (`tddy-session-lifecycle → tddy-discovery`) is cut with its `MAY_STAY`
  line; the guard is green without it.
- Tests changed only their `use` paths; every suite kept its assertions and stayed green.

Node p6 of `#flat-ports` (#1476).
