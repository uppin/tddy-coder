# Coding-agent specs behind an api (#flat-t4 55)

- `tddy-coding-agent-specs` has an `api/`: the values of an agent's spec and the `CodingAgents` lookup port, with `NoCodingAgents` for a host that declares none. The registry, the YAML loading and validation and everything that renders a launch stay in the crate. Methods that parsed or rendered are functions there (`coding_agent_spec_of`, `render_run_argv`, `model_listing_argv`, `acp_command`, `variant_args`, `variant_hooks_args`, `passed_env`).
- `tddy-coding-subagent`, `tddy-session-agents`, `tddy-telegram-control` and `tddy-tool-engine` name only that api (flat-dependency rows P88, P258, P352, P364). `tddy-session-activity` (P246) follows.
- The terminal key-name table is `tddy-coding-agent-specs-files::terminal_keys`.
- Suites that run over the real registry or the shipped specs run in the callers' `whole/wiring-tests`. No behaviour changes.
