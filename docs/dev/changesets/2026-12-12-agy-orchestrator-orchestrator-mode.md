# 2026-12-12 — Antigravity orchestrator mode with settings permissions and PreToolUse guard

**Type:** Feature
**PR:** [#1217](https://github.com/uppin/tddy-coder/pull/1217) (`#agy-orchestrator` 4/4)
**Scope:** `tddy-coding-agent-specs`, `tddy-agent-backend`, `tddy-session-activity`, `tddy-tools`, `tddy-agent-launch`, `tddy-session-lifecycle` (plus `HookCommandParams::orchestrator_guard` defaults in `tddy-session-driver` and `tddy-session-split` test/launch literals)

Enables `project_home_main` (`project-home` and `orchestrator` roles) on `antigravity-cli`:

- **`tddy-coding-agent-specs`**: adds `ToolSlot::SettingsPermissions` (`SettingsPermissionsSlot { flag, filename }`), rendering `--settings <session_dir>/agy-settings.json` with `altScreenMode: "always"`, `trustedWorkspaces`, fail-closed `permissions.deny: ["write_file(*)", "command(*)", "execute_url(*)"]` and `permissions.allow: ["mcp(tddy-tools/*)"]`; declares `project_home_main` in `specs/antigravity.yaml`.
- **`tddy-agent-backend` / `tddy-session-activity` / `tddy-tools`**: adds `evaluate_antigravity_orchestrator_guard`, `build_antigravity_hooks_settings_with_guard` (with `HookCommandParams::orchestrator_guard`), and `tddy-tools session-hook --orchestrator-guard [--mcp-cache-dir]`, allowing only `tddy-tools` MCP calls and MCP schema-cache reads and denying native read, search, subagent, swarm, workflow, and foreign-MCP tools.
- **`tddy-agent-launch`**: adds `MainAgentFlags::spec_launch_for` and `spec_role_launch_for`, routing an overlay-instructions spec's role prompt through the overlay `AGENTS.md` with Antigravity tool patterns while keeping Claude's argv unchanged; carries the guard flag on start and resume wiring; adds `antigravity-cli` to the `project_home_prompt.md` model roster.
- **`tddy-session-lifecycle`**: adds `tests/antigravity_orchestrator_acceptance.rs` verifying orchestrator start and resume with settings, MCP, prompt, and guard. Its MCP assertion checks the main's `TDDY_REMOTE_*` daemon transport, as a Claude main's does; a project-home session has no workflow `TDDY_SOCKET`.

Code issues kept (`⚠ DURING`): `packages/tddy-agent-launch/docs/code-issues/complexity-cli-agent-steps-wire-session-agent.md` remains open. Role routing lives in `project_home_launch.rs` and the guard flag is derived in `SessionWiring::hook_params` / `ResumedWiring::hook_params`, so `wire_session_agent` gained only the spec-aware launch call.

Shipped docs:
- [Coding agent specs](../../packages/tddy-coding-agent-specs/docs/coding-agent-specs.md)
- [Session activity service](../../packages/tddy-session-activity/docs/activity-service.md)
- [Agent launch module layout](../../packages/tddy-agent-launch/docs/module-layout.md)
- [Session lifecycle test suites](../../packages/tddy-session-lifecycle/docs/test-suites.md)
