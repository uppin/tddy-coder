# Antigravity Orchestrator Mode with Settings Permissions & PreToolUse Guard (`n4`) — PRD

**Date**: 2026-12-11
**PRD Type**: Enhancement

## Affected Features

- **Primary Feature**: [Project Concept](../ft/daemon/project-concept.md) (Project-home & orchestrator sessions)
- **Related Feature 1**: [Claude CLI Session](../ft/daemon/claude-cli-session.md)
- **Related Feature 2**: [Agent Session Status](../ft/daemon/agent-session-status.md)

## Summary

Enable `antigravity-cli` to run as a read-only `project-home` / `orchestrator` session (`Capability::ProjectHomeMain`) with fail-closed `--settings` permission rules, a `PreToolUse` orchestrator tool guard in `tddy-tools session-hook`, and spec-driven `MainAgentFlags` wiring.

## Background

Today only `claude-cli` declares `project_home_main` because `project_home_launch.rs` (`MainAgentFlags`) hardcodes `--append-system-prompt-file`, `--allowedTools mcp__tddy-tools__*`, and `--disallowedTools <NATIVE_FILESYSTEM_TOOLS>`. Live `agy` probes proved that `agy --settings <file>` enforces `permissions.deny: ["write_file(*)", "command(*)", "execute_url(*)"]` fail-closed inside `agy`'s engine, while `permissions.allow: ["mcp(tddy-tools/*)"]` auto-approves all `tddy-tools` MCP calls. Because `agy`'s lazy MCP loading requires `read_file` on `~/.gemini/antigravity-cli/mcp/tddy-tools/*.json`, a `--orchestrator-guard` mode on `tddy-tools session-hook` intercepts `PreToolUse` to allow `read_file` only inside `<home>/.gemini/antigravity-cli/mcp/tddy-tools/`, allow `call_mcp_tool` only for `ServerName == "tddy-tools"`, and deny native search/fs/subagent/swarm/web tools with a redirect to `tddy-tools`.

## Proposed Changes

### What's Changing
- Add a settings-file tool-policy slot (`--settings <scratch_dir>/agy-settings.json` via `ToolSlot` / settings renderer in `tddy-coding-agent-specs`) that writes `altScreenMode: "always"`, `trustedWorkspaces: [<workdir>, <overlay_dir>]`, `permissions.deny: ["write_file(*)", "command(*)", "execute_url(*)"]`, and `permissions.allow: ["mcp(tddy-tools/*)"]` when a role withdraws native tools.
- Add `--orchestrator-guard` (and `--mcp-cache-dir <path>` or resolved home) to `tddy-tools session-hook` + policy evaluator in `tddy-session-activity`, wired automatically by `antigravity_hooks` when the session holds `project-home` or `orchestrator` role.
- Decouple `MainAgentFlags` in `tddy-agent-launch/src/project_home_launch.rs` so its role prompt passes through `SessionWiring::system_prompt_file` (or spec `instructions` slot) and its `allowed_tools` / `denied_tools` flow through the spec's tool slots (preserving Claude's exact argv byte-for-byte).
- Add `project_home_main` capability to `specs/antigravity.yaml`.
- Lightly update `packages/tddy-agent-launch/src/project_home_prompt.md` for harness neutrality (`AskUserQuestion` / question prompts, background wait guidance) and add `antigravity-cli` to the model-roster section.

### What's Staying the Same
- Claude Code orchestrator argv, hooks, and tool restrictions remain byte-for-byte identical.
- All coding still goes through daemon-managed child sessions and `tddy-tools` MCP tools; `RequestPathAccess` continues to gate extra reads/writes.

## Impact Analysis

### Technical Impact
- **Packages**: `tddy-coding-agent-specs`, `tddy-agent-backend`, `tddy-session-activity`, `tddy-tools`, `tddy-agent-launch`, `tddy-session-lifecycle`.
- Security: Write/shell/browser execution is denied fail-closed inside `agy` via `--settings`, independent of the `PreToolUse` hook; the `PreToolUse` guard provides defense-in-depth for native read/search/subagent/swarm tools.

### User Impact
- Users can select **Antigravity** as a project's standing `main` session or start `antigravity-cli` orchestrators from `+ New session` / `NewSessionModal`.

## Implementation Plan
1. Add `--settings` tool-policy rendering in `tddy-coding-agent-specs`.
2. Add `--orchestrator-guard` PreToolUse evaluator in `tddy-session-activity` and `tddy-tools`, wired by `antigravity_hooks` for orchestrator-role launches.
3. Decouple `MainAgentFlags` in `project_home_launch.rs` and update `project_home_prompt.md`.
4. Enable `project_home_main` in `specs/antigravity.yaml` and add orchestrator start/resume/guard acceptance tests.

## Acceptance Criteria
- [ ] `antigravity-cli` orchestrator start succeeds, passes `--settings <session_dir>/agy-settings.json` with fail-closed deny rules + `mcp(tddy-tools/*)` allow + `altScreenMode: "always"` + `trustedWorkspaces`.
- [ ] `--orchestrator-guard` allows `tddy-tools` MCP calls and `read_file` inside `~/.gemini/antigravity-cli/mcp/tddy-tools/`, and denies workspace `read_file`, `grep_search`, `find_by_name`, `invoke_subagent`, `run_workflow`, `swarm`, `read_url_content`, and non-`tddy-tools` `call_mcp_tool`.
- [ ] Claude orchestrator launch argv remains byte-for-byte identical.
- [ ] Resumed `antigravity-cli` orchestrator keeps its settings, MCP, prompt overlay, and `--orchestrator-guard` hooks.

## References
- [Project Concept](../ft/daemon/project-concept.md)
- [Claude CLI Session](../ft/daemon/claude-cli-session.md)
