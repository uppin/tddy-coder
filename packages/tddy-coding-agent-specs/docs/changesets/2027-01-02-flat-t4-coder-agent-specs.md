# 2027-01-02 — a coder run is handed what reads its coding-agent files

**Type:** Refactor

`#flat-t4` 54e (#1730).

- `api/agent_files.rs`: the `AgentFiles` and `DeclaredAgents` ports. `src/agent_files.rs`: `SpecAgentFiles`.
  `CodingAgentRegistry` implements `DeclaredAgents`.
- The `api/` gains `tddy-actions-contract` and `tddy-fs-contract`.

See the [cross-package entry](../../../../docs/dev/changesets/2027-01-02-flat-t4-coder-agent-specs.md).
