# Changeset: Antigravity Orchestrator Mode with Settings Permissions & PreToolUse Guard (`n4`)

**Date**: 2026-12-11
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4/5 — multi-crate security & role wiring (`tddy-coding-agent-specs`, `tddy-agent-backend`, `tddy-session-activity`, `tddy-tools`, `tddy-agent-launch`) plus orchestrator lifecycle acceptance tests

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-11-agy-orchestrator-orchestrator-mode-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Prerequisites

### ⚠ DURING — `complexity: wire_session_agent` — [`complexity-cli-agent-steps-wire-session-agent.md`](../../packages/tddy-agent-launch/docs/code-issues/complexity-cli-agent-steps-wire-session-agent.md)

Recorded, not fixed here: `wire_session_agent` in `packages/tddy-agent-launch/src/cli_agent_steps.rs` is over the 60-line threshold (96 lines). Keep `wire_session_agent` line count unchanged; place role-prompt routing and `--orchestrator-guard` wiring in `project_home_launch.rs` and `cli_agent_steps/host_launch_slots.rs` / `claude_cli_spawn_steps.rs`.

## Responsibility

Enable `project_home_main` (`project-home` and `orchestrator` roles) on `antigravity-cli` using fail-closed `--settings` permissions, a `--orchestrator-guard` `PreToolUse` hook policy, spec-driven `MainAgentFlags` wiring, and harness-neutral updates to `project_home_prompt.md`.

## Boundaries

- Does **not** alter `OrchestratorDefaults` or Web UI agent pickers (`n2`, `#1214`, `feature/agy-orchestrator/project-main-agent-picker`).
- Does **not** re-implement `n1`'s hook delivery / camelCase parsing (`feature/agy-orchestrator/hooks-and-activity`) or `n3`'s MCP/instructions overlay (`feature/agy-orchestrator/managed-workflow`).

## Placement

**Streak:** `#agy-orchestrator` — `n4` of 4
**Unit:** stack `hooks-and-activity` — position 3 of 3 (`n1` · `n3` · **`n4`**)
**Base:** `feature/agy-orchestrator/managed-workflow` (`n3`)
**PR:** #1217
**Why stacked:** extends `n1`'s `antigravity_hooks` / `tddy-tools session-hook --protocol antigravity` with `--orchestrator-guard` and builds on `n3`'s `mcp_config.json` / `AGENTS.md` overlay and `managed_workflow` capability (`on_home_worktree` sets `managed_codebase: true`).

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` hooks-and-activity (#1213) | `tddy_agent_backend::antigravity_hooks`, `AntigravityHooksJson`, `tddy-tools session-hook --protocol antigravity`, `ConversationSlot::HookReported` | Adds `--orchestrator-guard` flag/policy onto `session-hook --protocol antigravity` and emits it in `antigravity_hooks` for orchestrator roles | Re-implement base hook registration, camelCase status/activity mapping, or `--conversation` resume |
| `n3` managed-workflow (#1215) | `McpSlot::OverlayDir`, `McpFormat::AntigravityMcpJson`, overlay `AGENTS.md`, `SlotInputs::session_id`, `managed_workflow` capability | Passes `project_home_prompt.md` through the overlay instructions slot alongside `tddy-tools --mcp` | Re-implement `mcp_config.json` rendering or `--add-dir` overlay deduplication |

## Draft PR contract

What Pass 2 lands in commit 2 (owned surface + failing tests) before `/green`:
- Owned API surface: `agy` `--settings` tool-policy slot rendering in `tddy-coding-agent-specs`, `evaluate_orchestrator_guard` in `tddy-session-activity` + `--orchestrator-guard` CLI flag in `tddy-tools/src/session_hook.rs`, `HookCommandParams` / `antigravity_hooks` orchestrator flag wiring, `MainAgentFlags` spec-slot decoupling in `tddy-agent-launch/src/project_home_launch.rs`, and `project_home_main` in `specs/antigravity.yaml`.
- Failing tests pinning: `agy-settings.json` fail-closed `deny` + `mcp(tddy-tools/*)` `allow` + `altScreenMode` + `trustedWorkspaces` rendering, `--orchestrator-guard` `PreToolUse` allow/deny decisions (`read_file` inside MCP schema cache vs workspace, `call_mcp_tool` `tddy-tools` vs foreign server, native `grep_search`/`invoke_subagent`/`swarm`), Claude `MainAgentFlags` argv invariance, and `antigravity-cli` orchestrator start & resume in `tddy-session-lifecycle`.

## Green wave

**Wave:** 3 of 3
**Greenable independently:** no — depends on `n1`'s hook runner and `n3`'s MCP/overlay/`managed_workflow` wiring.
**Concurrent with:** none
**Blocks:** none

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n3 ⇒ n4      (n2: standalone)

## Affected Packages

- **tddy-coding-agent-specs**: [coding-agent-specs.md](../../packages/tddy-coding-agent-specs/docs/coding-agent-specs.md) — settings-file tool-policy slot rendering, `specs/antigravity.yaml` (`project_home_main`)
- **tddy-agent-backend**: [README.md](../../packages/tddy-agent-backend/README.md) — `--orchestrator-guard` option in `antigravity_hooks`
- **tddy-session-activity**: [activity-service.md](../../packages/tddy-session-activity/docs/activity-service.md) — `PreToolUse` orchestrator guard policy evaluator
- **tddy-tools**: [README.md](../../packages/tddy-tools/README.md) — `--orchestrator-guard` / `--mcp-cache-dir` flags in `session_hook.rs`
- **tddy-agent-launch**: [module-layout.md](../../packages/tddy-agent-launch/docs/module-layout.md) — `MainAgentFlags` spec-slot decoupling in `project_home_launch.rs`, `project_home_prompt.md` updates
- **tddy-session-lifecycle**: [test-suites.md](../../packages/tddy-session-lifecycle/docs/test-suites.md) — `antigravity-cli` orchestrator acceptance tests

## Related Feature Documentation

- [PRD-2026-12-11-agy-orchestrator-orchestrator-mode.md](./PRD-2026-12-11-agy-orchestrator-orchestrator-mode.md)
- [Project Concept](../ft/daemon/project-concept.md)
- [Claude CLI Session](../ft/daemon/claude-cli-session.md)

## Summary

Make `antigravity-cli` a full `project_home_main` orchestrator harness by rendering fail-closed `--settings` permissions, enforcing a `PreToolUse` tool guard for native read/search/subagent tools, decoupling `MainAgentFlags` from Claude-only flags, and enabling `project_home_main` in `specs/antigravity.yaml`.

## Background

Claude Code enforces read-only orchestrator mode with `--disallowedTools` and `--allowedTools`. `agy` instead enforces hard tool denial via `--settings <file>` (`permissions.deny: ["write_file(*)", "command(*)", "execute_url(*)"]`) and MCP auto-approval via `permissions.allow: ["mcp(tddy-tools/*)"]`. Because `agy` lazy-loads MCP tool schemas by reading `~/.gemini/antigravity-cli/mcp/tddy-tools/*.json` with native `read_file`, blocking `read_file(*)` in `permissions.deny` would break `tddy-tools`; pairing fail-closed write/shell/browser `permissions.deny` with a `PreToolUse` orchestrator guard keeps `tddy-tools` lazy loading working while redirecting native reads, searches, and local subagents to `tddy-tools`.

## Scope

- [ ] **Package Documentation**: Update `coding-agent-specs.md`, `module-layout.md`, `activity-service.md` at wrap
- [ ] **Implementation**: Settings tool-policy slot, `--orchestrator-guard`, `MainAgentFlags` decoupling, `project_home_prompt.md`, `antigravity.yaml`
- [ ] **Testing**: All unit, CLI, and lifecycle acceptance tests passing
- [ ] **Integration**: `antigravity-cli` orchestrator start + resume verified alongside untouched Claude orchestrator tests
- [ ] **Code Quality**: Scoped `clippy` and `cargo fmt` clean

## Technical Changes

### State A (Current)
- After `n3`, `antigravity.yaml` declares `hooks`, `managed_workflow`, `operator_notify`, `tool_allow: unsupported`, `tool_deny: unsupported`, and lacks `project_home_main`.
- `project_home_start_spec::refuse_a_type_main_cannot_run` rejects `antigravity-cli` orchestrator/main starts.
- `MainAgentFlags` (`project_home_launch.rs`) hardcodes `--append-system-prompt-file`, `mcp__tddy-tools__*` names, and `NATIVE_FILESYSTEM_TOOLS`.
- `tddy-tools session-hook --protocol antigravity` emits `{"decision":"allow"}` for every `PreToolUse`.

### State B (Target)
- `ToolSlot::SettingsPermissions` (or settings-file slot in `tddy-coding-agent-specs`) renders `--settings <scratch_dir>/agy-settings.json` containing `altScreenMode: "always"`, `trustedWorkspaces`, `permissions.deny: ["write_file(*)", "command(*)", "execute_url(*)"]`, and `permissions.allow: ["mcp(tddy-tools/*)"]` whenever native tools are withdrawn.
- `antigravity_hooks` wires `--orchestrator-guard` into `PreToolUse` when the session holds an orchestrator/project-home role; `session-hook` evaluates the guard policy (allowing `read_file` only under `~/.gemini/antigravity-cli/mcp/tddy-tools/` and `call_mcp_tool` only for `tddy-tools`, denying native search/fs/subagent/swarm/web/other-MCP tools).
- `MainAgentFlags` delivers the role prompt via `SessionWiring::system_prompt_file` (flag for Claude, overlay `AGENTS.md` for Antigravity) and computes `allowed_tools` / `denied_tools` cleanly for each spec shape, keeping Claude's argv identical.
- `antigravity.yaml` declares `project_home_main` and `project_home_prompt.md` includes `antigravity-cli` in the model roster.

### Delta (What's Changing)
- **tddy-coding-agent-specs**: Settings permissions slot in `spec/slot_shapes.rs` & `slots/mod.rs`; `specs/antigravity.yaml` (`tool_allow`, `tool_deny`, `capabilities: [..., project_home_main]`).
- **tddy-agent-backend**: `antigravity_hooks` `orchestrator_guard` flag.
- **tddy-session-activity**: Pure `evaluate_antigravity_orchestrator_guard` function.
- **tddy-tools**: `--orchestrator-guard` and `--mcp-cache-dir` args on `SessionHookArgs`.
- **tddy-agent-launch**: `MainAgentFlags` in `project_home_launch.rs`, `cli_agent_steps.rs` / `claude_cli_spawn_steps.rs` orchestrator guard flag, `project_home_prompt.md`.

## Implementation Milestones

- [ ] Milestone 1: `--settings` tool-policy slot in `tddy-coding-agent-specs`
- [ ] Milestone 2: `--orchestrator-guard` in `tddy-session-activity`, `tddy-tools`, and `tddy-agent-backend`
- [ ] Milestone 3: `MainAgentFlags` decoupling in `project_home_launch.rs` + `project_home_prompt.md` + `antigravity.yaml`
- [ ] Milestone 4: Orchestrator start/resume acceptance tests + Claude regression verification

## Testing Plan

### Testing Strategy
- **Unit + CLI Integration + Lifecycle Acceptance**: Test `--settings` JSON generation, pure guard allow/deny rules, `tddy-tools session-hook` subprocess `PreToolUse` outputs, Claude `MainAgentFlags` invariance, and full daemon orchestrator start/resume in `tddy-session-lifecycle`.

### Coverage Requirements
- [ ] Fail-closed `--settings` deny rules (`write_file(*)`, `command(*)`, `execute_url(*)`) + `mcp(tddy-tools/*)` allow + `altScreenMode` + `trustedWorkspaces`
- [ ] Guard allows `call_mcp_tool` for `tddy-tools` and `read_file` inside MCP schema cache; denies workspace `read_file`, `grep_search`, `invoke_subagent`, `swarm`, `run_workflow`, foreign MCP servers
- [ ] Claude Code `MainAgentFlags` launch argv unchanged; `antigravity-cli` orchestrator starts and resumes cleanly

## Acceptance Tests

### tddy-coding-agent-specs
- [ ] **Acceptance**: `antigravity_settings_permissions_slot_renders_fail_closed_orchestrator_policy` (`packages/tddy-coding-agent-specs/tests/antigravity_orchestrator_settings_acceptance.rs`)

### tddy-session-activity & tddy-tools
- [ ] **Acceptance / CLI**: `orchestrator_guard_allows_tddy_tools_and_schema_cache_and_denies_native_tools` (`packages/tddy-session-activity/tests/antigravity_orchestrator_guard_acceptance.rs`) & `session_hook_antigravity_orchestrator_guard_denies_native_tools_and_allows_tddy_tools` (`packages/tddy-tools-cli/tests/session_hook_cli.rs`)

### tddy-agent-launch & tddy-session-lifecycle
- [ ] **Acceptance**: `antigravity_orchestrator_starts_and_resumes_with_settings_mcp_prompt_and_guard` (`packages/tddy-session-lifecycle/tests/antigravity_orchestrator_acceptance.rs`)

## Technical Debt & Production Readiness

## Decisions & Trade-offs

- **Fail-closed `--settings` for writes/shell/browser + `PreToolUse` guard for native reads/subagents**: Preserves `agy`'s lazy MCP schema loading (token efficiency) without risking unguarded file writes or shell execution if a hook ever failed open.

## Refactoring Needed

## Validation Results

## References

- [PRD-2026-12-11-agy-orchestrator-orchestrator-mode.md](./PRD-2026-12-11-agy-orchestrator-orchestrator-mode.md)

## TODO

- [x] Record initial discovery (`2026-12-11-agy-orchestrator-orchestrator-mode-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation (`PRD-2026-12-11-agy-orchestrator-orchestrator-mode.md`)
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Run the touched packages' tests (`./test -p ...`) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] Validate tests (/validate-tests)
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p ... -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
