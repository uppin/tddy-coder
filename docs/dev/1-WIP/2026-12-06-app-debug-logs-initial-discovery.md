# Initial Discovery: App debug tools (browser tab and Tddy Desktop webview)

**Changeset**: wrapped 2026-12-06 — [2026-12-06-app-debug-logs-node-two.md](../changesets/2026-12-06-app-debug-logs-node-two.md) (its feature content lives in `docs/ft/coder/app-debug-tools.md`) — n2 `logs` of `#app-debug` (copied from the streak's whole-work discovery on n1, #1160)
**Date**: 2026-12-06
**Passes**: 4

## Combined Conclusions

_Rewritten after pass 4._

### Packages in play

| Package | Role today | Why this work touches it |
|---|---|---|
| `tddy-tool-engine` | Tool definitions (`ToolDef` + `json!` schemas, one module per family with `*_tool_defs()`, `is_*_tool()`, `execute_*`), `session_offered_catalog_for(SessionToolRole, …)`, `tool_call_log` (`tool-calls.jsonl`) | New tool family `app_debug_tools`; offered-catalog widening |
| `tddy-daemon-rpc` | `ExecToolRpcHandler`: auth → peer-forward → role guard → `run_locally` family chain → `record_call`; `offered_catalog` re-read per `tools/list` | Dispatch arm for the family, the gate, the audit write |
| `tddy-tools` | MCP `PermissionServer`: registers every daemon tool, advertises per `is_advertised(name, admitted)` | The new names must sit in the daemon-admitted set, never in the "always advertised" set |
| `tddy-service` (protos) | `daemon_config.proto` (`DaemonSettings{livekit, listen}`), `host.proto` (`StreamHostPrompts` + `AnswerHostPrompt`) | New `AppDebugService` proto; settings field |
| `tddy-daemon-kernel` | `DaemonConfig` (YAML source of truth), `debug: Option<String>` browser mask | `app_debug_tools:` section |
| `tddy-daemon` | wiring only (per its `CLAUDE.md`) + `daemon_config_service.rs` / `daemon_settings.rs` | wire the new service, settings apply/redact |
| `tddy-projects` | `ProjectData { project_id, name, git_url, main_repo_path, … }` in the daemon's project store | the identity check reads it |
| `tddy-desktop` (src-tauri) | Tauri 2.12.5, single window `main`, CSP `script-src 'self'`, 5 IPC commands, no devtools/eval | Rust-side `webview.eval` for the eval tool + one result command + capability |
| `tddy-client-web` | `debugMask.ts` — the only web logging abstraction (npm `debug`, `localStorage.debug`, config mask, `?debug=`) | page-side log capture + level control |
| `tddy-web` | App shell, `App.tsx` mounts config + mask; `daemonTransport.ts` picks HTTP Connect vs Tauri IPC | mounts the page-side debug agent |
| `tddy-workspace-web` | `DaemonSettingsScreen.tsx` + `settingsForm.ts` | the toggle |
| `tddy-react-commons` | `createStore` (rxjs `BehaviorSubject`), `ReactAppContainer` | state-reader registration |

### Current architecture that matters

1. **Tool availability is decided by the daemon from session records** — `SessionToolRole`
   (`ProjectHome` / `ConversationSpawner` / `Ordinary`, from `.session.yaml`), work-queue access, roster
   `replaces:` withdrawals and host env flags (`TDDY_LSP_TOOLS`, `TDDY_RESTRUCTURE_TOOLS`,
   `TDDY_SESSION_ACTION_TOOLS`). **Nothing reads the project's identity, the OS or the target.** The
   offered set (`ListExecTools` → `offered_catalog`) is re-read on every MCP `tools/list`, so a gate
   placed there is live without respawning the agent — but Claude's `--allowedTools` is fixed at spawn
   (project-home sessions only; ordinary sessions use the dynamic MCP list).
2. **Offered and executed must not disagree** — repo invariant; every family has an advertise
   predicate and an execute-time refusal (`role_guard`, `project_home_caller`, work-queue access).
3. **Audit today** — per-session `tool-calls.jsonl` (`ToolCallRecord{task_id, tool_name, args_json,
   result_json, is_error, error_message, created_unix_ms}`), read through `ListSessionToolCalls`
   (cap 500). Write failure is a `log::warn!`, **not fatal** — insufficient for a high-risk tool.
   No daemon-wide security log exists.
4. **No channel from the daemon into the page.** The page is only ever an RPC client. Server→page
   delivery exists only as server-streaming RPCs the page subscribes to. The precedent for
   daemon→page *requests with replies* is `HostService.StreamHostPrompts` + `AnswerHostPrompt`
   (`tddy-host-service/src/host_prompts.rs`): broadcast registry, owner filter by GitHub login, TTL
   (120 s), single-use `oneshot`, `tx.closed()` teardown, pump counter. Server streams work
   identically over HTTP Connect (browser) and the Tauri IPC envelope (desktop).
5. **No per-tab identity in RPC.** Calls carry a `sessionToken` field (daemon-signed JWT) →
   GitHub login → OS user. The only per-tab id is the LiveKit presence identity in `sessionStorage`.
   No daemon-side registry of connected tabs/windows.
6. **Logging.** Rust: custom `tddy-log` backend over the `log` crate, config fixed at startup
   (`LOG_CONFIG: Mutex<Option<LogConfig>>`, no setter). Browser: npm `debug` namespaces
   (`tddy:term:*`, `tddy:rpc:*`, `tddy:workspace`, `tddy:hosts`, …) toggled by a mask; ~40 raw
   `console.*` calls. **No ring buffer, no capture, no runtime level RPC.**
7. **App state** lives in `createStore` rxjs stores, module singletons
   (`sessionNotificationRegistry`, `agentActivityRegistry`), class registries
   (`SessionRuntimeRegistry`, `SessionManager`, `ConnectionProviderRegistry`) and React contexts. No
   global hook (`window.__*` — only Tauri's own `__TAURI_INTERNALS__`).
8. **CSP.** Tauri webview: `script-src 'self'` (no `unsafe-eval`) → in-page `eval`/`new Function` is
   blocked; Rust `WebviewWindow::eval` is not subject to page CSP but returns no value. Daemon-served
   browser page: **no CSP and no security headers at all**.
9. **Settings.** `DaemonConfigService.GetConfig/UpdateConfig` rewrite the daemon YAML atomically
   (YAML is the single source of truth); `DaemonSettings` carries only `livekit` + `listen`;
   `GetClientConfig` is ungated. Per-project toggles exist (`local_gh` via `SetProjectAccounts`). No
   per-user preferences RPC. No toggle gates any agent tool today.
10. **Project identity.** `ProjectData.git_url` is the only field that could name the tddy-coder
    repo; no code checks it. This repo's `origin` is `git@github.com:uppin/tddy-coder.git`; its root
    commit is `bbcb1c549b36b5dc9e29f79daeeb31b5421ce4bc`.

11. **Nothing an agent can write is a safe identity source** (pass 3). `git_url` is free text (create
    adopts an existing directory unverified; `UpdateProject` edits it), `.session.yaml` and
    `.git/config` are writable by the session's OS user, and the per-RPC resolver ignores the signed
    token `principal`, so an agent token acts as the operator on every RPC (`UpdateConfig`,
    `ProjectService`, …). An unsandboxed agent runs as the operator's OS user, owns a `0600`
    agent-tool socket serving the full UI roster, and can reach the peer-trust socket that mints
    plain user tokens. ⇒ the gate lives in the daemon, setters check the principal themselves, the
    session↔project binding comes from an operator grant held daemon-side, and the design states
    plainly that against same-uid code it is a guard-rail, not a boundary.
12. **Audit** today is per-session JSONL in user-writable dirs with no actor; the actor-attribution
    precedent is `agent-activity.jsonl` (`main-agent` vs login from the principal).
13. **Tauri 2.12.5 has `WebviewWindow::eval_with_callback`** (pass 4) — native evaluation with a
    JSON result, not governed by the page CSP; exceptions are not propagated on Windows only.
    Tddy Desktop ships on macOS and Linux only (`./install --desktop`).
14. **Deferred-work scan** (pass 4): unclaimed complexity issues on `list_exec_tools` and
    `stream_execute_tool`, oversized `tddy-tools/src/server.rs` and `tddy-daemon/src/runtime/mount_host.rs`
    — all ⚠ during (do not grow them); no todo covers debug tools or project-scoped tool gating.

### Conflicts with other WIP

None: no changeset in `docs/dev/1-WIP/` and no PRD in `docs/ft/*/1-WIP/` touches tools gating,
settings or desktop devtools.

## Exploration 1: Session tool engine, gating, audit, settings — 2026-12-06

**Agent**: Explore subagent
**Scope**: how session tools are defined, offered, gated per session, audited; settings toggles; per-OS gating

### Sequence

1. `ls` repo root + `packages/`; `git log -5` — orient (HEAD 72a6217e9).
2. Grep `is not offered to a session` in packages + docs — locate the quoted gating message.
3. Grep -l `list-tools|list_tools|ListTools|call-tool|call_tool` in `packages/*.rs` — the list/call handlers.
4. `ls` tddy-tool-engine, tddy-daemon-rpc/src/exec_tool, tddy-tools/src, tddy-session-tool-client/src, tddy-toolcall/src.
5. Read `packages/tddy-tool-engine/README.md`; `wc -l` engine sources.
6. Read `packages/tddy-tools/src/cli/session_tools.rs`.
7. Read `packages/tddy-tool-engine/src/lib.rs` — `execute_tool` dispatch, `ToolOutcome`.
8. Read `packages/tddy-tool-engine/src/read_only.rs` — project-home allow predicate.
9. Read `packages/tddy-tool-engine/src/project_home_catalogue.rs` — `session_offered_catalog`, `SessionToolRole`.
10. Read `packages/tddy-daemon-rpc/src/exec_tool/role_guard.rs`.
11. Outline grep of `packages/tddy-daemon-rpc/src/exec_tool.rs`.
12. Grep `impl ExecToolHandler`; read `packages/tddy-tool-engine/src/exec_tool_service.rs`.
13. Read `packages/tddy-daemon-rpc/src/exec_tool/ports.rs`.
14. Grep `offered_catalog`, `run_locally`, `SessionToolRole::` in daemon-rpc.
15. Read `packages/tddy-daemon-rpc/src/exec_tool/project_home.rs` (1–360).
16. Read `packages/tddy-daemon-rpc/src/exec_tool/project_home/caller.rs`.
17. Read `packages/tddy-agent-launch/src/conversation_spawn.rs` (1–80).
18. Read `exec_tool/work_queue_tools.rs` (240–300), `work_item_git_tools.rs` (50–100); grep `caller_records.rs`.
19. Outline + read `packages/tddy-tools/src/server.rs` (140–340, 860–1060).
20. Read `packages/tddy-tools/src/exec_tool_admission.rs`.
21. Grep `resolve_replaced_tools_for_defs`, `seed_subagents_or_report`, `replaces:`, `pub replaces`.
22. Read `tddy-discovery/src/agent_def.rs` (120–175), `subagent.rs` (860–910), `roster/seed.rs` (30–80).
23. Grep `TDDY_LSP_TOOLS|TDDY_SESSION_ACTION_TOOLS|TDDY_RESTRUCTURE_TOOLS`.
24. Read `tddy-agent-launch/src/jail_env_builders.rs`, `tddy-session-store/src/session_actions/tool_gate.rs`.
25. Read `tddy-tool-engine/src/tool_call_log.rs` (1–80); grep `append_tool_call` callers.
26. `ls` + Cargo.toml of `tddy-ios-emulator`; grep `cfg(target_os`.
27. Grep `target_os` in tool crates (none); outline `tddy-host-service/src/host_tooling.rs`, `ios_simulators.rs`.
28. Grep `Settings` in web `*.tsx`.
29. Grep protos for `(Get|Set|Update)…(Settings|Preference|Config)`; read `tddy-service/proto/daemon_config.proto`.
30. Read `tddy-web/src/components/settings/SettingsAppPage.tsx`, `tddy-workspace-web/src/settings/DaemonSettingsScreen.tsx`.
31. Read `tddy-daemon/src/daemon_config_service.rs` (grep), `daemon_settings.rs` (1–80).
32. Grep preference protos (none); `ls` proto dir; read `web_state.proto`.
33. Grep self-repo detection (`dogfood`, `is_tddy_coder_repo`, …) — none.
34. Grep log-level controls; read `tddy-client-web/src/lib/debugMask.ts` + callers.
35. Read `docs/ft/daemon/project-concept.md` (Data model, Project-home session); grep `ProjectData`, `local_gh`.
36. Read `tddy-session-tool-client/src/lib.rs` header + transport grep.
37. Read `tddy-session-lifecycle/src/connection_service/local_exec_tools.rs` (60–160).
38. Read `tddy-agent-launch/src/project_home_launch.rs` (40–90), `tddy-coding-agent-specs/src/claude_tools.rs` (1–40).
39. Grep `tddy-coder/src/session_participant/connection_service_participant.rs` for list-tools/call-tool.
40. `ls` tddy-desktop, tddy-tauri-rpc; grep webview eval — none.
41. `ls` tddy-livekit-rpc-web; grep browser-served RPC — none.
42. Grep `DaemonConfig` fields; read `ProjectHomeConfig`; read `exec_tools.proto` service + `ExecuteToolRequest`.

### Grep / glob

| Tool | Pattern / glob | Path scope | Notable hits |
|---|---|---|---|
| Grep | `is not offered to a session` | packages, docs | `exec_tool/work_queue_tools.rs:275`, `exec_tool/work_item_git_tools.rs:74` |
| Grep | `list-tools\|list_tools\|ListTools\|call-tool\|call_tool` | `packages/*.rs` | `tddy-tools/src/{cli.rs,cli/session_tools.rs,server.rs,remote_cli.rs,monitor_cli.rs}`, `tddy-coder/src/session_participant/connection_service_participant.rs`, `tddy-daemon-rpc/src/catalog/ports.rs`, `tddy-discovery/src/{lib.rs,catalog_service.rs}`, `tddy-sandbox-runner/src/runner.rs` |
| Grep | `impl ExecToolHandler` | packages | `tddy-daemon-rpc/src/exec_tool/ports.rs:33` only |
| Grep | `fn offered_catalog\|fn run_locally\|SessionToolRole::` | daemon-rpc | `project_home.rs:131,288`, `project_home/caller.rs:24/54/57/60/88`, `automations.rs:136`, `task_tools.rs:437-439`, `session_messages.rs:302`, `inbox_watch.rs:55` |
| Grep | `fn session_tool_role` | packages | `tddy-agent-launch/src/conversation_spawn.rs:20` |
| Grep | `resolve_replaced_tools_for_defs\|seed_subagents_or_report` | packages | `tddy-discovery/src/subagent.rs:875`, `roster/seed.rs:53` |
| Grep | `TDDY_LSP_TOOLS\|TDDY_SESSION_ACTION_TOOLS\|TDDY_RESTRUCTURE_TOOLS` | packages | `jail_env_builders.rs:59-80`, `tddy-sandbox-app/src/spawn.rs:500/509`, `tddy-tools/src/server.rs:189/204/209`, `exec_tool_admission.rs:123` |
| Grep | `append_tool_call` | packages (non-test) | `tool_call_log.rs:68/73`, `local_exec_tools.rs:140`, `connection_service_participant.rs:121`, `project_home/caller.rs:146` |
| Grep | `target_os` | tool crates | none; `tddy-ios-emulator/src/lib.rs:12-30`, `tddy-host-service/src/ios_simulators.rs:102/121` |
| Grep | `rpc (Get\|Set\|Update)…(Settings\|Preference\|Config)` | protos | `daemon_config.proto:11/12/16` only |
| Grep | `dogfood\|is_tddy_coder_repo\|self-host` | packages | none |
| Grep | `local_gh\|localGh` | packages | `tddy-projects/src/project_storage.rs:50/456-488`, `start_request_checks.rs:32`, `ProjectLocalGh.cy.tsx` |
| Grep | webview `eval` | tddy-desktop, tddy-tauri-rpc | none |

### Inspected files

#### `packages/tddy-tool-engine/src/read_only.rs`

**Why**: project-home gate predicate.

```rust
const READ_ONLY_TOOLS: [&str; 5] = ["Read", "Grep", "Glob", "ReadLints", "SemanticSearch"];
pub fn is_project_home_allowed_tool(name: &str) -> bool {
    is_read_only_tool(name)
        || crate::project_home_tools::is_project_home_tool(name)
        || crate::project_home_git_tools::is_project_home_git_tool(name)
        || crate::work_queue_tools::is_stack_tool(name)
        // … session_message, session_file, base_freshness, path_access, lsp_root, task tools
}
pub fn project_home_allowed_tools() -> Vec<String>  // "mcp__tddy-tools__<name>" for --allowedTools
```

A test (`the_project_home_allowed_tools_are_the_read_only_and_project_home_tools_as_mcp_names`) pins
the full ~120-name list.

#### `packages/tddy-tool-engine/src/project_home_catalogue.rs`

**Why**: what a session is offered.

```rust
pub enum SessionToolRole { ProjectHome, ConversationSpawner, Ordinary }
pub fn session_offered_catalog_for(role: SessionToolRole, choices: &StartChoices) -> Vec<ToolDef>
pub fn session_offered_catalog(is_project_home: bool, choices: &StartChoices) -> Vec<ToolDef> {
    if is_project_home { project_home_catalog_with(start_session_schema(choices)) }
    else { tool_catalog().into_iter().chain(session_message_tool_defs()).collect() }
}
```

Tool defs are Rust `json!` schemas (`tool_def(name, description, schema)`), never YAML.

#### `packages/tddy-agent-launch/src/conversation_spawn.rs`

```rust
pub fn session_tool_role(metadata: &tddy_core::SessionMetadata) -> SessionToolRole {
    if metadata.session_role.as_deref().is_some_and(tddy_core::session_metadata::is_orchestrator_role) { ProjectHome }
    else if metadata.recipe.as_deref().is_some_and(recipe_enables_conversation_spawn) { ConversationSpawner }
    else { Ordinary }
}
```

#### `packages/tddy-daemon-rpc/src/exec_tool/role_guard.rs`

```rust
pub(super) fn reject_refused_local_exec_tool(sessions_base, req) -> Result<(), Status> {
    reject_exec_tool_path_traversal(&req.tool_name, &req.args_json)?;
    reject_non_read_only_tool_for_project_home(sessions_base, req)
}
// … if orchestrator role && !is_project_home_allowed_tool(tool_name) && !is_write_inside_a_grant(..)
//   => Status::permission_denied("tool {tool_name} is refused: a project-home session is read-only")
```

Unreadable session metadata → `failed_precondition` (fail closed).

#### `packages/tddy-daemon-rpc/src/exec_tool/ports.rs`

**Why**: the order of checks for every exec tool call.

`answer_execute_tool`: `rpc_activity.record()` → peer forward on `daemon_instance_id` →
`authorize_exec_tool_caller(config, user_resolver, req)` (token → GitHub user → OS user) → hosted
clone branch → `serve_project_home_for_caller_held_elsewhere` → `resolve_exec_tool_worktree` →
`reject_refused_local_exec_tool` → `run_locally`. `list_exec_tools` → `offered_catalog(token, session_id)`.
`list_session_tool_calls` → `tool_call_log::read_tool_calls(&session_dir)`.

#### `packages/tddy-daemon-rpc/src/exec_tool/project_home.rs`

`run_locally` tries the families in order (stack git, group session, stack, path access, lsp root,
orchestrator lsp, base freshness, session message, orchestrator reach, granted write, session file,
inbox watch, automation, task) and falls through to `local_exec_tools.run_exec_tool_locally`; the
project-home tail does:

```rust
let (home, role) = project_home_caller(sessions_base, &req.session_id, &req.tool_name)?;
refuse_a_spawner_outside_its_own_sessions(sessions_base, &home, role, req)?;
self.refuse_a_deleted_project(&req.session_token, &home.project_id)?;
// … .execute(&home, req).await
record_call(sessions_base, req, &response);
```

`offered_catalog`: empty session id → `tool_catalog()`; else read `.session.yaml` →
`session_offered_catalog_for(session_tool_role(&metadata), …)` →
`with_work_and_group_session_tools_offered_to(catalogue, sessions_base, session_id)`.

#### `packages/tddy-daemon-rpc/src/exec_tool/work_queue_tools.rs:262-277`

```rust
if !is_stack_tool_offered_to(access, tool) {
    return Err(Status::permission_denied(format!(
        "tool {tool} is not offered to a session that is only addressed by a work queue: it \
         may read a queue's status and its pull requests only")));
}
```

#### `packages/tddy-tools/src/server.rs` and `exec_tool_admission.rs`

`PermissionServer::new()` merges `dynamic_tool_router(exec_tool_catalog() ++ project_home_remote_tool_defs() − replaced)`
when a session transport exists; env-gated routers for actions / LSP / restructure. `list_tools`:

```rust
let admitted = match admitted_exec_tool_names().await { Ok(n) => n, Err(reason) => return Err(internal_error(reason)) };
Ok(ListToolsResult { tools: self.advertised_tools_admitting(&admitted), .. })
```

```rust
pub fn is_advertised(name: &str, admitted: &[String]) -> bool {
    if is_orchestrator_lsp_tool(name) && tddy_lsp_executor::lsp_tools::lsp_tools_enabled() { return true; }
    !EXEC_CATALOG_NAMES.contains(name) || admitted.iter().any(|a| a == name)
}
```

**Consequence:** any name outside `EXEC_CATALOG_NAMES` is advertised unconditionally — a new
high-risk family must be in the daemon-admitted set, not that "always" set. `dispatch_dynamic_tool`
checks `roster.check_tool_available` then dispatches through `tddy_session_tool_client`.
`admission_from_answer`: `Failed` refuses ("No exec tool is offered until the daemon answers").

#### `packages/tddy-tools/src/cli/session_tools.rs`

`list-tools` = `PermissionServer::advertised_tool_defs()` + CLI subcommands — the build's full
inventory, **not** the session's offered set. `call-tool` runs `call_tool_by_name` in-process. Used by
`tddy-coder`'s participant for the web Inspector → Tools panel.

#### `packages/tddy-agent-launch/src/jail_env_builders.rs`, `tddy-session-store/src/session_actions/tool_gate.rs`

```rust
pub(crate) fn restructure_tools_env(&self) -> Vec<(String,String)> { if restructure_executor().is_some() { vec![(RESTRUCTURE_TOOLS_ENV, "1")] } else { vec![] } }
pub const SESSION_ACTION_TOOLS_ENV: &str = "TDDY_SESSION_ACTION_TOOLS";
```

Rationale in `tool_gate.rs`: advertise only where the host actually answers; an always-erroring
advertised tool is "worse than absent".

#### `packages/tddy-session-tool-client/src/lib.rs`

`SessionToolTransport`: `SandboxIpc` (`TDDY_SANDBOX_TOOL_IPC`), daemon UDS
(`TDDY_REMOTE_DAEMON_SOCKET` + `TDDY_REMOTE_SESSION_ID`, desktop), `DaemonHttp`
(`TDDY_REMOTE_DAEMON_URL`), `LiveKit`.

#### `packages/tddy-tool-engine/src/tool_call_log.rs`, `local_exec_tools.rs:96-147`

`TOOL_CALLS_FILENAME = "tool-calls.jsonl"`, `TOOL_CALLS_READ_CAP = 500`,
`ToolCallRecord { task_id, tool_name, args_json, result_json, is_error, error_message, job_running, created_unix_ms }`.
`run_exec_tool_locally` is "the single choke point for every exec tool this daemon serves out of its
own sessions" and always appends a record; daemon families append via `record_call` — a failed append
is `log::warn!`, not fatal.

#### `packages/tddy-service/proto/daemon_config.proto`, `tddy-daemon/src/daemon_settings.rs`, `daemon_config_service.rs`

`service DaemonConfigService { GetConfig, UpdateConfig, GetClientConfig, GetIntegrationStatus }`;
`message DaemonSettings { LiveKitSettings livekit = 1; ListenSettings listen = 2; }`;
`GetClientConfigResponse.debug = 6` (ungated browser mask). `apply_update(current, settings) -> AppliedUpdate{config, restart_required, reconnect_common_room}`;
`admit(session_token)`; `write_config` via `fs.write_atomic`; serialised with `users.yaml` enrolment.

#### `packages/tddy-workspace-web/src/settings/DaemonSettingsScreen.tsx`

`client.getConfig({sessionToken})` → `toFormState`; save → `client.updateConfig({sessionToken, settings: toUpdateSettings(form)})`;
one toggle today: `data-testid="daemon-settings-livekit-enabled"`.

#### `packages/tddy-projects/src/project_storage.rs:22`

`ProjectData { project_id, name, git_url, main_repo_path, main_branch_ref, remote_name, host_repo_paths, accounts, local_gh, home_session_id, orchestrator_defaults, deleted_at… }`.

### Findings

- Tool families are Rust modules with a predicate, defs and an executor; the daemon decides offered
  + executed from session records; MCP advertisement filters exec-catalog names through the daemon's
  answer per `tools/list`.
- No gate by project identity, OS or target exists; no settings toggle gates tools.
- The audit is per-session `tool-calls.jsonl`, non-fatal on write failure.
- `DaemonConfigService` is the settings path; adding a field touches the proto, `daemon_settings.rs`
  and `tddy-daemon-kernel` config.
- The OS-gated precedent (iOS simulator) is `#[cfg(target_os)]` plus an `Unsupported` probe outcome.

## Exploration 2: Transport into the page / webview, web + Rust logging — 2026-12-06

**Agent**: Explore subagent
**Scope**: tddy-desktop (Tauri), web logging and state, browser↔daemon connections, Rust logging, CSP

### Sequence

1. `ls packages/`, `packages/tddy-desktop{,/src-tauri}`; `find packages/tddy-desktop -type f`.
2. `cat` `src-tauri/Cargo.toml`, `tauri.conf.json`, `capabilities/default.json`, `package.json`; `wc -l src-tauri/src/*.rs`.
3. Grep `eval|devtools|invoke_handler|tauri::command|generate_handler|plugin(|WebviewUrl|emit|listen|tracing|env_logger|log::` in `src-tauri/src`.
4. Read `src-tauri/src/lib.rs` (whole), `src-tauri/src/ipc.rs` (1–200).
5. Grep `init_tddy_logger|default_log_config|LogConfig|set_max_level|reload::|SetLogLevel` in `*.rs`.
6. Read `packages/tddy-log/src/log_backend.rs` (1–120, 300–420, 560–720), `tddy-log/Cargo.toml`.
7. Grep `*.proto` for log-level RPCs (none); find all protos.
8. Grep `tddy-daemon/src/main.rs` log calls; read `tddy-service/proto/web_state.proto`; grep `rpc |service` in token/livekit/daemon_config/auth/session_room/observer/remote protos.
9. Grep `returns (stream` in all protos.
10. Grep `pub log: Option` in `*.rs`.
11. `ls` the web packages; `cat tddy-web/package.json`.
12. Grep web packages for `debug` imports, `localStorage` debug/log keys, `window.__|globalThis.__|declare global`.
13. Grep `from "debug"`, `createLogger|getLogger|logger.`.
14. Read `tddy-client-web/src/lib/debugMask.ts`; grep call sites.
15. Grep `*.rs` for `/api/config`, `pub debug:`.
16. Count / list `console.*` per web package; grep `debugLogging|import.meta.env.DEV|VITE_*DEBUG`.
17. Read `tddy-web/src/app/rpc/daemonTransport.ts`; `ls` app/rpc/tauri-web dirs.
18. Read `tddy-web/src/app/App.tsx` (1–200), `src/index.tsx`, `src/app/rpc/clientConfig.ts` (1–80).
19. Grep package.json for zustand/redux/jotai/mobx/react-query (none); grep `createContext`, `useSyncExternalStore`.
20. Read `tddy-react-commons/src/stores/index.ts`, `container/context.ts`, `container/index.tsx`, `tddy-web/src/app/composeApp.tsx`.
21. Read headers of `sessionRuntimeRegistry.ts`, `sessionManager.ts`, `sessionNotificationRegistry.ts`, `tddy-client-web/src/connections/registry.ts`, `agentActivityRegistry.ts`.
22. Read `tddy-tauri-web/src/index.ts`; grep `transport.ts`, `nativeFileDrop.ts`; read `tddy-session-web/src/rpc/daemonTransportFlavour.ts`.
23. Grep CSP/security headers in `*.rs` (none); grep `/api/config|ServeDir|fallback_service`; read `tddy-coder/src/web_server.rs` (1–160), `tddy-daemon/src/server.rs` (20–194); check `tddy-web/index.html`, `vite.config.ts` for CSP (none).
24. Read `sessionTokenStore.ts` (1–60), `auth.proto`, `authGateInterceptor.ts`.
25. Read `tddy-daemon-auth/src/auth.rs` (380–520), `tddy-service/src/participant_identity.rs` (20–80), `token.proto`; grep `web-` identities; read `presenceIdentity.ts`.
26. Grep browser LiveKit for `publishData|registerRpcMethod|DataReceived|setMetadata`; grep browser-side RPC servers; read `tddy-livekit-rpc-web/src/transport.ts` (1–60).
27. Read `host.proto` (25–75), `activity.proto` (25–50); read `tddy-host-service/src/host_prompts.rs` (1–60, 160–240), `host_prompt_stream.rs` (1–80).
28. Grep daemon crates for connected-client / presence registries (none).
29. Read `log:`/`debug:` of `dev.daemon.yaml`, `dev.desktop.yaml`, `daemon.yaml.production`, `desktop.yaml.production`; grep `install`, `scripts/package-deb.sh` for `__DAEMON_LOG_DIR__`.
30. Read `daemon_config.proto` (1–70); grep `restart_required` in `daemon_settings.rs`.
31. Grep Cargo.toml for tracing-subscriber/env_logger, tauri-plugin-log, devtools; read `tddy-desktop/docs/webview-ipc-connections.md` (1–60).
32. Grep `Cargo.lock` for tauri/wry/plugin versions; grep `eval(|\.eval|new Function(` in desktop/tauri-web/tauri-rpc/web (none).
33. Read `native_notifications/tauri_host.rs` (85–126).

### Grep / glob

| Tool | Pattern / glob | Path scope | Notable hits |
|---|---|---|---|
| Grep | `eval\|devtools\|invoke_handler\|tauri::command\|…` | `tddy-desktop/src-tauri/src` | `ipc.rs:140,153,177`, `file_drop.rs:191,200`, `lib.rs:109-126`, `lib.rs:178` (`emit_to`), `lib.rs:252` (`navigate`); no eval, no devtools |
| Grep | `init_tddy_logger` | `*.rs` | `tddy-daemon/src/main.rs`, `tddy-desktop/src-tauri/src/lib.rs`, `tddy-index-daemon/src/main.rs`, `tddy-coder/src/run.rs`, `tddy-log/src/log_backend.rs:659` |
| Grep | `log_level\|SetLog\|GetLog\|TailLog\|DebugLog` | `*.proto` | none |
| Grep | `returns (stream` | `*.proto` | `session.proto:79`, `activity.proto:33,41,49,57,64`, `host.proto:40,115,144`, `livekit.proto:22`, `tasks.proto:17,32`, … |
| Grep | `pub debug: Option<String>` | `*.rs` | `tddy-daemon-kernel/src/config.rs:220` |
| Grep | `from "debug"` | TS | `tddy-client-web/src/lib/debugMask.ts:13`, `tddy-livekit-rpc-web/src/transport.ts:27` |
| Grep | `window.__\|globalThis.__\|declare global` | web src | none |
| Grep | zustand/redux/jotai/mobx/valtio/xstate/react-query/swr | package.json | none |
| Grep | `content-security-policy\|x-frame-options\|SetResponseHeader` | `*.rs` | none |
| Grep | `connected_clients\|ClientRegistry\|web_clients\|presence_registry` | daemon crates | one test file only |
| Grep | `tauri-plugin-log\|devtools` | Cargo.toml | none |
| Grep | `eval(\|\.eval\|new Function(` | desktop, tauri-web, tauri-rpc, tddy-web | none |

### Inspected files

#### `packages/tddy-desktop/src-tauri/Cargo.toml` and `Cargo.lock`

`tauri = { version = "2", features = [] }` (no `devtools` feature); plugins `tauri-plugin-opener`,
`tauri-plugin-notification`, optional `tauri-plugin-wdio-webdriver` behind `[features] wdio` ("A
WebDriver server is a listening socket that can drive the UI and invoke commands … a release build
cannot contain it."). Logging via `log = "0.4"`. Lock: tauri 2.12.5, wry 0.57.1.

#### `packages/tddy-desktop/src-tauri/tauri.conf.json`

`"build": { "devUrl": "http://localhost:5173", "frontendDist": "../../tddy-web/dist" }`,
`"app": { "windows": [] }`; CSP `default-src 'self'; script-src 'self'; style-src-elem 'self' 'unsafe-inline'; connect-src 'self' ipc: http://ipc.localhost data: ws: wss:; frame-src 'none'; object-src 'none'; form-action 'none'; frame-ancestors 'none'; img-src 'self' https://avatars.githubusercontent.com`.

#### `packages/tddy-desktop/src-tauri/capabilities/default.json`

`"windows": ["main"]`; permissions `core:default`, `allow-tddy-rpc-connect`, `allow-tddy-rpc-send`,
`allow-tddy-rpc-disconnect`, `allow-tddy-dropped-files-describe`, `allow-tddy-dropped-file-read`.

#### `packages/tddy-desktop/src-tauri/src/lib.rs`

```rust
.invoke_handler(tauri::generate_handler![ipc::tddy_rpc_connect, ipc::tddy_rpc_send, ipc::tddy_rpc_disconnect,
    file_drop::tddy_dropped_files_describe, file_drop::tddy_dropped_file_read])
// window.emit_to(EventTarget::labeled(MAIN_WINDOW_LABEL), file_drop::NATIVE_DRAG_EVENT, step)
// .on_page_load(reap_the_departing_pages_connections)  → disconnect_all on PageLoadEvent::Started
// runtime::build(config, RuntimeOptions::for_embedded(spawn_backend)…with_notification_subscriber(..))
// WebviewWindowBuilder::new(app, MAIN_WINDOW_LABEL /* "main" */, dashboard).title("Tddy Desktop")
```

`dashboard_url()`: `VITE_URL` set → `WebviewUrl::External(url)`; else `WebviewUrl::App("index.html")`.
Only Rust→page paths today: `window.navigate(url)` and `emit_to`.

#### `packages/tddy-desktop/src-tauri/src/ipc.rs`

"Three commands make up the whole UI↔daemon contract, and the frames they carry are `rpc_envelope`
bytes — never JSON." `tddy_rpc_connect(state, channel, client_epoch, target)`; responses via
`channel.send(InvokeResponseBody::Raw(frame))`.

#### `packages/tddy-desktop/src-tauri/src/native_notifications/tauri_host.rs`

`TauriDashboardWindow`: `get_webview_window("main")`, `is_focused`, `url()`, `bring_to_front`,
`navigate(url)` — an `AppHandle` is already threaded into the daemon via `with_notification_subscriber`.

#### `packages/tddy-log/src/log_backend.rs`

`LogConfig { loggers, default: DefaultLogPolicy{level, logger}, policies: Vec<LogPolicy{selector, level, logger}>, rotation }`;
outputs `Stderr | Stdout | File | Buffer | Mute | Many`; `LOG_CONFIG: Lazy<Mutex<Option<LogConfig>>>`,
`LOG_BUFFER` (200 lines), `init_tddy_logger` → `log::set_max_level`. No runtime setter.

#### `packages/tddy-client-web/src/lib/debugMask.ts`

npm `debug`; `ACTIVE_KEY = "debug"` (`localStorage.debug`), `CONFIG_BASE_KEY = "tddy:debug:configBase"`;
exports `applyDebugMaskFromConfig`, `applyDebugMaskFromUrl`, `tddyDebug(namespace)`,
`enableDebugMask(mask)`; switching via `createDebug.enable/disable`. Output goes to `console`, nothing
buffers it.

#### `packages/tddy-web/src/app/rpc/daemonTransport.ts`, `tddy-session-web/src/rpc/daemonTransportFlavour.ts`

```ts
return win.__TAURI_INTERNALS__ === undefined ? "http" : "webview-ipc";
```

`"webview-ipc"` → `createTauriTransport({bridge: thisPagesIpcHost().openConnection(DAEMON_TARGET)})`;
else `createConnectTransport({ baseUrl: \`${origin}/rpc\`, useBinaryFormat: true })`; interceptors:
auth gate (rewrites `sessionToken` in each message), traffic meter.

#### `packages/tddy-react-commons/src/stores/index.ts`, `container/index.tsx`, `tddy-web/src/app/composeApp.tsx`

`createStore<T>` on rxjs `BehaviorSubject` (`getState/setState/useStore`, `createSliceHook`);
`ReactAppContainer.create`; `AppPorts {navigation, presence, media, roomRpc, nativeFileDrop}`.

#### `packages/tddy-coder/src/web_server.rs` (111–156)

```rust
let service = ServeDir::new(&bundle_path).append_index_html_on_directories(true).fallback(ServeFile::new(&index_path));
if let Some(config) = client_config { app = app.route("/api/config", get(...Json(config))); }
if let Some(rpc) = rpc_router { app = app.merge(rpc); }
app = app.fallback_service(service);
```

No CSP, no security headers.

#### `packages/tddy-host-service/src/host_prompts.rs`, `host_prompt_stream.rs`; `host.proto:30-44`

"Nothing in tddy asked the UI a question before this." `InMemoryHostPromptRegistry { prompts: Mutex<HashMap<..>>, issued: broadcast::Sender<PendingPrompt> }`;
owner `issued_for` (GitHub user), `PROMPT_TTL = 120 s`, single-use `oneshot`;
`pump_host_prompts(prompts, keypair, daemon_instance_id, subscriber, tx)` sends pending then follows the
broadcast, `tokio::select!` on `tx.closed()`, `PumpCount`.

#### `packages/tddy-daemon-auth/src/auth.rs` (430–490), `tddy-service/src/participant_identity.rs`

`user_resolver(&session_token)` → GitHub login; `config.os_user_for_github(&login)`;
`BROWSER_IDENTITY_PREFIXES = ["web-", "browser-"]`, `RESERVED_DAEMON_IDENTITY_PREFIX = "daemon-"`.

#### Config YAML

`dev.daemon.yaml`: `log.loggers.default.output: { file: "tmp/logs/daemon" }`, level debug,
`debug: "tddy:term:*,tddy:presenter:*,tddy:rpc:*"`. Production: `__DAEMON_LOG_DIR__/daemon`, level info;
desktop `${TDDY_HOME}/logs/{daemon,webrtc}`.

### Findings

- **Desktop**: in-process daemon over Tauri IPC (`MultiConnectionHost`, one `ServerEngine` per
  `client_epoch`, peer `webview-{epoch}`), single window `main`, strict CSP, no devtools in release, no
  eval. Rust can `navigate` and `emit_to`; `WebviewWindow::eval` is available in Tauri 2 but unused.
- **Web logging**: only the `debug`-package mask; no buffer, no capture, no level API.
- **Push into the page**: only server-streaming RPCs the page subscribes to; `StreamHostPrompts` +
  `AnswerHostPrompt` is the request/reply precedent; streams work identically over HTTP and IPC.
- **Identity**: `sessionToken` → GitHub login → OS user; no per-tab id in RPC; no tab registry.
- **Rust logging**: fixed at startup; `LOG_CONFIG` behind a `Mutex` makes a setter feasible.
- **CSP**: only the Tauri webview has one; the daemon-served page has none.
- `packages/tddy-daemon/CLAUDE.md`: `tddy-daemon` is wiring only — new services live in library crates.

## Exploration 3: Project identity, users, audit, sandbox reach, docs and todos — 2026-12-06

**Agent**: Explore subagent
**Scope**: how a project is modelled and who can change it; operator identity; audit records; what an
agent can reach (bypass routes around a tool-only gate); related PRDs and deferred work

### Sequence

1. `ls` repo root, `packages/`, `docs/`, `docs/ft`, `docs/dev/1-WIP`, `docs/dev/todo`.
2. Grep `struct Project*|ProjectStore|projects.yaml` (re-run with quoted globs after a zsh glob failure).
3. `ls packages/tddy-projects/src`, `tddy-users-file/src`, `tddy-daemon-auth/src`.
4. Read `packages/tddy-projects/src/project_storage.rs` (1–200).
5. Read `tddy-projects/src/service.rs`, `handler.rs`, `lib.rs`.
6. Read `docs/ft/daemon/project-concept.md` (1–150).
7. Grep `impl ProjectHandler for`, `fn create_project`.
8. Grep `"…tddy-coder…"` literals in `.rs/.ts/.tsx`.
9. `git remote -v`; grep `(uppin|wix-private)/tddy-coder`.
10. Read `tddy-daemon-rpc/src/project/ports.rs`; `ls project/`.
11. Read `coordinate_handlers.rs:141-221` (`create_project_at_project_coordinate`).
12. Grep `clone_without_deadline`, `projects_path_for_user`.
13. Read `tddy-daemon-kernel/src/user_paths.rs:1-70`, `tddy-spawn/src/spawner.rs:633-677`.
14. Grep `os_user_for_github`; grep `users` in yaml configs.
15. Read `tddy-users-file/src/lib.rs:1-80`, `docs/ft/daemon/session-auth.md:1-80`.
16. Grep `SessionMetadata` fields; `ls` toolcall / tool-client / tddy-tools sources.
17. Read `session_metadata.rs` owner fields; `tddy-session-tool-client/src/session_token.rs`, `lib.rs:1-200`.
18. Grep `AGENT_TOKEN_TTL`, `TokenPrincipal`; read `session_token_v2.rs:40-100, 290-335`.
19. Grep `TokenPrincipal::Agent`; grep `user_resolver`; read `tddy-daemon-auth/src/auth/entry_parts.rs:80-140`.
20. Grep docs for "principal"/"agent token"; grep `TDDY_REMOTE_SESSION_TOKEN`; read `docs/ft/web/agent-activity-pane.md:585-605`, `tddy-coding-agent-specs/src/slots/headless_mcp.rs:1-60`.
21. Grep agent-facing socket docs; read `docs/ft/coder/sandboxed-codebase-mode.md:195-252`.
22. Read `docs/dev/todo/2026-11-21-jails-run-as-the-daemons-uid.md`; grep sandbox table in `docs/ft/daemon/claude-cli-session.md`.
23. Grep `audit` across code and docs; `ls tddy-session-activity`, `tddy-log`, `tddy-task`.
24. Read `tddy-session-activity/src/project_notification_log.rs:1-60`; `log_backend.rs:1040-1065`.
25. Grep "append-only" docs; headings of `docs/ft/daemon/session-notifications.md`.
26. Read `docs/ft/web/changelog/2026-06-25-session-inspector-tools-tab-invoke-panel-durable-call-log.md`.
27. Grep Tools panel / `tool-calls.jsonl`; read `tool_call_log.rs:1-80`, `docs/ft/web/session-drawer.md:700-750`.
28. Grep devtools/eval in desktop docs/code; read `docs/ft/desktop/tddy-desktop-tauri.md` (35–100, 236–280, 369–390).
29. Read `packages/tddy-service/proto/project.proto`.
30. Read `packages/tddy-web/docs/capability-gating.md:1-60`; grep `feature_flags|capabilities:`.
31. Read `tddy-daemon-rpc/src/project/update.rs:1-130`, `soft_delete.rs:36-63`.
32. Grep `agent_tool_socket`; read `tddy-daemon-kernel/src/agent_tool_sockets.rs:1-80`.
33. Read `tddy-daemon-auth/src/local_token.rs:1-80`, `tddy-daemon/src/local_socket_server.rs:1-80`.
34. Grep `is_tddy_coder|dogfood`; read `tddy-session-web/src/NewTerminalMenu.tsx:89-155`, `clone_planner.rs:225-240`.
35. Read `tddy-changeset/src/session_metadata.rs:118-215`.
36. Grep `is_orchestrator_role`; read `exec_tool/role_guard.rs:1-60`.
37. `ls docs/ft/*/1-WIP`; headers of every `docs/dev/1-WIP/*.md`; head of `PRD-2026-10-18-host-desktops.md`.
38. Filter todo filenames by topic; grep todo for devtools/webview; read heads of 5 key todos.
39. Read `participant_identity.rs:1-80`, grep `token_service.rs`, read `presenceIdentity.ts`.
40. Read yaml `log:`/audit config; headings of `activity-log-streaming.md`, `agent-activity-pane.md`; read `agent-activity-pane.md:25-68`.
41. Grep `tddy_data_dir|auth_storage` in `daemon.yaml.production`.
42. Read `SessionToolsTab.tsx` location; web changelogs on debug; `local-web-dev.md:101-121`.
43. Grep agent-token `session_id` binding; read `daemon-settings.md:1-40`, `daemon_config_service.rs:60-95`.

### Grep / glob

| Tool | Pattern / glob | Path scope | Notable hits |
|---|---|---|---|
| Grep | `impl ProjectHandler for` | `packages/**/*.rs` | `tddy-daemon-rpc/src/project/ports.rs:10` |
| Grep | `"[^"]*tddy-coder(\.git)?"` | rs/ts/tsx | fixtures/tests only (`modelRegistryBackend.ts:130`, `sessionProjectTableFilter.test.ts:12`, `daemonWorld.tsx:100`, `target_git_key.rs:502` test with `wix-private/tddy-coder.git`) |
| Grep | `(uppin\|wix-private)/tddy-coder` | packages, scripts | tests only; `git remote -v` → `git@github.com:uppin/tddy-coder.git` |
| Grep | `is_tddy_coder\|isTddyCoder\|dogfood\|own_repo` | packages | `NewTerminalMenu.tsx:89` (session *type*, not repo) |
| Grep | `AGENT_TOKEN_TTL\|TokenPrincipal` | packages | `session_token_v2.rs:52,84,318` |
| Grep | `TokenPrincipal::Agent` (non-test) | packages | `agent_token_renewal.rs:70`, `svc_spawn_split_agent.rs:463`, `svc_session_agent_port_adapters.rs:252`, `harness_profile_request.rs:160` |
| Grep | `user_resolver` | packages | `tddy-daemon-auth/src/auth.rs:36,227`, `auth/entry_parts.rs:102` (principal ignored) |
| Grep | `TDDY_REMOTE_SESSION_TOKEN` | packages | `tddy-agent-backend/src/backend/mod.rs:222`, `tddy-coding-subagent/src/launcher.rs:24`, `tddy-tools/src/server.rs:2780`, `headless_mcp.rs:149-270` |
| Grep | `mint_local_token(` | packages | `tddy-sandbox-app/src/daemon_client.rs:60`; served by `local_socket_server.rs` |
| Grep | `audit` | rs | `tddy-log/src/log_backend.rs:1053` (test only) |
| Grep | `devtools\|\.eval\(\|eval_script\|open_devtools` | `packages/tddy-desktop` | none |
| Grep | todo content `devtools\|webview\|javascript\|browser tab\|debug tool` | `docs/dev/todo` | incidental only; no todo on debug tools or project-scoped tool gating |

### Inspected files

#### `packages/tddy-projects/src/project_storage.rs`

```rust
//! Per-user project registry (`~/.tddy/projects/projects.yaml`).
ProjectData { project_id, name, git_url, main_repo_path, main_branch_ref: Option, remote_name: Option,
  host_repo_paths: HashMap, accounts: Vec<AccountAssignment>, local_gh: bool, home_session_id,
  orchestrator_defaults, #[serde(flatten)] lifecycle: ProjectLifecycle {deleted_at, deleted_by, restored_at} }
```

No owner, kind, flags or verified-remote field; plain `serde_yaml` read / replace-write.

#### `packages/tddy-daemon-rpc/src/project/coordinate_handlers.rs:141-221`

```rust
if git_url.is_empty() { return Err(Status::invalid_argument("git_url is required")); }
// … row built with git_url: git_url.to_string(), project_id: Uuid::new_v4()
```

#### `packages/tddy-spawn/src/spawner.rs:637-661`

"Clone a git repository as the given OS user … **If `destination` already exists, skips clone.**" —
an existing directory is registered under whatever `git_url` the caller claims.

#### `packages/tddy-daemon-rpc/src/project/update.rs:1-130`

```rust
let git_url = (!git_url.is_empty()).then(|| git_url.to_string());
project_storage::update_project(&caller.projects_dir, project_id, Some(name), git_url, main_repo_path)
```

`main_repo_path` checked only by `is_dir()`. (Doc drift: `project-concept.md` § Renaming says only the
name is editable.)

#### `packages/tddy-github/src/session_token_v2.rs`

```rust
pub const AGENT_TOKEN_TTL: Duration = Duration::from_secs(86_400);
enum TokenPrincipal { Agent, Relay }   // "Absent on a user's own token"
// mint_agent(user, ttl, session_id) → principal: Some(Agent), session_id: Some(..), kind: Access
```

Principal is covered by the signature (test `a_user_token_rewritten_to_claim_the_agent_principal_is_refused`).

#### `packages/tddy-daemon-auth/src/auth/entry_parts.rs:100-110`

```rust
verifier.verify_now(token).ok().filter(|c| c.kind == TokenKind::Access).map(|c| c.login)
```

The per-RPC resolver **ignores the principal** → a 24 h agent token authenticates as the user on
ProjectService, `DaemonConfigService.UpdateConfig`, TokenService, … Principal checked only at
`agent_token_renewal.rs:70-73` (also binds `session_id`), `svc_spawn_split_agent.rs:463`,
`svc_session_agent_port_adapters.rs:252`, `harness_profile_request.rs:160`.

#### `packages/tddy-daemon-kernel/src/agent_tool_sockets.rs:1-30`

"`<data dir>/run/<os user>/daemon.sock` … Directory `0700`, socket `0600`, both owned by that user" —
"**What is served.** The daemon's finished RPC roster … — **the very handlers the UI reaches**".

#### `packages/tddy-daemon/src/local_socket_server.rs`, `tddy-daemon-auth/src/local_token.rs`

SO_PEERCRED → `mint_local_token(resolved_user)` → `signer.mint_access(&user)` — a plain user token, no
principal. Serves 13 services incl. `ProjectService`, `ExecToolService`, `SessionService`.

#### `docs/ft/coder/sandboxed-codebase-mode.md:195-252`, `docs/ft/daemon/claude-cli-session.md:99-135`

Jail refuses project hooks and `.mcp.json`; tool-IPC socket `0600`. Non-sandbox: direct PTY, host
network. Sandboxed: Seatbelt `deny network*` / Linux netns, HTTPS tunnelled to allow-listed hosts;
non-macOS `sandbox=true` → `failed_precondition`.

#### `packages/tddy-changeset/src/session_metadata.rs:118-215`

`.session.yaml` lives in the session dir; `is_orchestrator_role` is "the one decision point every 'is
this an orchestrator?' gate asks" — its input is writable by the session OS user.

#### `docs/ft/web/session-drawer.md:727-750`

Inspector **Tools Tab**: call log from `ListSessionToolCalls`; invoke panel `ListExecTools` +
JSON → `ExecuteTool` — the operator can invoke any listed tool from the web.

#### `docs/ft/web/agent-activity-pane.md:25-68, 585-600`

`agent-activity.jsonl` (`AgentActivityRecord {call_id, tool_name, input, status, result, …, source}`);
actor attribution precedent: an agent-principal token is recorded as `main-agent`.

#### `packages/tddy-session-activity/src/project_notification_log.rs`

Per-project durable `<data dir>/projects/<project_id>/notifications.jsonl`, monotonic `seq`; attention-only.

#### `docs/ft/desktop/tddy-desktop-tauri.md`

Three IPC commands; Tauri ACL scoped to `main`; "A remote-origin page gets no capabilities"; release
CSP "**no `unsafe-eval`**, no inline script".

#### `packages/tddy-service/src/token_service.rs`

`mint(session_token, room, identity)` refuses `daemon-*` and discovery-like identities but mints any
other caller-chosen identity — the identity is not bound to the login.

### Findings

- **No unspoofable "this is tddy-coder" fact exists.** `git_url` is free text on create, editable on
  update (also by an agent token), and an existing directory is adopted unverified; the live remote is
  read from a `.git/config` the agent can write.
- **A gate enforced only in `tddy-tools` or the tool listing is bypassable**: the agent's token is
  accepted on every RPC as the user; a non-sandboxed agent runs as the OS user with the full UI roster
  on its `0600` agent-tool socket and can reach the peer-trust socket that mints user tokens.
- **Robust gate requirements**: enforced in the daemon's `ExecuteTool` path *and* the browser-control
  RPC; principal and `claims.session_id == req.session_id` checked; identity not derived from
  `projects.yaml`, `git_url`, `.session.yaml` or `.git/config` alone.
- **Audit**: only per-session JSONL in user-writable dirs, no actor field; no daemon-owned audit log.
- **Docs**: no PRD on devtools/eval/console capture; no WIP changeset touches tools/settings/desktop
  devtools; no todo covers this feature. Security-adjacent todos: tokengenerator authorization,
  conversation-id binding, jailed-claude loads project `.mcp.json`, jails run as the daemon uid.

## Exploration 4: Parent reads — identity facts, Tauri eval API, deferred work — 2026-12-06

**Agent**: parent Grep/Glob/Read
**Scope**: facts the design needed after passes 1–3

### Sequence

1. `git remote -v`; `git rev-list --max-parents=0 HEAD` — the canonical remote and root commit.
2. Read `docs/ft/daemon/daemon-settings.md` (1–200) — settings service, common-room switch pattern.
3. `ls docs/ft/*`, `docs/ft/*/1-WIP`, `docs/dev/1-WIP` — product area and conflicts.
4. Grep `^(sha2|tokio|serde_json|uuid) ?=` in `Cargo.toml`; grep `sha2` in `packages/*/Cargo.toml` — dependency availability.
5. Grep `fn eval` in the registry copy of `tauri-2.12.5/src/webview/webview_window.rs`; read lines 2560–2620.
6. Grep `install` for the `--desktop` OS check.
7. `ls packages/tddy-session-web/src` (drawer files), `packages/tddy-desktop`, `packages/tddy-desktop/e2e`, `packages/tddy-client-web/src`, web cypress component dirs, `packages/tddy-daemon/tests`.
8. `ls packages/{tddy-daemon-kernel,tddy-tool-engine,tddy-daemon-rpc,tddy-desktop,tddy-client-web,tddy-session-web,tddy-workspace-web,tddy-daemon,tddy-tools}/docs/code-issues`; grep status lines of four candidate records.
9. Grep `docs/ft/*/*.md` for `ListExecTools|offered_catalog|exec tool` — the feature doc that owns session tools.

### Grep / glob

| Tool | Pattern / glob | Path scope | Notable hits |
|---|---|---|---|
| Bash | `git remote -v` | repo | `git@github.com:uppin/tddy-coder.git` |
| Bash | `git rev-list --max-parents=0 HEAD` | repo | `bbcb1c549b36b5dc9e29f79daeeb31b5421ce4bc` |
| Grep | `sha2` | `packages/*/Cargo.toml` | `tddy-build` (0.10), `tddy-code-restructuring` (0.10), `tddy-credentials` (0.11) |
| Grep | `fn eval` | tauri-2.12.5 `webview_window.rs` | `:2576 eval`, `:2584 eval_with_callback` |
| Grep | `--desktop` OS check | `install` | `:1125` "install: --desktop supports macOS and Linux" |
| Glob | `docs/code-issues` | touched packages | daemon-rpc: `complexity-exec-tool-ports-{list-exec-tools,stream-execute-tool,list-session-tool-calls}.md`; tools: `oversized-file-server.md`, …; daemon: `oversized-file-mount-host.md`, …; none for client-web, desktop, session-web |

### Inspected files

#### `~/.cargo/registry/src/*/tauri-2.12.5/src/webview/webview_window.rs:2575-2590`

```rust
  /// Evaluates JavaScript on this window.
  pub fn eval(&self, js: impl Into<String>) -> crate::Result<()> {
  /// Evaluate JavaScript with callback function on this webview.
  /// The evaluation result will be serialized into a JSON string and passed to the callback function.
  ///
  /// Exception is ignored because of the limitation on Windows. You can catch it yourself and return as string as a workaround.
  pub fn eval_with_callback(&self, js: impl Into<String>, callback: impl Fn(String) + Send + 'static) -> crate::Result<()> {
```

#### Code-issue status lines

- `complexity-exec-tool-ports-list-exec-tools.md` — `**Status:** Open — **unclaimed**`
- `complexity-exec-tool-ports-stream-execute-tool.md` — `Open — regressed 2026-10-25 … — **unclaimed**`
- `tddy-tools/…/oversized-file-server.md` — `**Restructure:** required`; `Open — partially fixed 2026-11-14`
- `tddy-daemon/…/oversized-file-mount-host.md` — `**Restructure:** required`; `Open`

### Findings

- Canonical remote and root commit recorded (the operator chose a Settings URL list over a pinned root
  commit; the root commit stays available should the list prove too weak).
- Desktop eval can stay CSP-clean through `eval_with_callback`; no new dependency anywhere
  (`sha2` already in the workspace).
- Desktop ships macOS + Linux only → Windows is "not shipped" in the capability matrix.
- No touched code issue is claimed; four are ⚠ during.
