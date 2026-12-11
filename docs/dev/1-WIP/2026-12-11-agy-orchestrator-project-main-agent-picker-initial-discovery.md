# Initial Discovery: Selectable Project-Home Orchestrator Agent in Project Defaults (n2)

**Changeset**: [2026-12-11-agy-orchestrator-project-main-agent-picker-changeset.md](./2026-12-11-agy-orchestrator-project-main-agent-picker-changeset.md)
**Date**: 2026-12-11
**Passes**: 2

## Combined Conclusions

1. **Packages & product areas in play**:
   - **Daemon / Agent Launch / Specs / Tools** (`docs/ft/daemon/`):
     - `packages/tddy-coding-agent-specs` (`specs/antigravity.yaml`, `src/slots/*`, `src/spec/*`, `src/spec.rs`, `src/capability.rs`)
     - `packages/tddy-agent-backend` (new `antigravity_hooks` module alongside `claude_hooks.rs` / `cursor_hooks.rs`)
     - `packages/tddy-changeset` (`src/session_activity.rs` `HookEvent` / `hook_event_fields`, re-exported via `tddy-core`)
     - `packages/tddy-session-activity` (`src/hook_request.rs`, `src/service/hook_reports.rs`, `src/service/conversation_rotation.rs`)
     - `packages/tddy-tools` (`src/session_hook.rs`)
     - `packages/tddy-agent-launch` (`src/cli_agent_steps.rs`, `src/cli_agent_steps/host_launch_slots.rs`, `src/cli_agent_steps/resumed_wiring.rs`, `src/cli_agent_steps/conversation.rs`, `src/project_home_launch.rs`, `src/project_home_prompt.md`, `src/session_hooks_worktree.rs`, `src/harness_from_spec.rs`)
   - **Projects & Web UI** (`docs/ft/web/`, `docs/ft/daemon/`):
     - `packages/tddy-service` (`proto/project.proto` + generated TS protos)
     - `packages/tddy-projects` (`src/project_storage.rs`)
     - `packages/tddy-daemon-rpc` (`src/project/orchestrator_defaults.rs`, `src/project/entries.rs`)
     - `packages/tddy-session-create-web` (`src/orchestratorDefaults.ts`, `src/ProjectSettingsPane.tsx`, `src/useNewSessionModalCatalog.ts`)
2. **Empirical `agy` CLI capabilities & constraints (verified via live probes)**:
   - **`--add-dir` workspace ordering**: `agy` sorts `workspacePaths` alphabetically and sets `cwd = workspacePaths[0]`. Placing per-session overlay files at `<worktree>/.tddy/agy/<session_id>/` and passing `--add-dir <worktree>/.tddy/agy/<session_id>` guarantees `<worktree>` sorts first (prefix), keeps `cwd == <worktree>`, keeps `<worktree>/.agents/` untouched, and isolates concurrent sessions in one worktree.
   - **Hooks (`<overlay>/.agents/hooks.json`)**: Fires `SessionStart`, `PreToolUse`, `PostToolUse`, `Stop` with camelCase protojson (`conversationId`, `hookEventName`, `modelName`, `transcriptPath`, `lastUserInput`, `toolCall: { id, name, args }`, plus `result` and `error` on `PostToolUse`). Stdout is parsed strictly as protojson (`{}` or `{"decision":"allow"}` / `{"decision":"deny","reason":"..."}`).
   - **MCP (`<overlay>/.agents/mcp_config.json`)**: Spawns configured stdio servers. Default timeout is 180s and calls run foreground; setting `"timeoutSeconds": -1` and `"tools": { "<wait_tool>": { "background": "always" } }` prevents timeouts and runs `WaitSessionWatchEvents` / `WaitProjectNotifications` / `WaitForTask` natively in background.
   - **Instructions (`<overlay>/AGENTS.md`)**: Auto-loads alongside `<worktree>/AGENTS.md` (verified: `.agents/rules/*.md` does NOT auto-load, whereas `AGENTS.md` and `SessionStart` `injectSteps` do).
   - **Fail-closed permissions + `PreToolUse` guard**: `--settings <session_dir>/agy-settings.json` enforces `permissions.deny: ["write_file(*)", "command(*)", "execute_url(*)"]` fail-closed inside `agy`'s engine (even if `PreToolUse` emits `allow`), `permissions.allow: ["mcp(tddy-tools/*)"]`, `altScreenMode: "always"`, and `trustedWorkspaces`. A `PreToolUse` orchestrator guard cleanly restricts `read_file` to `~/.gemini/antigravity-cli/mcp/tddy-tools/` (needed for lazy MCP schema reads) and denies native search/fs/subagent/swarm/non-`tddy-tools` MCP calls.
3. **Current State A**:
   - `specs/antigravity.yaml` declares `mcp: unsupported`, `tool_allow: unsupported`, `tool_deny: unsupported`, `permission_prompt: unsupported`, `hooks: { adapter: unsupported }`, `capabilities: []`, and resumes via `--continue` (worktree conversation).
   - `ProjectHomeSetupPane` (`CreateSessionPane`) already supports selecting any `project_home_main` agent (`whyMainCannotRun`), whereas `ProjectSettingsPane` ("New orchestrators" defaults) and `useNewSessionModalCatalog` default to `capableAgents[0]` and `OrchestratorDefaults` in `project.proto` has no `session_type` field.
   - `MainAgentFlags` in `project_home_launch.rs` hardcodes `--append-system-prompt-file`, `mcp__tddy-tools__*` names (`project_home_allowed_tools`), and `NATIVE_FILESYSTEM_TOOLS`, preventing non-Claude `project_home_main` agents from launching read-only through spec slots.
4. **Step 2b Deferred-Work Cross-Check**:
   - **Code issues**:
     - `packages/tddy-coding-agent-specs/docs/code-issues/complexity-slots-mod-render.md` (unclaimed, `render` 66 > 60 lines) → **claimed by `n1`** (`✅ RESOLVED HERE` via extracting `render_mcp_slot`).
     - `packages/tddy-agent-launch/docs/code-issues/complexity-cli-agent-steps-wire-session-agent.md` (unclaimed, `wire_session_agent` 96 > 60 lines) → referenced in `n3` / `n4` as `⚠ DURING` (do not grow `wire_session_agent`; place new logic in helpers).
   - **`docs/dev/todo/`**:
     - `2026-10-24-claude-agent-tab-shares-session-hooks.md` (`— Unrelated` / informational: per-session overlay `.tddy/agy/<session_id>/` prevents shared-worktree hook collision by construction).
     - `2026-11-21-tmux-agent-keeps-hooks-of-an-exited-daemon.md` (`⚠ DURING` for `n1`: re-render hooks file on resume around recorded `hook_token`, matching `resumed_hooks`).
     - `2026-10-24-coding-agent-native-tool-withdrawal-is-not-live-verified.md` (`— Unrelated`: covers ACP/OpenCode coding subagents; `agy` `--settings` deny was live-probed).
   - Existing tests pinning `antigravity.yaml`: `packages/tddy-coding-agent-specs/tests/antigravity_spec_acceptance.rs` and `packages/tddy-coding-agent-specs/tests/cli_spec_features_unit.rs` (`claude_and_cursor_declare_managed_workflow_and_no_other_builtin_does`, `each_builtin_cli_agent_converses_the_way_its_launch_resumes_it`).

---

## Exploration 1: Antigravity CLI Capabilities & Live Probes — 2026-12-11

**Agent**: parent CLI / docs / live `agy -p` probes
**Scope**: `agy --help`, `agy models`, `https://antigravity.google/docs/*`, local `agy` binary behavior

### Sequence
1. Ran `agy --help`, `agy agent`, `agy models`, `agy mcp --help`, `agy conversations --help`, `agy plugin --help`.
2. Read built-in skills (`antigravity_guide`, `agy-customizations`, `docs/hooks.md`, `docs/mcp_servers.md`, `docs/rules.md`, `docs/plugins.md`, `docs/json_configs.md`) and fetched live `antigravity.google/docs/{cli/reference,settings,permissions,subagents,customization-discovery,mcp}.md` + `/schemas/v1/settings.json`.
3. Ran 4 bounded `agy -p` probes testing `--add-dir`, `--settings`, `.agents/hooks.json`, `.agents/mcp_config.json`, `AGENTS.md`, `SessionStart.injectSteps`, `PreToolUse` deny, and `workspacePaths` / `cwd` sorting.

### Findings
- `agy` CLI flags: `--add-dir <dir>` (repeatable), `--settings <json-or-path>`, `--conversation <id>` (alias `-r`/`--resume`), `--continue` (`-c`), `--agent <name>`, `--model <id>`, `--effort <level>`, `--mode <auto|accept-edits|plan>`, `--prompt-interactive` (`-i`), `--dangerously-skip-permissions`.
- `agy` sorts `workspacePaths` lexicographically and uses `workspacePaths[0]` as `cwd`. Putting the per-session overlay at `<worktree>/.tddy/agy/<session_id>/` keeps `cwd == <worktree>`.
- `SessionStart` stdin payload includes `conversationId`, `hookEventName`, `modelName`, `transcriptPath`, `artifactDirectoryPath`, `lastUserInput`, `cwd`, `workspacePaths`.
- `PreToolUse` / `PostToolUse` stdin payloads include `toolCall: { id, name, args }`, `stepIdx`, plus `result` and `error` on `PostToolUse`.
- `--settings` `permissions.deny: ["write_file(*)", "command(*)"]` blocked `run_command 'echo hi'` with `Permission denied for unsandboxed(echo hi). Matches user-configured deny rule.` even when `PreToolUse` returned `{"decision":"allow"}`.
- `PreToolUse` returning `{"decision":"deny","reason":"..."}` blocked `read_file` with `tool call denied by pre-tool hook: ...`.

---

## Exploration 2: Existing `tddy-coder` Architecture for Specs, Hooks, Launch & Web Defaults — 2026-12-11

**Agent**: parent Grep/Glob/Read
**Scope**: `tddy-coding-agent-specs`, `tddy-agent-backend`, `tddy-changeset`, `tddy-session-activity`, `tddy-tools`, `tddy-agent-launch`, `tddy-service`, `tddy-projects`, `tddy-daemon-rpc`, `tddy-session-create-web`, and deferred-work records

### Sequence
1. Grepped `orchestrator`, `ProjectHomeMain`, `session-hook`, `OrchestratorDefaults`, `parse_hook_event` across `packages/` and `docs/`.
2. Read `specs/antigravity.yaml`, `specs/claude.yaml`, `src/capability.rs`, `src/spec.rs`, `src/spec/slot_shapes.rs`, `src/spec/activity_slot.rs`, `src/spec/model_report_slot.rs`, `src/slots/{mod,mcp,hooks,instructions,tools,conversation,cursor}.rs`, `tests/antigravity_spec_acceptance.rs`, `tests/cli_spec_features_unit.rs`.
3. Read `tddy-agent-backend/src/claude_hooks.rs`, `tddy-changeset/src/session_activity.rs`, `tddy-session-activity/src/hook_request.rs`, `tddy-session-activity/src/service/{hook_reports,conversation_rotation}.rs`, `tddy-tools/src/session_hook.rs`.
4. Read `tddy-agent-launch/src/{orchestrator_start,project_home_start_spec,project_home_launch,project_home_prompt.md,cli_agent_steps.rs,cli_agent_steps/host_launch_slots.rs,cli_agent_steps/resumed_wiring.rs,cli_agent_steps/conversation.rs,cli_branch_starts.rs,harness_from_spec.rs,opencode_cli_spawn.rs,session_hooks_worktree.rs,start_request_checks.rs,claude_cli_spawn_steps.rs,notify_env.rs}`.
5. Read `tddy-service/proto/project.proto`, `tddy-projects/src/project_storage.rs`, `tddy-daemon-rpc/src/project/{orchestrator_defaults,entries}.rs`, `tddy-session-create-web/src/{orchestratorDefaults.ts,orchestratorStartRequest.ts,ProjectSettingsPane.tsx,ProjectHomeSetupPane.tsx,NewSessionModal.tsx,useNewSessionModalCatalog.ts}`.
6. Checked `packages/*/docs/code-issues/` and `docs/dev/todo/`.

### Grep / glob

| Tool | Pattern / glob | Path scope | Notable hits |
|------|----------------|------------|--------------|
| Grep | `antigravity\|\bagy\b` | `packages/`, `docs/` | `specs/antigravity.yaml`, `antigravity_spec_acceptance.rs`, `adapters/antigravity_models.rs` |
| Grep | `ProjectHomeMain\|project_home_main` | `packages/` | `capability.rs:25`, `project_home_start_spec.rs:90`, `NewSessionModal.tsx`, `orchestratorStartRequest.ts` |
| Grep | `OrchestratorDefaults` | `packages/tddy-daemon-rpc/`, `packages/tddy-projects/` | `project_storage.rs:146`, `orchestrator_defaults.rs:26`, `entries.rs:80` |
| Grep | `HookEvent\|parse_hook_event` | `packages/tddy-changeset/`, `packages/tddy-core/` | `tddy-changeset/src/session_activity.rs:147,205` |

### Inspected files

#### `packages/tddy-coding-agent-specs/specs/antigravity.yaml`
**Why**: Baseline spec for `antigravity-cli`.
**Excerpt**:
```yaml
    mcp: { kind: unsupported }
    tool_allow: unsupported
    tool_deny: unsupported
    permission_prompt: unsupported
    instructions:
      files: [GEMINI.md, AGENTS.md]
    hooks: { adapter: unsupported }
    home_dirs: [".gemini"]
    capabilities: []
```

#### `packages/tddy-coding-agent-specs/src/slots/mod.rs`
**Why**: Slot rendering entrypoint (`render`) and existing `complexity-slots-mod-render.md` code issue.
**Excerpt**:
```rust
    let prompt_tool: Vec<String> = inputs.permission_prompt_tool.iter().cloned().collect();
    for (slot_name, slot, values) in [
        ("tool_allow", &agent.tool_allow, &inputs.allowed_tools),
        ("tool_deny", &agent.tool_deny, &inputs.denied_tools),
        ("permission_prompt", &agent.permission_prompt, &prompt_tool),
    ] { ... }
    if let Some(server) = &inputs.mcp_server { ... }
    if let Some(params) = &inputs.hooks { ... }
```

#### `packages/tddy-changeset/src/session_activity.rs` & `packages/tddy-session-activity/src/hook_request.rs`
**Why**: Hook stdin parsing and mapping to `ReportSessionStatus` / `ReportAgentActivity`.
**Excerpt**:
```rust
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct HookEvent {
    pub hook_event_name: String,
    #[serde(default)]
    pub session_id: Option<String>,
    ...
}
```

#### `packages/tddy-agent-launch/src/project_home_launch.rs`
**Why**: Role launch wiring for `project-home` and `orchestrator` roles.
**Excerpt**:
```rust
impl MainAgentFlags {
    fn allowed_tools() -> Vec<String> {
        tddy_tool_engine::read_only::project_home_allowed_tools()
    }
    fn denied_tools() -> Vec<String> {
        tddy_session_split::split_session::NATIVE_FILESYSTEM_TOOLS
            .iter()
            .map(|tool| (*tool).to_string())
            .collect()
    }
    fn prompt_args(&self) -> Vec<String> {
        vec!["--append-system-prompt-file".to_string(), self.prompt_file.to_string_lossy().into_owned()]
    }
```

#### `packages/tddy-projects/src/project_storage.rs` & `packages/tddy-session-create-web/src/ProjectSettingsPane.tsx`
**Why**: Check how `OrchestratorDefaults` and NewSessionModal / ProjectSettingsPane select the orchestrator agent.
**Excerpt**:
```rust
pub struct OrchestratorDefaults {
    pub model: Option<String>,
    pub effort: Option<String>,
    pub provider_account_id: Option<String>,
}
```
```tsx
  const selectedAgent = agents.find(
    (a) => a.daemonInstanceId === daemonInstanceId && a.capabilities.includes("project_home_main"),
  );
  const sessionType = catalogClient ? orchestratorSessionTypeFor(agents, daemonInstanceId) : null;
```

### Findings
- `tddy-coding-agent-specs` already has modular slot types (`McpSlot`, `ToolSlot`, `InstructionsSlot`, `HooksSlot`, `ConversationSlot`, `ActivitySlot`, `ModelReportSource`), and `antigravity.yaml` uses `agent_cli` launch (`opencode_cli_spawn::start_cli_harness_session`) which already runs `wire_session_agent`, `render_host_launch_slots`, `prepare_worktree_for_session_hooks`, and `resumed_session_wiring`.
- `ProjectSettingsPane.tsx` hardcodes picking the first `project_home_main` agent (`orchestratorSessionTypeFor`), and `OrchestratorDefaults` lacks `session_type`, whereas `NewSessionModal` and `ProjectHomeSetupPane` already list/pick `project_home_main` agents dynamically.
- All code issues in touched packages are **unclaimed**.
