# Changeset: Antigravity Managed Workflow via Per-Session MCP & Prompt Overlay (`n3`)

**Date**: 2026-12-11
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4/5 — multi-crate slot schema extension (`tddy-coding-agent-specs`, `tddy-agent-launch`), overlay `--add-dir` deduplication, and managed start/resume acceptance tests

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-11-agy-orchestrator-managed-workflow-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Prerequisites

### ⚠ DURING — `complexity: wire_session_agent` — [`complexity-cli-agent-steps-wire-session-agent.md`](../../packages/tddy-agent-launch/docs/code-issues/complexity-cli-agent-steps-wire-session-agent.md)

Recorded, not fixed here: `wire_session_agent` in `packages/tddy-agent-launch/src/cli_agent_steps.rs` is already over the 60-line threshold (96 lines). Keep `wire_session_agent` line count unchanged; place `McpSlot::OverlayDir` / helper changes inside `carry_on_the_tool_server` and `host_launch_slots.rs`.

## Responsibility

Wire per-session `tddy-tools --mcp` (`mcp_config.json` with `timeoutSeconds: -1` and `background: "always"` on wait tools) and system-prompt overlay delivery (`AGENTS.md`) via `<worktree>/.tddy/agy/<session_id>/` for `antigravity-cli`, enabling `managed_workflow` and `operator_notify`.

## Boundaries

- Does **not** implement `--settings` permissions, `--orchestrator-guard`, `MainAgentFlags` decoupling, or `project_home_main` (`n4`, `feature/agy-orchestrator/orchestrator-mode`).
- Does **not** modify Web UI project settings (`n2`, `#1214`, `feature/agy-orchestrator/project-main-agent-picker`).

## Placement

**Streak:** `#agy-orchestrator` — `n3` of 4
**PR:** #1215 (https://github.com/uppin/tddy-coder/pull/1215)
**Unit:** stack `hooks-and-activity` — position 2 of 3 (`n1` · **`n3`** · `n4`)
**Base:** `feature/agy-orchestrator/hooks-and-activity` (`n1`)
**Why stacked:** builds directly on `n1`'s `.tddy/agy/<session_id>/` `--add-dir` overlay and `antigravity-hooks-json` adapter so hooks, MCP, and `AGENTS.md` coexist in one deduplicated `--add-dir` overlay; `n4` requires `managed_workflow` because `on_home_worktree` sets `managed_codebase: true`.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` hooks-and-activity (#1213) | `AntigravityHooksJson` (`antigravity-hooks-json`), `.tddy/agy/<session_id>/` overlay + `--add-dir` arg, `/.tddy/agy/` git-exclude, `render_mcp_slot` extraction in `slots/mod.rs` | Co-locates `mcp_config.json` and `AGENTS.md` inside `.tddy/agy/<session_id>/` and deduplicates `--add-dir` alongside `hooks`; extends `render_mcp_slot` | Re-implement `AntigravityHooksJson`, `antigravity_hooks`, camelCase hook parsing, or `ConversationSlot::HookReported` |

## Draft PR contract

What Pass 2 lands in commit 2 (owned surface + failing tests) before `/green`:
- Owned API surface: `McpSlot::OverlayDir` + `McpFormat::AntigravityMcpJson` in `tddy-coding-agent-specs/src/spec/slot_shapes.rs`, `InstructionsSlot::overlay_file` (or equivalent) + `SlotInputs::session_id: Option<String>` in `tddy-coding-agent-specs/src/slots/mod.rs`, and `specs/antigravity.yaml` `managed_workflow` + `operator_notify` declarations.
- Failing tests pinning: `AntigravityMcpJson` config bytes (`timeoutSeconds: -1`, `background: "always"` on wait tools), overlay `AGENTS.md` rendering for `append_system_prompt_file`, deduplicated `--add-dir` across hooks + MCP + instructions, `carry_on_the_tool_server` registering `tddy-tools --mcp` for `McpSlot::OverlayDir`, and `antigravity-cli` managed workflow start & resume in `tddy-session-lifecycle`.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** no — tests verify hooks (`n1`) + MCP + `AGENTS.md` coexisting in one deduplicated `--add-dir` overlay and managed start/resume hook behavior from `n1`.
**Concurrent with:** none
**Blocks:** `n4` (`feature/agy-orchestrator/orchestrator-mode`)

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n3 ⇒ n4      (n2: standalone)

## Affected Packages

- **tddy-coding-agent-specs**: [coding-agent-specs.md](../../packages/tddy-coding-agent-specs/docs/coding-agent-specs.md) — `McpSlot::OverlayDir`, `McpFormat::AntigravityMcpJson`, `InstructionsSlot` overlay file, `SlotInputs::session_id`, `--add-dir` dedup, `specs/antigravity.yaml`
- **tddy-agent-launch**: [module-layout.md](../../packages/tddy-agent-launch/docs/module-layout.md) — `carry_on_the_tool_server` for `OverlayDir`, `render_host_launch_slots` passing `session_id`
- **tddy-session-lifecycle**: [test-suites.md](../../packages/tddy-session-lifecycle/docs/test-suites.md) — managed workflow start/resume acceptance test

## Related Feature Documentation

- [PRD-2026-12-11-agy-orchestrator-managed-workflow.md](./PRD-2026-12-11-agy-orchestrator-managed-workflow.md)
- [Managed Codebase Workflow](../ft/coder/managed-codebase-workflow.md)
- [Claude CLI Session](../ft/daemon/claude-cli-session.md)

## Summary

Extend `tddy-coding-agent-specs` and `tddy-agent-launch` so `antigravity-cli` registers a per-session `tddy-tools --mcp` server (without 180s timeouts and with background wait tools) and receives managed system-prompt/notify guidance in `.tddy/agy/<session_id>/`.

## Background

`agy` runs MCP tool calls synchronously in the foreground with a 180s default timeout unless configured via `mcp_config.json` `timeoutSeconds` and per-tool `background: "always"`. It also has no `--append-system-prompt-file` flag, but auto-loads `AGENTS.md` inside an `--add-dir` overlay directory.

## Scope

- [ ] **Package Documentation**: Update `coding-agent-specs.md` and `module-layout.md` at wrap
- [ ] **Implementation**: `McpSlot::OverlayDir`, `AntigravityMcpJson`, `InstructionsSlot` overlay file, `SlotInputs::session_id`, `--add-dir` dedup, `carry_on_the_tool_server`, `antigravity.yaml`
- [ ] **Testing**: Unit and lifecycle acceptance tests passing
- [ ] **Integration**: Managed start and resume tested end-to-end with `agy` stub
- [ ] **Code Quality**: Scoped `clippy` and `cargo fmt` clean

## Technical Changes

### State A (Current)
- After `n1`, `antigravity.yaml` declares `hooks`, `conversation`, `model_report`, `activity`, and `capabilities: [hooks]`, while `mcp: { kind: unsupported }` and `instructions.append_system_prompt: None`.
- `carry_on_the_tool_server` in `cli_agent_steps.rs` only creates `McpRegistration` for `McpSlot::File { .. }`.
- `SlotInputs` has no `session_id` field (only `hooks` carries `session_id`).

### State B (Target)
- `McpSlot::OverlayDir { dir_template, mcp_relpath, add_dir_flag, format }` writes `.tddy/agy/<session_id>/.agents/mcp_config.json` with `McpFormat::AntigravityMcpJson` (`timeoutSeconds: -1` + `background: "always"` on `WaitSessionWatchEvents`, `WaitProjectNotifications`, `WaitForTask`).
- `InstructionsSlot` supports an overlay destination (writing `append_system_prompt_file` contents to `<workdir>/.tddy/agy/<session_id>/AGENTS.md` when no `append_system_prompt` flag exists).
- `slots::render` deduplicates `--add-dir <overlay>` across hooks, MCP, and instructions.
- `antigravity.yaml` declares `capabilities: [hooks, managed_workflow, operator_notify]`.

### Delta (What's Changing)
- **tddy-coding-agent-specs**: Extend `slot_shapes.rs`, `slots/mcp.rs`, `slots/mod.rs`, `specs/antigravity.yaml`, and `tests/cli_spec_features_unit.rs`.
- **tddy-agent-launch**: Pass `session_id` into `SlotInputs` in `cli_agent_steps/host_launch_slots.rs` (and `opencode_cli_spawn` / `resume`); accept `McpSlot::OverlayDir` in `carry_on_the_tool_server` (`cli_agent_steps.rs`).

## Implementation Milestones

- [ ] Milestone 1: `McpFormat::AntigravityMcpJson` + `McpSlot::OverlayDir` + overlay `AGENTS.md` + `--add-dir` dedup
- [ ] Milestone 2: `tddy-agent-launch` `SlotInputs::session_id` + `carry_on_the_tool_server`
- [ ] Milestone 3: `specs/antigravity.yaml` + managed start/resume acceptance tests

## Testing Plan

### Testing Strategy
- **Unit + Lifecycle Acceptance**: Pin rendered `mcp_config.json`, `AGENTS.md`, and deduplicated `--add-dir` in `tddy-coding-agent-specs` unit tests; pin `tddy-tools --mcp` env routing and managed start/resume in `tddy-agent-launch` and `tddy-session-lifecycle`.

### Coverage Requirements
- [ ] Happy path: Managed `antigravity-cli` start and resume write `mcp_config.json` + `AGENTS.md` + `hooks.json` with one `--add-dir`
- [ ] Wait tools: `WaitSessionWatchEvents`, `WaitProjectNotifications`, `WaitForTask` configured with `background: "always"` and `timeoutSeconds: -1`
- [ ] Secret isolation: `TDDY_*` variables sit in `mcp_config.json`'s `env`, never in `agy`'s process env

## Acceptance Tests

### tddy-coding-agent-specs
- [ ] **Unit**: `antigravity_overlay_renders_mcp_instructions_and_hooks_with_one_add_dir` (`packages/tddy-coding-agent-specs/src/slots/mod.rs`)

### tddy-session-lifecycle
- [ ] **Acceptance**: `antigravity_managed_workflow_start_and_resume_wires_mcp_and_prompt_overlay` (`packages/tddy-session-lifecycle/tests/antigravity_managed_acceptance.rs`)

## Technical Debt & Production Readiness

## Decisions & Trade-offs

- **Write `AGENTS.md` in `.tddy/agy/<id>/` rather than `.agents/rules/*.md`**: Live `agy` probes proved `.agents/rules/*.md` is not auto-loaded as always-on in `agy`, whereas `AGENTS.md` at the `--add-dir` root loads on every turn without hitting `SessionStart` injection limits.

## Refactoring Needed

## Validation Results

## References

- [PRD-2026-12-11-agy-orchestrator-managed-workflow.md](./PRD-2026-12-11-agy-orchestrator-managed-workflow.md)

## TODO

- [x] Record initial discovery (`2026-12-11-agy-orchestrator-managed-workflow-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation (`PRD-2026-12-11-agy-orchestrator-managed-workflow.md`)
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
