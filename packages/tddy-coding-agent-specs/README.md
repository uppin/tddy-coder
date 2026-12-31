# tddy-coding-agent-specs

Coding agents as declared tools (`#agent-tools`). Each agent is a `tddy-actions` `ToolDef` whose
`run:` section is its argv template and whose `extensions.coding_agent` section declares the tddy
**mapping slots**: where the MCP server registration goes, the allow/deny and permission-prompt
flags, the instruction files a preamble is prepended to, the hooks adapter, the models and the
context globs.

- `specs/claude.yaml` — Claude Code CLI, embedded; overridable whole by `<tddyhome>/tools/claude.yaml`.
- `CodingAgentExtension` — the `ExtensionOwner` for `coding_agent`.
- `coding_agent_spec_of(&ToolDef)` — the validated `CodingAgentSpec` of one agent.
- [`api/`](api) — the values of a spec and the `CodingAgents` lookup port, for a crate that reads specs
  without the registry, the loader or the renderers. `NoCodingAgents` answers nothing.
- `slots::render` — the MCP file, flag argv, instruction files and hooks file for one launch.

Details: [docs/coding-agent-specs.md](docs/coding-agent-specs.md). Product contract:
[Claude CLI session § Launch](../../docs/ft/daemon/claude-cli-session.md#launch-from-the-claude-tool-definition).
