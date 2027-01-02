# 2027-01-02 — a coder run is handed what reads its coding-agent files

**Type:** Refactor

`#flat-t4` 54e (#1730).

- `tddy-coder` no longer names `tddy-coding-agent-specs`, its tests included, only its interface. Allowlist row P76 is cut.
- New port `tddy_coding_agent_specs_api::api::agent_files::{AgentFiles, DeclaredAgents}`, implemented by
  `tddy_coding_agent_specs::agent_files::SpecAgentFiles` over the adapter registries its caller gives.
  The binary builds it (`tddy_coder_cli::wire_agent_files`) and hands it over in `RunEngines::agent_files`.
- The coder's functions that read agents take the port or `&dyn CodingAgents`: `headless_backend_from_spec`,
  `spec_backend_for`, `build_spec_backend`, `BackendPorts::agents` and `agent_registry_cli`.
  `builtin_backend_selection_question` is gone.
- Six test suites and two tests of `run.rs` live in `tddy-coder-cli`, names kept.
- No flag, file, RPC, agent, command, environment or refusal text changes.

See the [cross-package entry](../../../../docs/dev/changesets/2027-01-02-flat-t4-coder-agent-specs.md).
