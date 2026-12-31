# 2026-12-31 — Session activity asks its coding agents through the specs api

**Type:** Refactor (#1640, `#flat-t4` 55b)

- `tddy-session-activity` names `tddy-coding-agent-specs/api` alone: the lookup port `CodingAgents` in place of
  `CodingAgentRegistry`, and the values of a spec. Allowlist row P246 is cut.
- Callers hand in the registry they held, as the port. A service without `with_agents` holds `NoCodingAgents` and refuses
  every hook report, as before.
- The suites that need the real registry, 24 session-list tests among them, moved to
  `tddy-session-activity/whole/wiring-tests` with their assertions unchanged.

**For n74, n76, n80 and n84 — where the spec parse and render functions go.** A library part,
`tddy-coding-agent-specs/launch`, moved by a new node (n55c) before those four. A library may not name an interface, so
n55c first moves the values down as contracts: `tddy-usage/contract` (the usage api but `UsageAccounting`),
`tddy-agent-backend/contract` (`ProviderKind`, `RouteShape`, `RouteSupport`, `RoutedAgent`, `AcpAgentCommand`,
`McpServerSpec`, the adapter name lists) and `tddy-coding-agent-specs/contract` (the spec values, `LaunchKind`,
`DeclaredSessionType`, `SessionSection`). The library takes `slots`, `coding_agent_spec_of`, `embedded_spec`,
`load_agent_registry`, `render_run_argv`, `model_listing_argv`, `acp_command`, `package_runner`, `variant_args`,
`variant_hooks_args`, `passed_env`, `routed_agent`, `claude_tools` and `AgentEnvBase` (whose cache in a static n55c has
to settle). `CodingAgentRegistry` and `SpecHeadlessRenderer` stay in the module; a suite that needs the registry moves
to a wiring part. A render port in the api was the alternative: it would be injected into every launch path for code
with one implementation.
