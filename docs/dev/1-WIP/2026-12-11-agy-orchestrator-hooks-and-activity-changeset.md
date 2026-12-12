# Changeset: Antigravity CLI Lifecycle Hooks, CamelCase Activity & Conversation-ID Resume (`n1`)

**Date**: 2026-12-11
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4/5 — multi-crate Rust change (`tddy-agent-backend`, `tddy-coding-agent-specs`, `tddy-changeset`, `tddy-session-activity`, `tddy-tools`, `tddy-agent-launch`) with spec contract, hook protocol, and lifecycle acceptance tests

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-11-agy-orchestrator-hooks-and-activity-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Prerequisites

### ✅ RESOLVED HERE — `complexity: render` — [`complexity-slots-mod-render.md`](../../packages/tddy-coding-agent-specs/docs/code-issues/complexity-slots-mod-render.md)

`packages/tddy-coding-agent-specs/src/slots/mod.rs` (`render`, 66 > 60 lines) is unclaimed. Before adding new slot logic in `n1` / `n3`, move the MCP arm (the `SlotUnsupported` check plus `mcp::render_mcp`) into `render_mcp_slot` beside `render_tool_slot` in its own restructure commit before green, bringing `render` under 60 lines. `/wrap-context-docs` will delete this code-issue file.

### ⚠ DURING — `An agent kept alive in tmux across a daemon restart keeps the hooks of the exited daemon` — [`2026-11-21-tmux-agent-keeps-hooks-of-an-exited-daemon.md`](../todo/2026-11-21-tmux-agent-keeps-hooks-of-an-exited-daemon.md)

Recorded, not fixed here: re-render `antigravity-hooks-json` on every launch (both start and resume) around the recorded `hook_token` so resumed sessions always target the live daemon socket; cross-restart live tmux socket stability remains in the existing TODO.

## Responsibility

Add full lifecycle hook wiring, camelCase protojson parsing/stdout, live `model_report`, and hook-reported `conversationId` resume (`--conversation <id>`) for `antigravity-cli` (`specs/antigravity.yaml`).

## Boundaries

- Does **not** register `tddy-tools --mcp` or inject `append_system_prompt` / `AGENTS.md` overlays (`n3`, `feature/agy-orchestrator/managed-workflow`).
- Does **not** implement `--settings` permissions, `--orchestrator-guard`, or `project_home_main` (`n4`, `feature/agy-orchestrator/orchestrator-mode`).
- Does **not** modify Web UI project settings (`n2`, `feature/agy-orchestrator/project-main-agent-picker`).

## Placement

**Streak:** `#agy-orchestrator` — `n1` of 4
**PR:** #1213 (https://github.com/uppin/tddy-coder/pull/1213)
**Unit:** stack `hooks-and-activity` — position 1 of 3 (**`n1`** · `n3` · `n4`)
**Base:** `master`
**Why stacked:** root node of the `hooks-and-activity` stack; `n3` and `n4` consume its `.tddy/agy/<session_id>/` `--add-dir` overlay, hooks adapter, and `antigravity-hooks-json` capability.

## Dependencies

None (stack root on `master`).

## Draft PR contract

What Pass 2 lands in commit 2 (owned surface + failing tests) before `/green`:
- Owned API surface / types (unimplemented or failing stubs where behavior is needed): `tddy_agent_backend::antigravity_hooks` (`build_antigravity_hooks_settings`, `ANTIGRAVITY_HOOK_EVENTS`), `AntigravityHooksJson` (`ANTIGRAVITY_HOOKS_JSON`) in `tddy-coding-agent-specs/src/slots/hooks.rs`, `ConversationSlot::HookReported` in `tddy-coding-agent-specs/src/slots/conversation.rs`, `HookProtocol` (`--protocol antigravity`) in `tddy-tools/src/session_hook.rs`, and `antigravity.yaml` hook/conversation entries.
- Failing tests pinning: `antigravity-hooks-json` rendering (`--add-dir <workdir>/.tddy/agy/<session_id>` and `hooks.json` JSON), camelCase `HookEvent` / `agent_activity_request` mapping (`hookEventName`, `conversationId`, `toolCall`, `result`, `error`), `tddy-tools session-hook --protocol antigravity` protojson stdout (`{}` / `{"decision":"allow"}`), `ConversationSlot::HookReported` recording and `--conversation` resume argv, and `.tddy/agy/` git-exclude in `session_hooks_worktree.rs`.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes — all tests target `n1`'s own hook builder, parser, CLI binary, and spec/launch stubs on `master`.
**Concurrent with:** `n2` (`feature/agy-orchestrator/project-main-agent-picker`)
**Blocks:** `n3` (`feature/agy-orchestrator/managed-workflow`), `n4` (`feature/agy-orchestrator/orchestrator-mode`)

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n3 ⇒ n4      (n2: standalone)

## Affected Packages

- **tddy-agent-backend**: [README.md](../../packages/tddy-agent-backend/README.md) — add `antigravity_hooks.rs`
- **tddy-coding-agent-specs**: [coding-agent-specs.md](../../packages/tddy-coding-agent-specs/docs/coding-agent-specs.md) — `antigravity-hooks-json`, `ConversationSlot::HookReported`, `specs/antigravity.yaml`, extract `render_mcp_slot` in `slots/mod.rs`
- **tddy-changeset**: [README.md](../../packages/tddy-changeset/README.md) — camelCase aliases on `HookEvent`, `hook_event_fields` nested/camelCase handling
- **tddy-session-activity**: [activity-service.md](../../packages/tddy-session-activity/docs/activity-service.md) — `toolCall` / `result` / `error` parsing in `hook_request.rs`, initial `HookReported` conversation recording
- **tddy-tools**: [README.md](../../packages/tddy-tools/README.md) — `--protocol antigravity` flag and protojson stdout in `session_hook.rs`
- **tddy-agent-launch**: [module-layout.md](../../packages/tddy-agent-launch/docs/module-layout.md) — `.tddy/agy/` git-exclude in `session_hooks_worktree.rs`, `conversation_id` template param binding in `harness_from_spec.rs` / `conversation.rs`

## Related Feature Documentation

- [PRD-2026-12-11-agy-orchestrator-hooks-and-activity.md](./PRD-2026-12-11-agy-orchestrator-hooks-and-activity.md)
- [Claude CLI Session](../ft/daemon/claude-cli-session.md)
- [Agent Session Status](../ft/daemon/agent-session-status.md)

## Summary

Implement `agy` lifecycle hooks (`.tddy/agy/<session_id>/.agents/hooks.json` loaded via `--add-dir`), camelCase protojson parsing and stdout responses, live model reporting, and `SessionStart`-reported conversation-ID tracking for `--conversation <id>` resume.

## Background

Live `agy` probes established that `--add-dir` workspace paths are sorted alphabetically by `agy` and `workspacePaths[0]` sets `cwd`; placing the per-session overlay at `<worktree>/.tddy/agy/<session_id>/` guarantees `<worktree>` sorts first and keeps `cwd` in the worktree while isolating concurrent sessions. `agy` emits camelCase protojson (`conversationId`, `hookEventName`, `modelName`, `toolCall`) and expects valid protojson on stdout (`{"decision":"allow"}` for `PreToolUse`, `{}` for other hooks).

## Scope

- [ ] **Package Documentation**: Update `coding-agent-specs.md`, `activity-service.md`, `module-layout.md` at wrap
- [x] **Implementation**: Hooks builder, slot adapter, camelCase parser, `--protocol antigravity` CLI, `HookReported` conversation tracking, `.tddy/agy/` exclude, `antigravity.yaml`
- [x] **Testing**: All unit, CLI integration, and lifecycle acceptance tests passing
- [x] **Integration**: Spec load, hook delivery, and resume flow verified end-to-end
- [x] **Technical Debt**: Close `complexity-slots-mod-render.md` (`render` 66 → 49 lines)
- [x] **Code Quality**: Scoped `clippy` and `cargo fmt` clean

## Technical Changes

### State A (Current)
- `specs/antigravity.yaml` declares `hooks: { adapter: unsupported }`, `capabilities: []`, and `conversation: worktree` (`--continue`).
- `tddy-changeset::HookEvent` and `tddy-session-activity::hook_request::HookToolPayload` only deserialize snake_case (`hook_event_name`, `session_id`, `tool_name`, `tool_input`, `tool_response`).
- `tddy-tools session-hook` writes nothing to stdout unless `--await-answer` gets a decision.
- `session_hooks_worktree.rs` only excludes `/.tddy/hooks/`.
- `slots::render` in `tddy-coding-agent-specs/src/slots/mod.rs` is 66 lines (`complexity-slots-mod-render.md`).

### State B (Target)
- `tddy-agent-backend::antigravity_hooks` builds `<workdir>/.tddy/agy/<session_id>/.agents/hooks.json` firing `tddy-tools session-hook ... --protocol antigravity` for `SessionStart`, `PreToolUse`, `PostToolUse`, and `Stop`.
- `AntigravityHooksJson` (`antigravity-hooks-json`) implements `HooksAdapter`, passing `--add-dir <workdir>/.tddy/agy/<session_id>` via `file_load_args`.
- `HookEvent`, `hook_event_fields`, and `HookToolPayload` accept both snake_case and `agy`'s camelCase protojson (`hookEventName`, `conversationId`, `modelName`, `toolCall: { id, name, args }`, `result`, `error`), while `--protocol antigravity` emits `{"decision":"allow"}` on `PreToolUse` and `{}` on other events.
- `ConversationSlot::HookReported { hook, id_field }` records the first reported `conversationId` into `.session.yaml` `agent_conversations` on `SessionStart` and binds `conversation_id` for `agy --conversation {conversation_id}` on resume (falling back to `--continue` if absent).
- `specs/antigravity.yaml` declares `hooks: { adapter: antigravity-hooks-json }`, `conversation: { kind: hook_reported, hook: SessionStart, id_field: conversationId }`, `model_report: [{ kind: hook_field, field: modelName }]`, `activity: { messages: hooks, tool_calls: hooks, hook_messages: [{ event: SessionStart, field: lastUserInput, role: user }] }`, and `capabilities: [hooks]`.
- `render_mcp_slot` is extracted in `slots/mod.rs`.

### Delta (What's Changing)
- **tddy-agent-backend**: Add `src/antigravity_hooks.rs` + `ANTIGRAVITY_HOOK_EVENTS`.
- **tddy-coding-agent-specs**: Extract `render_mcp_slot` in `src/slots/mod.rs`; add `AntigravityHooksJson` in `src/slots/hooks.rs`; add `ConversationSlot::HookReported` in `src/slots/conversation.rs`; update `specs/antigravity.yaml` + `tests/antigravity_spec_acceptance.rs` + `tests/cli_spec_features_unit.rs`.
- **tddy-changeset**: Support camelCase aliases (`hookEventName`, `conversationId`, `modelName`) in `src/session_activity.rs`.
- **tddy-session-activity**: Parse `toolCall`, `result`, `error` in `src/hook_request.rs`; record initial `HookReported` conversation id in `src/service/conversation_rotation.rs` / `hook_reports.rs`.
- **tddy-tools**: Add `--protocol` (`antigravity`) to `SessionHookArgs` in `src/session_hook.rs` to print valid protojson stdout.
- **tddy-agent-launch**: Exclude `/.tddy/agy/` in `src/session_hooks_worktree.rs`; bind `conversation_id` in `src/harness_from_spec.rs` and `src/cli_agent_steps/conversation.rs`.

## Implementation Milestones

- [x] Milestone 1: Restructure prerequisite — extract `render_mcp_slot` in `tddy-coding-agent-specs/src/slots/mod.rs`
- [x] Milestone 2: `tddy-agent-backend::antigravity_hooks` & `AntigravityHooksJson` slot adapter
- [x] Milestone 3: CamelCase protojson parsing + `--protocol antigravity` stdout in `tddy-changeset`, `tddy-session-activity`, `tddy-tools`
- [x] Milestone 4: `ConversationSlot::HookReported`, `--conversation` resume, `.tddy/agy/` git-exclude, and `specs/antigravity.yaml`

## Testing Plan

### Testing Strategy
- **Unit + Integration + Lifecycle Acceptance**: Test pure JSON builders and camelCase parsers with unit tests, test `tddy-tools session-hook --protocol antigravity` as a subprocess CLI integration test, and test daemon start/hook/resume with an `agy` stub in `tddy-session-lifecycle`.

### Coverage Requirements
- [x] Happy path: `SessionStart`, `PreToolUse`, `PostToolUse`, `Stop` camelCase parsing, protojson stdout, `conversationId` persisted and passed to `--conversation` on resume
- [x] Fallback: resume before any `SessionStart` hook falls back to `--continue`
- [x] Edge cases: malformed hook payload still degrades fail-quiet and emits `{}` / `{"decision":"allow"}`; existing Claude/Cursor payloads unchanged

## Acceptance Tests

### tddy-coding-agent-specs
- [x] **Unit**: `antigravity_hooks_json_renders_overlay_hooks_and_add_dir_args` (`packages/tddy-coding-agent-specs/src/slots/hooks.rs`)
- [x] **Acceptance**: `antigravity_yaml_renders_start_and_resume_argv` updated for `--conversation` / `--continue` fallback (`packages/tddy-coding-agent-specs/tests/antigravity_spec_acceptance.rs`)

### tddy-session-activity & tddy-tools
- [x] **Unit**: `antigravity_camel_case_pre_and_post_tool_use_map_to_agent_activity` (`packages/tddy-session-activity/src/hook_request.rs`)
- [x] **CLI**: `session_hook_protocol_antigravity_outputs_valid_protojson` (`packages/tddy-tools-cli/tests/session_hook_cli.rs`)

### tddy-session-lifecycle
- [x] **Acceptance**: `antigravity_session_hooks_record_status_activity_and_conversation_id_for_resume` (`packages/tddy-session-lifecycle/tests/antigravity_hooks_acceptance.rs`)

## Technical Debt & Production Readiness

## Decisions & Trade-offs

- **Overlay path `<worktree>/.tddy/agy/<session_id>/` instead of `<session_dir>/`**: Live `agy` probes proved `agy` sorts `workspacePaths` alphabetically and sets `cwd = workspacePaths[0]`; placing the overlay under `<worktree>/.tddy/agy/` guarantees `<worktree>` is always `workspacePaths[0]`.

## Refactoring Needed

## Validation Results

- **Restructure Prerequisite (Milestone 1)**: Extracted `render_mcp_slot` in `packages/tddy-coding-agent-specs/src/slots/mod.rs` (`render`: 66 → 49 lines, under 60-line threshold). Closed `complexity-slots-mod-render.md`. `./test -p tddy-coding-agent-specs` passes all existing tests with only the two expected `antigravity-hooks-json` red tests (`slots::hooks::tests::antigravity_hooks_json_adapter_emits_overlay_file_and_add_dir_args` and `antigravity_hooks_slot_renders_overlay_hooks_json_and_add_dir_args`) failing for missing `file_load_args`. Clippy and `cargo fmt` clean.
- **Milestone 2 (`f3caca7f7`)**: `./test -p tddy-agent-backend --lib -- antigravity` (6 passed, 0 failed, 114 filtered) and `./test -p tddy-coding-agent-specs` (all targets passed: 91 `--lib` + 29 integration targets, 0 failed).
- **Milestone 3 (`1401b8b10`)**: `./test -p tddy-changeset`, `./test -p tddy-session-activity`, `./test -p tddy-tools`, and `./test -p tddy-tools-cli --test session_hook_cli` (16 passed, 0 failed) all passed.
- **Milestone 4**: `./test -p tddy-session-activity --test antigravity_hooks_activity_acceptance --test conversation_rotation_record` (1 + 7 = 8 passed, 0 failed), `./test -p tddy-agent-launch --lib -- conversation` (28 passed, 0 failed, 453 filtered), `./test -p tddy-agent-launch --lib -- session_hooks_worktree` (6 passed, 0 failed, 475 filtered), and `./test -p tddy-session-lifecycle --test antigravity_hooks_acceptance` (1 passed, 0 failed) all passed. `./dev cargo fmt --all` and scoped `cargo clippy -p tddy-agent-backend -p tddy-coding-agent-specs -p tddy-changeset -p tddy-session-activity -p tddy-tools -p tddy-tools-cli -p tddy-agent-launch -p tddy-session-lifecycle --tests -- -D warnings` exited 0.

## References

- [PRD-2026-12-11-agy-orchestrator-hooks-and-activity.md](./PRD-2026-12-11-agy-orchestrator-hooks-and-activity.md)

## TODO

- [x] Record initial discovery (`2026-12-11-agy-orchestrator-hooks-and-activity-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation (`PRD-2026-12-11-agy-orchestrator-hooks-and-activity.md`)
- [x] Create changeset (this document)
- [x] Restructure prerequisite: extract `render_mcp_slot` in `slots/mod.rs`
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [x] Run the touched packages' tests (`./test -p ...`) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] Validate tests (/validate-tests)
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Final validation (/validate-changes)
- [x] Linting and formatting (`cargo clippy -p ... -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
