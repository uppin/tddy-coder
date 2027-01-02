# Coding agent specs (`tddy-coding-agent-specs`)

Product contract: [Claude CLI session § Launch](../../../docs/ft/daemon/claude-cli-session.md#launch-from-the-claude-tool-definition).
Tool schema: [`tddy-actions` declared tools](../../tddy-actions/docs/declared-tools.md).

A coding agent is a `tddy_actions_tools::ToolDef`:

- its `run:` section is the argv template;
- its `deps` name the tools it calls back through (`tddy-tools`);
- its `extensions.coding_agent` section declares the tddy **mapping slots**;
- its `extensions.session` section, when it has one, declares the session type it runs as
  ([Session types](#session-types)).

This crate owns both sections' vocabulary. `tddy-actions` stays agent-agnostic.

## The `files` library part (`tddy-coding-agent-specs-files`)

The spec files themselves and the one tool-name list live in the nested library part `files/`
(crate `tddy-coding-agent-specs-files`, flat-dependency class `library`): every `specs/*.yaml` as
an `include_str!` constant (`*_SPEC_YAML`), the base agent-env set beside it (`AGENT_ENV_BASE_YAML`,
`AGENT_ENV_BASE_EMBEDDED_PATH`), the `specs` filegroup other crates' tests read, and
`claude_tools::workspace_exec_tool_names`. Text only — it does no I/O and depends on nothing; the
spec machinery that parses the files stays here, and this crate re-exports everything under the
paths its callers already use.

A caller that may not depend on this crate — its codec pulls the deep modules in — takes the files
and the tool names from the part directly: the jail and supervisor "names no coding agent" tests
read its `specs` filegroup, and the tool-catalog and tool-router tests of `tddy-daemon-sandbox`
and `tddy-tools` call `workspace_exec_tool_names` on it. The table below's `specs/<name>.yaml`
rows are the spec files, now under `files/specs/`.

The values of a spec live in [`api/`](../api) (`tddy_coding_agent_specs::api`, re-exported under the
same names from the crate root): `CodingAgentSpec` and its section types, `Capability`,
`ConversationSlot`, the activity, effort and turn-input slots, and `CodingAgents`, the port the
registry implements (`all`, `get`, `for_session_type`, `session_type_of`, `session_types`; `NoCodingAgents` answers
nothing), and `LaunchKind` with `DeclaredSessionType` (`session_type`). The rows below name the module that parses, validates or renders each; a value's own
read-only methods are on the api type.

| Module | Holds |
|---|---|
| `lib.rs` | `builtin_specs()` (the embedded `specs/*.yaml`, every one a coding agent — the embedded text held by the [`files` library part](#the-files-library-part-tddy-coding-agent-specs-files), re-exported here) and `builtin_session_tools()` (the embedded `session-tools/*.yaml`, tool files that declare a session type without being a coding agent: `tddy-coder.yaml`, `TDDY_CODER_SPEC_YAML`). `load_agent_registry(overrides_dir)`: `BUILTIN_TOOLS ++ BUILTIN_SUPPORT_TOOLS ++ builtin_specs() ++ builtin_session_tools()` through `ToolRegistry::from_embedded`, then `load_with_owners` with `<tddyhome>/tools` and `[CodingAgentExtension, SessionExtension]`, then the refusal of an override that drops its built-in's session section ([Session types](#session-types)) |
| `session.rs` | `SessionExtension`, the `ExtensionOwner` for `session`; `SessionSection { session_type, launch, label }` (`deny_unknown_fields`); Its values `LaunchKind::{AgentCli, TddyCoder}` (`agent_cli` / `tddy_coder`) and `DeclaredSessionType { session_type, launch, label, tool_id }` are in `api/session_type.rs`. Re-exports `NO_AGENT_SESSION_TYPE` and `is_no_agent_session_type` from `tddy-workflow::session_type` |
| `session-tools/tddy-coder.yaml` | `tddy-coder`: no `coding_agent` section and no `run:`; `extensions.session: { session_type: tool, launch: tddy_coder, label: Tool }`. Its `binary.command` is never resolved — the `tddy_coder` launch spawns the start's `tool_path` |
| `spec.rs` (+ `spec/`) | The `CodingAgentSpec` sections live in submodules: `api/headless_section.rs`, `api/slot_shapes.rs` and `api/spec.rs` hold the values; `spec/acp.rs`, `spec/route_slot.rs`, `spec/pass_env.rs`, `spec/argv.rs` and `spec/variant.rs` the functions that parse and render them; `spec.rs` the parsing of the section. `CodingAgentExtension`, the `ExtensionOwner` for `coding_agent`, which deserializes the section. `coding_agent_spec_of(&ToolDef)` returns `{ id, run, agent: CodingAgentSection }`, or `SpecError::{NotACodingAgent, NoRunSection, Invalid}`. The section types are `McpSlot::File { flag, format: McpFormat::ClaudeMcpJson, strict_flag }`, `McpSlot::Placed { path, format: McpFormat::CursorMcpJson }` (a file the agent reads from a fixed place, `path` may name `{home}`), and `McpSlot::OverlayDir { dir_template, mcp_relpath, add_dir_flag, format: McpFormat::AntigravityMcpJson }` (an overlay file under `workdir`, loaded via `add_dir_flag`), `ToolSlot = Flag(FlagSlot) \| unsupported` for `tool_allow` / `tool_deny` / `permission_prompt`, `InstructionsSlot { files, append_system_prompt, rules_file, overlay_file: Option<OverlayInstructionsSlot { dir_template, file_relpath, add_dir_flag }> }`, `HooksSlot { adapter }`, `ModelsSection { default, curated }` and `context_globs` |
| `api/headless_section.rs` (headless) | `HeadlessSection { argv, env, adapter, exit_ok_if_structured, mcp: Option<McpSlot>, system_prompt, goal_params, approval_tool, workflow_mcp, route_model, fresh_session, scratch, permission_policy }` at `coding_agent.headless` (`CodingAgentSpec::headless()`, `run_section()` as a `stdio` run section, `protocol()` → `HeadlessProtocol`). `CodingAgentExtension::validate` refuses an `adapter` that `tddy_agent_backend::adapters::AdapterRegistry::builtin()` does not hold. The protocol fields are what a `SpecHeadlessBackend` workflow turn runs with beyond its argv — see [The headless protocol](#the-headless-protocol). `permission_policy: Option<HeadlessPermissionPolicy>` — who answers a headless conversation's permission requests, spelled `asks_caller` or `{ fixed: <text> }` (the text shown on its catalog row); the built-in `claude` asks its caller, `cursor`, `codex` and `oz` declare a fixed policy. Absent, the agent has no policy and `tddy-coding-subagent` does not offer it (`#agent-tools 27/32`) |
| `headless.rs` | `validate_headless` (`HeadlessSpecError::{NoHeadlessSection, UnknownAdapter}`, naming the adapter and the registered ones). `SpecHeadlessRenderer::new(fs, spec, tool, deps, adapters, launch_adapters)`, taking both registries as the `tddy-agent-backend/api` ports, implements the backend's `HeadlessRenderer` port: `slots::render` (no preamble, no hooks; `headless.mcp` overrides `coding_agent.mcp`), then `render_argv` with `prompt`, `model`, `permission_mode`, `workdir`, `session_id` / `resume`, each turn `param`, and the lists `slots` and `route_args`. `tool_server()` is the resolved `tddy-tools` dep (`TOOL_SERVER_DEP`) run with `--mcp`. A turn's allowed tools are not passed to an agent whose `tool_allow` is `unsupported` (it approves under its own mode: Cursor's `--force`, Codex's sandbox). `protocol()` is the section's `HeadlessProtocol`; `model_listing()` renders `coding_agent.models.list_command` with the renderer's resolved binary and the models adapter `models.adapter` names (`None` for a spec with no listing). Re-exports the protocol types (`HeadlessProtocol`, `SystemPromptDelivery`, `GoalParams`, `RouteModel`, `FreshSession`, `ScratchDir`), which live beside the port in `tddy_agent_backend_api::api::adapters` |
| `slots/mod.rs` | `SlotInputs` (workdir, scratch dir, MCP server — a `McpServerCommand { name, command, args, env, cwd }`, `cwd` the directory an inline registration starts the server in, `None` for no override — allowed / denied tools, permission-prompt tool, preamble, append-system-prompt file, hook params, `home` — what `{home}` resolves to: the jail's persistent home or the host's `$HOME` — and `session_id: Option<String>` for `{session_id}` expansion on overlay slots even when `hooks` is `None`). `render(&CodingAgentSpec, &SlotInputs) -> RenderedSlots { argv_extra, files }` sequences the instruction (`render_instructions_slot`), tool, MCP (`render_mcp_slot`) and hooks (`render_hooks_slot`) slots, deduplicating matching `[flag, value]` pairs (`push_flag_pair_dedup`, e.g. `--add-dir <overlay>` shared by hooks, MCP and `AGENTS.md`). `SlotError::{UnknownHooksAdapter, Io, SlotUnsupported, NoDaemonSocket, HooksUnsupported, UnboundHome, UnboundSessionId}` |
| `slots/mcp.rs` | a `File` slot: the registration file `<scratch>/claude-mcp-config.json` (`{"mcpServers": {<name>: {command, args, env?}}}`), and `flag <path> [strict_flag]`. A `Placed` slot: the registration at its resolved path, and no argv. An `OverlayDir` slot: the registration at `<workdir>/<dir_template>/<mcp_relpath>` and `add_dir_flag <overlay_dir>`; `McpFormat::AntigravityMcpJson` adds `timeoutSeconds: -1` and `tools.{WaitSessionWatchEvents, WaitProjectNotifications, WaitForTask}.background = "always"` |
| `slots/headless_mcp.rs` | the headless MCP kinds: `Inline { flag, key_prefix }` renders `-c mcp_servers.<n>.{command,args,env_vars}=…` (`render_inline_mcp`; TOML values; env vars named, never valued, and `env_vars` left out when the server has no env), then `-c mcp_servers.<n>.cwd="<dir>"` (`render_inline_mcp_cwd`) when the server names a `cwd` — how a headless Codex conversation's `tddy-tools` starts in the conversation directory that holds its session pointer, `Argv { flag }` writes a servers-by-name file (`ARGV_MCP_FILE`) owner-only under the scratch dir and renders `--mcp <path>`, `Workdir { path, format }` writes `<workdir>/<path>` (`cursor-mcp-json`). `mcp_written_paths` lists every kind's files, which `RenderedSlots.written` carries so the launcher records them in `headless/<conversation>/written-files` |
| `slots/tools.rs` | one flag per value (`--allowedTools a --allowedTools b`) |
| `slots/instructions.rs` | the preamble prepended once to each declared instruction file that exists (a file already led by it is unchanged), plus `read_overlay_prompt_file_on` / `read_overlay_prompt_file_on` for overlay `AGENTS.md` delivery when no `append_system_prompt` flag exists |
| `slots/hooks.rs` | `HooksAdapter` (`render`, `delivery` — `File` or `Argv`; every launch, start or resume, renders either kind again — `try_render`, which an adapter overrides to refuse params it cannot honour or to deliver `RenderedHooks::Argv`, `file_load_args(hooks_file)`, the flags that load a rendered file and that `slots::render` adds beside it, and `legacy_shared_file` / `release_legacy_shared_file`, a worktree-wide file an earlier build wrote every session's hooks into and what becomes of it once the daemon's entries are out — `LegacyRelease::{Keep, Rewrite, Remove}`), `ClaudeSettingsLocal` (`claude-settings-local`), which renders the session's own `<workdir>/.tddy/hooks/<session_id>/claude-settings.json` with `tddy_agent_backend_hooks::build_claude_hooks_settings`, loads it with `--settings <file>`, and names `.claude/settings.local.json` as its legacy shared file (released by `tddy_agent_backend_hooks::claude_hooks::session_file::release_legacy_claude_settings`: the `session-hook` and hook-log commands and the route `env` beside them go, every other key stays), `AntigravityHooksJson` (`antigravity-hooks-json`), which renders `<workdir>/.tddy/agy/<session_id>/.agents/hooks.json` with `tddy_agent_backend_hooks::build_antigravity_hooks_settings` and passes `--add-dir <workdir>/.tddy/agy/<session_id>` via `file_load_args`, and `MuseConfigArg` (`muse-config-arg`), which renders no file: `-c hooks=<json>` argv built by `tddy_agent_backend_hooks::build_muse_hooks_config_value`, params without a socket refused as `NoDaemonSocket`. `adapter(name)` returns the adapter, and refuses an unknown name |
| `slots/cursor.rs` | `render_cursor_mcp_json` (compact `{"mcpServers": …}`), `placed_path`, `render_rules_file` (the preamble written whole to `<workdir>/<rules_file>`), and `CursorHooksJson` (`cursor-hooks-json`): `<workdir>/.cursor/hooks.json`, the seven Cursor events each running `tddy-tools session-hook --daemon-socket <socket>`, every `/` in the file escaped as `\/` (Cursor reads the file through a comment strip blind to string literals, which an escaped solidus never matches). Params without a socket are `NoDaemonSocket`, never a `daemon_url` fallback |
| `specs/claude.yaml` | Claude Code CLI. Its `coding_agent.headless` section renders `claude -p {prompt} --output-format stream-json --verbose [--permission-mode] [--model] [--resume\|--session-id] <slots> <route_args>`, registers MCP with `--mcp-config` and no `--strict-mcp-config` (a headless run keeps the user's own servers), reads through `claude-stream-json` and sets `exit_ok_if_structured: true`; its protocol is `system_prompt: flag`, `goal_params: { read_only_plan: { permission_mode: plan }, accept_edits: { permission_mode: acceptEdits } }`, `approval_tool` and `workflow_mcp` set, `route_model: { kind: replaced_if_route_has, flag: --model }`, `fresh_session: caller`, `scratch: session_dir`. Its `run.env` declares `CLAUDE_CODE_NO_FLICKER: "1"` (the fullscreen renderer; `#agent-tools 19/19` — no launch path adds it out of band, so an override without it starts Claude inline). Beside `run:` and `extensions.coding_agent`, it carries the generic jail sections a sandboxed launch lowers: `home: { kind: persistent, key: claude }`, `files:` (credentials seed-once, install mirrors, `CLAUDE_CODE_TMPDIR` / `CLAUDE_TMPDIR` overlays), `secrets:` (`CLAUDE_CODE_OAUTH_TOKEN` from the host env, `when: unrouted`), `policy:` and `network:` (Anthropic API, telemetry and login hosts, `oauth_inbound: true`) — see [Claude CLI session § The jail](../../../docs/ft/daemon/claude-cli-session.md#the-jail-from-the-claude-tool-definition) |
| `specs/claude.yaml` (variants) | `coding_agent.variants.host_agent`: `args: [--strict-mcp-config, --setting-sources, user]` and `withdraw_native: [Read, Write, Edit, MultiEdit, NotebookEdit, Bash, BashOutput, KillShell, Glob, Grep, LS]`. It is the agent a split session and `tddy-sandbox-app --codebase-mode sandboxed` run on this host against a codebase that lives elsewhere. The checkout's `.mcp.json` and `.claude/settings.json` hooks cannot configure it, and no native filesystem or shell tool reaches this host's disk. Its launchers clear the MCP slot's `strict_flag`, because the variant already passes it |
| `lib.rs` variants (`#agent-tools 10/12`) | `CodingAgentSection.variants: BTreeMap<String, AgentVariant { args, withdraw_native }>` (`#[serde(default)]`, `deny_unknown_fields`) and `HOST_AGENT_VARIANT`. `variant_args(spec, name)` returns the variant's `args`, then `tool_deny`'s flag once per `withdraw_native` tool. It refuses an undeclared variant with `VariantError::Unknown`, naming the declared ones, and a variant that withdraws tools through an `unsupported` deny slot with `VariantError::DenyUnsupported` |
| `spec/acp.rs` (ACP, `#agent-tools 11/12`) | `AcpSection { command, env, hooks_adapter, mcp, tool_deny, withdraw_native }` at `coding_agent.acp` (`CodingAgentSpec::{acp, acp_mcp, acp_tool_deny}`, `run_section()`; `acp_command(spec, ..)`); `run.transport: acp`; `McpSlot::AcpSession` (`acp-session`); `ToolSlot::{AcpMeta { acp_meta: <path> }, ConfigEnv { config_env: <VAR> }}`. `CodingAgentExtension::validate` refuses a `hooks_adapter` that `AcpHooksAdapters::builtin()` does not hold. `package_runner(def, host)` binds the param `claude-acp.yaml` uses to run `bunx` only when the binary came from `binary.command` |
| `slots/acp.rs` | `acp_mcp_servers` (the `session/new` `mcp_servers`), `acp_withdrawal -> AcpWithdrawal` (`acp_meta`: the nested `_meta` object listing `withdraw_native`; `config_env`: `{"tools": {<name>: false}}` for that variable) |
| `specs/claude-acp.yaml` | `bunx claude-agent-acp` (`TDDY_CLAUDE_AGENT_ACP_CLI` names a bare binary); MCP `acp-session`; `tool_deny: { acp_meta: claudeCode.options.disallowedTools }` |
| `specs/codex-acp.yaml` | `codex-acp [route_args]`, `binary.sibling_of: codex`, `deps: [codex, tddy-tools]`, `hooks_adapter: codex-acp-login`, `tool_deny: unsupported` (a managed session refuses it) |
| `specs/opencode.yaml` (ACP) | `coding_agent.acp`: `opencode acp`, no `hooks_adapter`, `tool_deny: { config_env: OPENCODE_CONFIG_CONTENT }`; the PTY sections unchanged |
| `claude_tools.rs` | Claude's tool vocabulary for its `tool_allow` / `tool_deny` slots: `workspace_exec_tool_names` (mirrors `tddy_tool_engine::tool_catalog`; the list itself lives in the [`files` library part](#the-files-library-part-tddy-coding-agent-specs-files), re-exported here), `build_claude_allowlist(subagent_enabled, replaced)`, `build_claude_disallowlist(replaced)`, `effective_replaced_tools` and `PERMISSION_PROMPT_TOOL`. It lives with Claude's spec because the jail crates name no agent |
| `specs/cursor.yaml` | Cursor Agent CLI: `agent [--resume {chat_id}] [--model {model}] <slots> [{prompt}]`, or the bundled `node` and `index.js` when the binary is the launcher script; placed `{home}/.cursor/mcp.json`; the managed-workflow `rules_file`; `cursor-hooks-json`; `tool_allow` / `tool_deny` / `permission_prompt` all `unsupported`. Jail sections: `home: { kind: persistent, key: cursor }`, seed-once `~/.cursor/{auth,cli-config}.json`, the install mirrored, `CURSOR_TMPDIR` / `CURSOR_SKIP_KEYCHAIN` / `CI` overlays, `policy:` and `network.egress.hosts` — see [Cursor CLI session § Launch](../../../docs/ft/daemon/cursor-cli-session.md#launch-from-the-cursor-tool-definition) |
| `specs/cursor.yaml` (headless) | `coding_agent.headless`: `agent [--plan] [--resume {session_id}] -p {prompt} [--model] --output-format stream-json --stream-partial-output [--force] --trust --approve-mcps <slots>`; `plan` and `force` are turn params (the workflow backend binds `force`, a conversation does not). `adapter: cursor-stream`; `headless.mcp: { kind: workdir, path: .cursor/mcp.json }`. `models` gains `list_command: ["{binary}", --list-models]` and `adapter: cursor-models`. Protocol: `system_prompt: prepend`, `goal_params: { always: { force: "1" }, plan_mode: { plan: "1" } }`, `workflow_mcp`, `fresh_session: agent`, `scratch: workdir` (its MCP file lies in the worktree) |
| `specs/codex.yaml` | Codex CLI (`codex`, `TDDY_CODEX_CLI`): `codex-cli` sessions run `codex [{prompt}]` (the first prompt as the positional `[PROMPT]`); headless `exec <slots> -C {workdir} -s {sandbox_mode\|workspace-write} --json [resume] <route_args> [-m {model}] [{thread}] {prompt}`, `adapter: codex-jsonl`, `exit_ok_if_structured: true`; `headless.env` `BROWSER: "{self_exe}"` and `TDDY_CODEX_OAUTH_OUT: "{session_dir}/codex_oauth_authorize.url"` (its OAuth capture: the one `TDDY_*` variable a headless agent sees); protocol `system_prompt: prepend`, `goal_params: { read_only_plan: { sandbox_mode: read-only } }`, `route_model: { kind: replaced }`, `fresh_session: agent`, `scratch: session_dir`; MCP `inline` (`-c`, `mcp_servers`); `tool_deny: unsupported`; `placements: [host]` |
| `specs/oz.yaml` | Warp's headless runner (`oz`, `TDDY_OZ_CLI`), distinct from `warp.yaml`: headless `oz agent run -p {prompt} --output-format ndjson -C {workdir} [--conversation] [--model] <slots> [--profile]`, `adapter: oz-ndjson`; protocol `system_prompt: prepend`, `workflow_mcp`, `fresh_session: agent`, `scratch: session_dir`; MCP `argv` (`--mcp`); tool slots `unsupported`; `placements: [host]` |
| `specs/opencode.yaml` | OpenCode CLI: `opencode` then `--continue` on a resume, else `[--model {model}] [--prompt {prompt}]`; `mcp`, hooks and tool slots `unsupported`; `models: { list_command: ["{binary}", models], adapter: opencode-models }`; `route: { required_in_jail: true, providers: [openai_responses, openai_chat], shape: inline_config, config_env: OPENCODE_CONFIG_CONTENT, key_env: OPENCODE_PROVIDER_KEY }`; `route_slot_errors` refuses at load an `inline_config` slot without `config_env`, with a `TDDY_*` one, or with a `files_dir` (`tests/route_inline_config_load.rs`); `routed_agent` copies `route.config_env` into `RoutedAgent.config_env``; `placements: [host, jail]` — see [OpenCode CLI session](../../../docs/ft/daemon/opencode-cli-session.md) |
| `specs/muse.yaml` | Muse Code CLI: `muse` then `--continue` on a resume, else `[--model {model}] [{prompt}]`; the no-JIT jail policy; `route` with `key_env: META_API_KEY`, `required_in_jail: true`; `placements: [host, jail]` — see [Muse CLI session](../../../docs/ft/daemon/muse-cli-session.md) |
| `specs/warp.yaml` | Warp CLI: `warp [--resume {resume_token}]`, no model; `resume: { adapter: warp-resume-token }`; `placements: [host]` (no jail sections) — see [Warp CLI session](../../../docs/ft/daemon/warp-cli-session.md) |
| `specs/antigravity.yaml` | Antigravity CLI (`agy`): `agy` then `--conversation {conversation_id}` (when recorded) or `--continue` on a resume, else `[--model {model}] [--prompt-interactive {prompt}]`, plus `[--mode {permission_mode}]` / `[--dangerously-skip-permissions]`; `mcp: { kind: overlay-dir, dir_template: ".tddy/agy/{session_id}", mcp_relpath: ".agents/mcp_config.json", add_dir_flag: --add-dir, format: antigravity-mcp-json }`; `instructions: { files: [GEMINI.md, AGENTS.md], overlay_file: { dir_template: ".tddy/agy/{session_id}", file_relpath: AGENTS.md, add_dir_flag: --add-dir } }`; `hooks: { adapter: antigravity-hooks-json }`; `conversation: { kind: hook_reported, hook: SessionStart, id_field: conversationId }`; `tool_allow` / `tool_deny`: `settings_permissions: { flag: --settings, filename: agy-settings.json }`; `capabilities: [hooks, managed_workflow, project_home_main, operator_notify]`; `model_report: [{ kind: hook_field, field: modelName, events: [SessionStart] }]`; `activity: { messages: hooks, tool_calls: hooks, hook_messages: [{ event: SessionStart, field: lastUserInput, role: user }] }`; `home_dirs: [".gemini"]`; `permission_modes: [auto, accept-edits, plan]`; `effort: { levels: [none, low, medium, high, xhigh, max], flag: --effort }`; `turn_input: { kind: terminal_paste, submit_key: Enter }`; `placements: [host]` |
| `registry.rs` (`#agent-tools 12/19`) | `CodingAgentRegistry`, the one enumeration of the agents a host offers: `load(fs, overrides_dir)` (`load_agent_registry`, then `from_tools`), `from_tools(ToolRegistry)` (every tool with a `coding_agent` extension, through `coding_agent_spec_of`; any invalid one refuses the registry), `builtin()`, `empty()`, `tools()`, `all()` (ordered by id), `get(id)`, and the declared session types: `session_type(st)` (its `DeclaredSessionType`), `session_types()` (ordered by session type; `workspace` is not among them), `session_type_of(agent_id)`, `sole_session_type_launching(kind)` (`None` when no type or several declare that launch), `offered_session_types()` and `undeclared_session_type_message(st)` (the refusal naming the value and every offered type, `workspace` last), and `for_session_type(st)` (the coding agent whose tool file declares `st` with the `agent_cli` launch; `None` for `tool`, `workspace`, a bare id and an undeclared value). `RegistryError::{Tools, Spec, AgentEnvBase, SessionType, DuplicateSessionType}` |
| `api/agent_files.rs`, `agent_files.rs` (`#flat-t4` 54e) | `AgentFiles`, the port a run reads its tool files through: `builtin()`, `load(fs, tools_dir)`, `headless(..) -> HeadlessLaunch`, `acp(..) -> AcpLaunch`; `DeclaredAgents: CodingAgents` adds `summary_of` and `tddy_coder_session_type`. `SpecAgentFiles::new(stream_adapters, launch_adapters)` implements it; `tddy-coder-cli` builds it. Whether the build has the hooks adapter an `AcpLaunch` names is the caller's check |
| `api/capability.rs` (`#agent-tools 12/19`) | `Capability::{Hooks, ManagedWorkflow, AskUserQuestion, SplitHost, ProjectHomeMain, RequiresModel, BranchNameRequired, KeepWorktreeOnDelete, OperatorNotify}` (closed, snake_case in YAML, `ALL`, `as_str`). `CodingAgentSection.capabilities: BTreeSet<Capability>`; `CodingAgentSpec::{capabilities, has}`. An unknown word is refused at load, naming the file and the word. `managed_workflow` admits a managed-codebase start of the agent's CLI session (`tddy_agent_launch::start_request_checks::refuse_an_unsupported_cli_session_start`). Built-ins: `claude` declares hooks, managed_workflow, ask_user_question, split_host, project_home_main, requires_model, branch_name_required and operator_notify; `cursor` hooks, managed_workflow, requires_model, keep_worktree_on_delete and operator_notify; `antigravity` hooks, managed_workflow and operator_notify; `muse` hooks; every other agent none |
| `api/conversation.rs` (`#agent-tools 14/19`) | `coding_agent.conversation`: `ConversationSlot`, serde-tagged `{ kind: daemon_session_id \| minted \| worktree \| resume_token \| hook_reported }`. `daemon_session_id` binds the daemon's session id as `session_id` (claude: `--session-id` on a start, `--resume` on a resume); `minted { adapter, mint_deadline_secs }` runs a `tddy_agent_backend::adapters::LaunchAdapters` conversation-id adapter (`cursor-create-chat`) before the first start, records the id on `.session.yaml` `cursor_chat_id` and binds it as `chat_id` on every launch; `mint_deadline()` is `mint_deadline_secs` or `DEFAULT_CONVERSATION_MINT_DEADLINE_SECS` (30); `hook_reported { hook, id_field }` records the conversation id reported by `hook` in top-level field `id_field` into `.session.yaml` `agent_conversations` and binds it as `conversation_id` on resume (`antigravity`: `SessionStart` / `conversationId`, falling back to `--continue` before an id is recorded); `worktree` binds nothing (`--continue`); `resume_token` binds the token `coding_agent.resume.adapter` read. `CodingAgentSpec::conversation()` derives `resume_token` (with a `resume` slot) or `worktree` when absent, so opencode, muse and warp declare none. `spec.rs`'s `validate_conversation_slot` refuses an unknown `minted` adapter, `resume_token` without a `resume` slot, a `hook_reported` hook absent from the hooks adapter's `installed_events()`, or a blank `id_field`, naming the file. Built-ins: `claude` `daemon_session_id` with a rotation, `cursor` `minted` by `cursor-create-chat`, `antigravity` `hook_reported` on `SessionStart`. `daemon_session_id` may declare `rotation: { ends, begins }` (`RotationSlot`, `#orchestrators` 6/11), each a `RotationHook { hook, when: { field: value }, id_field }`; claude's is `SessionEnd {reason: clear}` then `SessionStart {source: clear}`, both `id_field: session_id`. `RotationSlot::step(state, current, event, fields)` is the pure state machine: an `ends` naming the current conversation → `Arm`; a `begins` while armed → `RotateTo(id)`; while armed, another conversation's `ends` or a non-matching report of the `begins` event → `Disarm`; anything else `Unchanged`. Both hooks must be in the hooks adapter's `installed_events()` (claude `CLAUDE_INSTALLED_EVENTS`, muse `MUSE_INSTALLED_EVENTS`, cursor `CURSOR_HOOK_EVENTS`, antigravity `ANTIGRAVITY_HOOK_EVENTS`) or the spec is refused at load |
| `route.rs` (`#agent-tools 12/19`, 13/19) | a re-export of `tddy_agent_backend::provider_route::{ProviderKind, RouteShape, RouteSupport, RoutedAgent}`: the types live beside the route bodies, since this crate depends on that one. `ProviderKind::{Anthropic, OpenaiResponses, OpenaiChat, Meta}`, `RouteShape::{Env (default), TomlArgs, JsonConfigFile, InlineConfig}` (YAML `env`/`toml_args`/`json_config_file`/`inline_config`, named after the body format; a removed `args` or `config_file` is refused at load naming its replacement), `RouteSupport { providers, shape }` (`is_routable`). Read from `coding_agent.route.{providers, shape}` (`RouteSlot`) by `CodingAgentSpec::route_support()`; no `route` section is not routable. Built-ins: `claude` and `claude-acp` `[anthropic]`/env, `codex` and `codex-acp` `[openai_responses]`/toml_args with `key_env: CODEX_PROVIDER_KEY`, `opencode` `[openai_responses, openai_chat]`/inline_config with `config_env: OPENCODE_CONFIG_CONTENT` and `key_env: OPENCODE_PROVIDER_KEY`, `muse` `[meta]`/env with `key_env: META_API_KEY`. No route `key_env` is a `TDDY_*` name. The route body is chosen by the spec's (shape, provider served) — see `tddy-agent-backend` [Provider routes](../../tddy-agent-backend/docs/architecture.md#provider-routes-provider_route). `tests/route_body_drift_acceptance.rs` pins each built-in's providers against `bodies_accept(shape)`, every built-in's `product`, and that no built-in route hands the agent a `TDDY_*` variable |
| `spec.rs` product and `spec/route_slot.rs` `routed_agent` (`#agent-tools 13/19`) | `coding_agent.product: Option<String>`, the operator-facing name a route refusal leads with (`Claude Code`, `Codex`, `Muse Code`), declared by every built-in; `CodingAgentSpec::product()` answers the id when absent. `routed_agent(&CodingAgentSpec) -> RoutedAgent { id, product, support, key_env }` is what a route body knows of the agent |
| `spec.rs` answer wait (`#agent-tools 12/19`) | `coding_agent.answer_wait_secs: Option<u64>`, read by `CodingAgentSpec::answer_wait_secs()` (`DEFAULT_ANSWER_WAIT_SECS` = 120 when absent): how long an orchestrated session's permission hook waits for its orchestrator's answer. Since `#agent-tools 19/19` it is the only source: the launch writes it into the hooks file (`timeout = wait + 10`) and records it beside the session, and `AwaitQuestionAnswer` holds for the recorded value |
| `lib.rs` fields (`#agent-tools 8/12`) | on `CodingAgentSection`: `route: Option<RouteSlot { required_in_jail, config_env, key_env, files_dir }>`, `models.{list_command, adapter}`, `resume: Option<ResumeSlot { adapter }>`, `placements: Vec<Placement>` (`Placement::anywhere()` by default; `CodingAgentSpec::require_placement`); `McpSlot::Unsupported`; the `unsupported` hooks adapter (`UnsupportedHooks`, `SlotError::HooksUnsupported`); a CLI session type resolves to its spec through `CodingAgentRegistry::for_session_type` (its declaration, not its spelling) |

## The only home of agent metadata (the sweep, `#agent-tools` 20/28)

Since the sweep (PR #828), a spec is the **only** place an agent's metadata lives. The legacy
Rust descriptor table (`CliHarness`, `claude_argv`, the curated-model and context-glob tables,
the bespoke ACP backends) is deleted; nothing in production names an agent's binary, argv,
models or capabilities outside `specs/*.yaml`. Protocol adapters (stream parsers, hook-file
writers) stay as Rust, selected by the name a spec gives them; they own no metadata.

| Metadata | Spec home |
|---|---|
| session type, label/product | `extensions.session` (`session_type`, `launch`, `label`), `coding_agent.product` |
| binary, env override, route config env | tool `binary`, `coding_agent.route.config_env` |
| CLI argv (PTY + headless) | `run.argv`, `coding_agent.headless.argv` |
| models (curated / listed) | `coding_agent.models` (`CuratedModel`: a bare id, or `{ id, label }`) |
| context globs, instructions files | `coding_agent.context_globs`, `instructions.files` |
| requires-model, placements, capabilities | `coding_agent.capabilities`, `placements` |
| permission modes, usage source | `coding_agent.permission_modes`, `coding_agent.usage` (see [§ Usage binding](#usage-binding-coding_agentusage)) |

The argv templates double as the CLI-arg schema: `CodingAgentSpec::argv_params()` is the set of
params a spec's `run.argv` binds, `binds_argv_param(param)` answers for one, `render_run_argv`
renders a launch from bound values, and `model_listing_argv` / `curated_models()` answer the
model catalogue. `CodingAgentRegistry::builtin_cached()` is the process-wide builtin view for
consumers that held only the old static table.

**No package depends on this crate to learn about an agent.** Specs are injected as plain data
by binary and composition-root modules — `AgentChoice` into `tddy-tool-engine`, a
`default_models` map into `tddy-presenter`, `[AgentModels]` into `tddy-tools`, guidance files
and globs as values into sandbox and session code. The only crate that depends on this one for
agent metadata is `tddy-tools-cli`, a binary crate.

The web bundle reads the same metadata off the wire, never from a table of its own: the serving
daemon's `GET /api/config` (`ClientConfig.allowed_agents`) for its own selection, and
`CatalogService.ListAgents` per target host. `AgentInfo` carries the spec-derived fields
(`session_type`, `capabilities`, `run_params`, `permission_modes`, `default_model`,
`placements`) beside `id` and `label`.

## Session types

Session types come only from declarations
([product contract](../../../docs/ft/daemon/session-agent-roster.md#session-types-are-declared)). A
tool file declares the one it runs as in `extensions.session`:

```yaml
extensions:
  session: { session_type: claude-cli, launch: agent_cli, label: Claude Code }
```

- **The built-ins.** Every PTY coding agent declares one: `claude-cli`, `codex-cli`, `cursor-cli`,
  `muse-cli`, `opencode-cli`, `oz-cli`, `warp-cli`. The ACP-only specs (`claude-acp`, `codex-acp`)
  declare none. `tool` is declared by `session-tools/tddy-coder.yaml`, embedded through
  `builtin_session_tools()`, kept apart from `builtin_specs()` because it is no coding agent.
- **Launch kinds** are a closed set implemented in the launcher, `LaunchKind`: `agent_cli` (the
  spec-driven PTY launch of the declaring coding agent) and `tddy_coder` (the start's `tool_path`,
  spawned as a tool session). An unknown word is refused at load. The launcher dispatches on the
  launch kind, never on the session type's spelling.
- **`workspace`** — a session with no agent of its own — is the one session type nothing declares:
  `NO_AGENT_SESSION_TYPE`, checked through `is_no_agent_session_type`, lives in `tddy-workflow` and is
  re-exported here.

Refused at load, naming the tool file:

| Refusal | Where |
|---|---|
| A section that does not deserialize, an empty or whitespace-padded `session_type`, an empty `label`, an unknown `launch` | `parse_session_section` (`SessionExtension::validate`, and `from_tools` → `RegistryError::SessionType`) |
| A tool file declaring `workspace` | `parse_session_section` |
| `launch: agent_cli` on a tool that is not a coding agent with a `pty` run transport | `from_tools` → `RegistryError::SessionType` |
| Two tool files declaring one session type, naming both | `from_tools` → `RegistryError::DuplicateSessionType` |
| An override in `<tddyhome>/tools/` of a built-in that declares a session type, when the override declares none — quoting the built-in's `{ session_type, launch, label }` | `load_agent_registry` → `ToolError::ExtensionRejected` |

Nothing is inherited from an overridden built-in: an override that keeps the session type declares it
again. A tool file that overrides no built-in may declare none, and then offers no session type.

## Which transport a workflow turn takes

`tddy-coder --agent <id>` builds a workflow backend for any agent in the registry
(`tddy_coder::spec_backend_build::build_spec_backend`, `#agent-tools 16/19`). The spec's sections
decide how it takes a turn (`tddy_agent_backend::SpecTransport::chosen`):

| The spec declares | Nothing asked | ACP asked | Headless asked |
|---|---|---|---|
| `coding_agent.headless` and `coding_agent.acp` | **headless** | ACP | headless |
| only `coding_agent.headless` | headless | refused (`TransportNotDeclared`) | headless |
| only `coding_agent.acp` | ACP | ACP | refused (`TransportNotDeclared`) |
| neither (a PTY-only agent: `muse`, `warp`) | refused (`NoTurnTransport`) | refused | refused |

**Headless wins over ACP** when a spec declares both, unless the session or the request asks for
ACP (`SpecBackendRequest.transport`). Every refusal names the agent. No agent ever falls back to
another, and an id no agent answers to is refused listing the ids that can run a turn
(`agent_registry_cli::backend_agent_ids`). A YAML-only ACP agent runs through the generic
`SpecAcpBackend`: its rendered `acp.command`, the hooks adapter it names and that adapter's deps.

## The headless protocol

A workflow turn of a headless agent (`tddy_agent_backend::SpecHeadlessBackend`) differs between
agents only by these `coding_agent.headless` fields, each named for what it does. An unknown word in
any of them is refused at load, naming the file and the word.

| Field | Values | Absent |
|---|---|---|
| `system_prompt` | `flag` — a file, through the `append_system_prompt` slot; `prepend` — in front of the prompt, after a blank line | `prepend` |
| `goal_params` | maps of template param to value: `always`, `plan_mode` (a goal in the agent's plan mode), `read_only_plan` (also read-only), `accept_edits` (a goal that accepts edits), bound in that order, a later one overriding a name; a param named `permission_mode` fills `{permission_mode}` | none |
| `approval_tool` | bind `mcp__tddy-tools__approval_prompt` as the permission-prompt tool when the tool server is registered | `false` |
| `workflow_mcp` | register the agent's tool server (its `tddy-tools` dep with `--mcp`) | `false` |
| `route_model` | `{ kind: kept }`, `{ kind: replaced }` (a routed turn names no model; the route's argv does), `{ kind: replaced_if_route_has, flag: <flag> }` | `kept` |
| `fresh_session` | `caller` — the caller's id is passed as `session_id`; `agent` — the agent mints one, read off its stream | `agent` |
| `scratch` | where the turn's registration files go: `session_dir` or `workdir` | `session_dir` |
| `usage_events` | `[{ field, equals }]` — the stdout events carrying usage; each event satisfying every predicate is appended verbatim to `<session_dir>/usage/<conversation_id>.jsonl` for the `usage:` binding (`#usage-binding 3/5`) | none tapped |

`headless.env` values may name `{session_dir}` (the request's session directory; a turn without one
is refused) and `{self_exe}` (the running executable). The backend never inherits an environment: the child starts from the computed agent env
([The agent environment](#the-agent-environment)), and these values are added to it. A YAML file under `<tddyhome>/tools` that declares a
`coding_agent.headless` section naming a registered adapter runs a workflow turn with no Rust change.

## The agent environment

A host agent child starts from an environment computed in one place, never inherited. It is the base
set's variables of the parent process, then the variables the spec's `pass_env` names, then what the
launch sets on purpose.

- **`coding_agent.pass_env`**: a list of variable names or `PREFIX_*` patterns. An entry that admits
  a `TDDY_*` variable is a load error naming the spec. The built-in specs declare their provider
  keys: claude and claude-acp `ANTHROPIC_API_KEY`, codex and codex-acp `OPENAI_API_KEY`, cursor
  `CURSOR_API_KEY`, opencode both; muse, warp and oz declare none.
- **The base set** is YAML: the built-in `specs/agent-env.yaml` (`PATH`, `HOME`, `USER`, `LOGNAME`,
  `SHELL`, `TERM`, `LANG`, `LC_*`, `TMPDIR`, `TZ`, `SSH_AUTH_SOCK`, `HTTP(S)_PROXY` / `NO_PROXY` in
  both cases, `XDG_*`). `<tddyhome>/tools/agent-env/base.yaml` replaces it whole; it sits in a
  subdirectory because every `*.yaml` directly in `tools/` is a tool file. `schema_version` must be
  `1` (any other is a load error naming the file: `schema_version N is not one this build reads
  (1)`), and a `TDDY_*` entry is a load error naming the file.
- **`AgentEnvBase`**: `builtin()`, `load(path)`, `parse(text)` and
  `agent_env(spec, parent, launch) -> Vec<(OsString, OsString)>`, over
  `tddy_agent_backend_spawn_env::agent_env::agent_child_env`, which takes the base set as data.
  `CodingAgentRegistry::agent_env_base()` returns the one the registry loaded (the override, else the
  built-in). A launch-set `TDDY_*` variable passes (today only Codex's `TDDY_CODEX_OAUTH_OUT`); an
  inherited one never does.

## Rules

- **Nothing is written here.** The renderers return bytes and argv. The host launcher
  (`tddy_agent_launch::spec_launch::launch_host_pty`) writes `RenderedSlots::files` before it spawns;
  the jail launcher (`tddy_agent_launch::jail_launch`) renders the slots for jail paths and hands the
  files to the runner in its exec plan, which writes them inside the jail.
  Only `instructions` reads the disk.
- **`argv_extra` is ordered** as the append-system-prompt flag, the allow flags, the deny flags,
  the permission-prompt flag, then the MCP flags. The template splices it before the positional
  prompt. The MCP `strict_flag` keeps the variadic `--mcp-config` from swallowing that prompt.
- **An `unsupported` slot with values is refused** (`SlotUnsupported`), never dropped. With nothing to
  pass, it renders nothing.
- **The hook protocol is not declarable.** A spec names an adapter, and the adapter is Rust.

Tests: `tests/antigravity_managed_overlay_acceptance.rs` (`antigravity.yaml`'s overlay MCP, `AGENTS.md`, and hooks with one deduplicated `--add-dir`), `tests/cursor_spec_acceptance.rs` (`cursor.yaml`'s section, and the registry holding `cursor` beside `claude`); `tests/spec_load_acceptance.rs` (the built-in spec, an unknown slot kind, an unknown extension owner, an unregistered headless adapter, and their positive controls); `tests/headless_render_golden.rs` (the built-in headless section renders Claude's argv byte for byte); `tests/headless_protocol_spec_unit.rs` (each built-in's protocol, the defaults, Cursor's model listing through its spec-resolved binary, an unknown `system_prompt`, `route_model`, `fresh_session`, `scratch` or `goal_params` word refused at load). Unit tests cover `slots::tests`, `slots::mcp::tests`, `slots::hooks::tests`, `slots::cursor::tests` and `spec::tool_slot_tests`. `tests/agent_registry_unit.rs` covers the registry (every built-in by id, `for_session_type`, the built-ins' capabilities, `has`, an unknown capability refused, `route_support` with and without a `route` section, every built-in session type with its launch and tool, a duplicate session type, a declared `workspace`, the undeclared-type message, an override dropping its built-in's session section, and a new agent declaring none); `session::tests` covers the section's parsing. `tests/cli_spec_features_unit.rs` covers `managed_workflow` and the conversation slot (each kind, the derived default, the mint deadline, an unknown adapter and a `resume_token` without `resume` refused at load).

## Usage binding (`coding_agent.usage`)

`CodingAgentSection.usage: Option<tddy_usage::UsageSection>` says where the agent's token usage
lives and how to read it. The types and their evaluation are `tddy-usage`'s; this crate parses the
section and, in `parse_section`, calls `tddy_usage::validate_usage_section` so a bad binding is
refused at load with the spec file named (messages prefixed `usage:`). `transcript_usage` is gone:
`deny_unknown_fields` refuses an override that still carries it.

| Field | Meaning |
|---|---|
| `sources[]` | one or more sources; each is `format`-tagged (`jsonl` or `sqlite`). Empty is refused |
| `main.path` | template over `{agent_home}`, `{session_dir}`, `{conversation_id}`, `{worktree}`; every match merges into the main row. Required |
| `identity` | `{ id, parent }` field paths read from a file's leading lines — the file names its own conversation and its parent (needs `main.match` or `children_by` to matter; refused beside `children`) |
| `main.match` | `{ field, equals }` — pick the newest parentless file whose header `field` equals the rendered template, instead of merging every match; needs `identity` |
| `children_by` | `parent_field` — children are the files whose `identity.parent` is a conversation's id, recursively; needs `identity` |
| `children.path` / `children.id` | templates over a conversation file's `{dir}` and `{stem}`; applied recursively |
| `children.name` | `{ sidecar, field, default }` — the child's name from a sidecar JSON field |
| `record.where[]` | `{ field, equals }` predicates a line must all satisfy |
| `record.dedupe_by` | field path; the last line per key wins |
| `record.aggregate` | `sum` (the default), or `last` — each counter and the cost from the last record that has it, for cumulative sources |
| `record.model` / `record.cost` | field paths; the last model seen on **any** line (the `where` filter does not hide it), the cost aggregated like the counters |
| `record.tokens` | `input`, `cache_read`, `cache_write`, `output`, `reasoning` — each a field path or a counter expression (`a - b`, `a + b`); disjoint counters |

A `sqlite` source (`format: sqlite`) replaces the `jsonl` fields with:

| Field | Meaning |
|---|---|
| `path` | template over the main variables; the database file. Required |
| `table` / `id` | the conversation table and its id column. Required |
| `parent` | the column holding a row's parent id; children are rows naming a conversation as parent, recursively |
| `root` | `{ column, equals, newest_by }` — the main conversation is the newest (by `newest_by`) parentless row whose `column` equals the rendered template |
| `tokens` | `input`, `cache_read`, `cache_write`, `output`, `reasoning` — each a column or an expression over columns (`a - b`) |
| `cost` / `model` / `name` | columns; `name` labels a child (default its id) |

Every table and column name must be a plain identifier, and `path` and `root.equals` bind only the main
variables; a violation is refused at load. A `sqlite` source and a `jsonl` source obey the same
one-owner-per-counter rule.

An unknown template variable, an empty field path or segment, a malformed counter expression, an unknown `format`, a missing
`main`, `children_by` or `main.match` without an `identity`, an `identity` beside `children`, and two sources mapping the same counter (or both `cost`) are refused.

**Tapped events.** `headless.usage_events` (above) and `acp.usage_events` (`AcpSection`, the same
`FieldEq` list, matched against each serialised ACP `session/update`) name the protocol events the
driver writes to `<session_dir>/usage/<conversation_id>.jsonl`; a binding reads that file with
`{session_dir}/usage/{conversation_id}.jsonl`. Empty taps nothing. `claude.yaml` taps
`[{ field: type, equals: result }]` and binds its `total_cost_usd` as a second, cost-only source. `specs/claude.yaml` and `specs/claude-acp.yaml` carry the Claude transcript
binding, and `specs/codex.yaml` and `specs/codex-acp.yaml` the Codex rollout binding
(`{agent_home}/.codex/sessions/*/*/*/rollout-*.jsonl`, rooted by `payload.cwd == {worktree}`, spawned
threads nested by `payload.parent_thread_id`), and `specs/opencode.yaml` the OpenCode `sqlite` binding
(`{agent_home}/.local/share/opencode/opencode.db`, `session_v2`, rooted by `directory == {worktree}`,
spawned sessions nested by `parent_id`); no other built-in declares one yet.

## Effort (`coding_agent.effort`)

`CodingAgentSection.effort: Option<EffortSlot>` (`spec/effort_slot.rs`, read through
`CodingAgentSpec::effort()`) declares the reasoning effort levels a session of the agent can be
started at and how a launch carries the chosen one. The levels are the agent's own words; nothing
else in the workspace names them.

```yaml
effort: { levels: [low, medium, high, xhigh, max], flag: --effort }   # claude.yaml
effort: { levels: [low, high], default: low, env: AGENT_EFFORT }
```

| Field | Meaning |
|---|---|
| `levels` | every level, in picker order. Empty, blank or repeated levels are refused at load |
| `default` | the level a picker preselects; must be one of `levels`. Absent leaves the agent's own default (an empty effort) |
| `flag` / `env` | the carry, exactly one: `EffortCarry::Flag` appends `<flag> <level>` to the slot flags, `EffortCarry::Env` sets the variable to the level. Both or neither is refused as the slot is read |

`parse_section` calls `validate_effort_slot`, so a bad slot fails the load naming the file (messages
prefixed `effort:`). An agent without the slot takes no effort: a start naming one is refused
(`tddy-agent-launch`'s `refuse_an_effort_the_agent_cannot_take`). An `env` carry must not be named
`TDDY_*`: a jail's exec plan drops those from the agent's environment.

## Turn input (`coding_agent.turn_input`)

`CodingAgentSection.turn_input: Option<TurnInputSlot>` (`spec/turn_input_slot.rs`, read through
`CodingAgentSpec::turn_input`) says how a new turn reaches a running session of the agent, for the
daemon's `SendSessionMessage` and `ResumeSession`'s first message:

```yaml
turn_input: { kind: terminal_paste, submit_key: Enter }   # paste into the main terminal, then press submit_key
turn_input: { kind: acp_prompt }                          # a prompt over the session's ACP connection
```

The slot is serde-tagged with `deny_unknown_fields`, so an unknown `kind` or field is refused at
load naming it; `parse_section` also calls `validate_turn_input_slot`, refusing a `submit_key` that
is not a key name (messages prefixed `turn_input:`). An agent without the slot takes no message.
`specs/claude.yaml`, `specs/cursor.yaml` and `specs/muse.yaml` declare `terminal_paste` with `Enter`
(Cursor and Muse since `#orchestra` 7/9). Cursor's paste followed by Enter submits once the paste
has echoed — `tddy-tool-engine`'s `type_into` presses the submit key only then — observed live
against Cursor Agent 2026.11.22; Muse's paste behaviour is not yet observed live —
`docs/dev/todo/2026-11-21-cursor-muse-terminal-paste-unverified.md`. No other built-in declares one.

**Key names** live in `files/src/terminal_keys.rs` — `named_key_bytes(name)` and `is_key_name(name)`, the one
table (`Enter`, `Escape`, `Tab`, `BTab`, `Backspace`, `Delete`, arrows, `Home`, `End`, `PageUp`,
`PageDown`, `Space`, `C-a` … `C-z`, `F1` … `F12`, case-sensitive) that both this load check and
`tddy-tool-engine::terminal_keys::encode_keys` (`SendSessionKeys`) read.

Tests: `tests/spec_turn_input_acceptance.rs` (claude's slot, an unknown kind, a submit key that is
not a key name), `tests/spec_turn_input_delivery_acceptance.rs` (Cursor's and Muse's slots).

## Model report (`coding_agent.model_report`)

`CodingAgentSection.model_report: Vec<ModelReportSource>` (`spec/model_report_slot.rs`, read through
`CodingAgentSpec::model_report()`) says where a running session of the agent reports the model it is
currently on, so the session's record — and every resume, which relaunches with `.session.yaml` `model` —
follows a model its operator picked inside the agent (`/model`). Dropping `--model` on resume is no
substitute: both Cursor's and Claude Code's `/model` rewrite a *global* default, not the session's.

```yaml
# cursor.yaml — the main conversation's own events, never a (subagent's) tool call
model_report:
  - { kind: hook_field, field: model, events: [sessionStart, beforeSubmitPrompt, stop] }
# claude.yaml
model_report:
  - { kind: hook_field, field: model, events: [SessionStart] }
  - { kind: usage, events: [Stop], ignore: ["<synthetic>"] }
```

| Kind | Yields |
|---|---|
| `hook_field` | the top-level string `field` of the hook event (`ReportSessionStatus.hook_fields`) |
| `usage` | the model the agent's `usage` binding reads last off the session's current main conversation — the last of `.session.yaml` `agent_conversations`, else the usage context's — evaluated by `tddy-usage` with **no fallback model**, so a transcript that names none yields none rather than the start's model undoing a later report |

Both kinds take `events` (the hook events the source is read on; empty for every event,
`ModelReportSource::applies_to`) and `ignore` (values that are not a model to relaunch on). A value is
a model when it is non-blank after trimming and not in `ignore` (`ModelReportSource::accepts`). The
sources are tried in order on every hook report; the first that applies to the report's event and
yields a model wins. The enum is serde-tagged by `kind` with `deny_unknown_fields`, so an unknown kind
or field is refused at load; `parse_section` also calls `validate_model_report`, refusing a
`hook_field` source with a blank `field` and a `usage` source on an agent that declares no
`coding_agent.usage` binding (messages prefixed `model_report:`). An agent without the slot reports
nothing, and its record keeps the start's model.

The built-ins:

- **cursor** reads `model` off `sessionStart`, `beforeSubmitPrompt` and `stop` — every Cursor hook
  event carries the session's current model (`glm-5p3-flash-high` after picking GLM 5.3 Flash; `auto`
  reports itself as `auto-smart`, which is recorded as reported), and `agent --model` takes it. The
  event list keeps a subagent's tool call on another model from re-pointing the session.
- **antigravity** reads `modelName` off `SessionStart` (`hook_field`).
- **claude** reads `model` off `SessionStart`, the only hook that names it, and after each turn
  (`Stop`) the transcript's last assistant message's model through its `usage` binding; `<synthetic>`
  marks a message Claude Code wrote itself. A Claude alias is recorded as the id it resolved to
  (`opus` → `claude-opus-5-5`), which pins the resume to that id. A `usage` source reads the
  transcript on the daemon's host, so a Claude session on a remote target — whose transcript lives
  there — records the `SessionStart` model only.

The daemon side is `tddy-session-activity`'s `follow_reported_model`
([activity-service.md § Following the reported model](../../tddy-session-activity/docs/activity-service.md#following-the-reported-model)).

Tests: `tests/spec_model_report.rs` (both built-ins' declarations, `events` and an empty list,
a blank or ignored value, and the two load-time refusals).

## Activity (`coding_agent.activity`)

`CodingAgentSection.activity: ActivitySlot` (`spec/activity_slot.rs`, read through
`CodingAgentSpec::activity()`) says where a session's activity is read from — what was said
(`messages`) and the tool calls (`tool_calls`), each `hooks | transcript | both` (`hooks` when absent)
— and how the agent's own transcript file maps to activity. Its shape is the spec's alone: one generic
mapper (`TranscriptSource::map_line`) reads the declared rules, reusing the usage binding's
`FieldPath` and `where` predicates (`tddy_usage::FieldEq::holds_for`).

```yaml
# cursor.yaml — words from the transcript, tool calls (with ids, status, results) from the hooks
activity:
  messages: transcript
  tool_calls: hooks
  transcript:
    path: "{agent_home}/.cursor/projects/{worktree_slug}/agent-transcripts/{conversation_id}/{conversation_id}.jsonl"
    lines:
      - where: [{ field: role, equals: user }]
        parts: message.content
        emit:
          - { kind: user_message, where: [{ field: type, equals: text }], text: text, unwrap_tag: user_query }
      - where: [{ field: role, equals: assistant }]
        parts: message.content
        emit:
          - { kind: agent_message, where: [{ field: type, equals: text }], text: text }
          - { kind: tool_use, where: [{ field: type, equals: tool_use }], name: name, input: input }
      - where: [{ field: type, equals: turn_ended }]
        emit: [{ kind: turn_end }]
# claude.yaml, muse.yaml, antigravity.yaml — the hook events that carry what was said
activity:
  messages: hooks
  tool_calls: hooks
  hook_messages:
    - { event: UserPromptSubmit, field: prompt, role: user }
    - { event: Stop, field: last_assistant_message, role: agent }
# antigravity.yaml
activity:
  messages: hooks
  tool_calls: hooks
  hook_messages:
    - { event: SessionStart, field: lastUserInput, role: user }
```

| Field | Meaning |
|---|---|
| `hook_messages` | `{ event, field, role: user \| agent }`: the top-level string `field` of hook `event` is a message (`ActivitySlot::spoken_in_hook`), read when `messages` reads hooks |
| `transcript.path` | a path template over `agent_home`, `conversation_id`, `worktree`, `worktree_slug` (`TRANSCRIPT_PATH_VARIABLES`), rendered with the **agent's machine's** values — on a target, the target's home and worktree. `worktree_slug` is the worktree path with every run of non-alphanumerics made one `-` (`worktree_slug`), Cursor's project directory naming |
| `transcript.lines` | rules tried in order; the first whose `where` holds for a line maps it, and a line no rule maps says nothing |
| `parts` | an array of the line whose elements are each matched against `emit`; absent to match the line itself |
| `emit` | the entry a line or part makes, the first whose `where` holds: `kind` ∈ `user_message`, `agent_message` (need `text`), `tool_use` (needs `name`; `input`, `id` optional), `turn_end` |
| `unwrap_tag` | keep only the trimmed inside of `<tag>…</tag>` when the text holds one |

`parse_section` calls `validate_activity_slot` (messages prefixed `activity:`): a source reading a
transcript the slot does not declare, a hook message with no event or field, a path naming another
variable, and an emit missing the value its kind needs are refused at load; unknown fields and kinds
are refused by serde. An agent with no `activity` section reads every tool call from its hooks and
**nothing said** — an operator override of `claude.yaml` keeps its messages only by carrying the
section.

The daemon side: the follower in `tddy-agent-launch` (`transcript_follower`) and the recording in
`tddy-session-activity` (`record_transcript_line`) —
[Cursor CLI session § Activity from the transcript](../../../docs/ft/daemon/cursor-cli-session.md#activity-from-the-transcript),
[agent-activity.md § Activity from an agent's transcript](../../tddy-session-activity/docs/agent-activity.md#activity-from-an-agents-transcript).

Tests: `tests/spec_activity_acceptance.rs` (the built-ins' declarations, the real Cursor probe
transcript mapped in order, the slug, a target-home path, three load-time refusals).

## Home directories (`coding_agent.home_dirs`)

`CodingAgentSection.home_dirs: Vec<String>` (read through `CodingAgentSpec::home_dirs`) names the
directories under the agent's home that hold its settings and chat files, each relative to that home:

```yaml
home_dirs: [".claude"]
```

An orchestrator's read reach includes each entry under the OS user's home and under the agent's
persistent tddy home ([project concept § Read reach](../../../docs/ft/daemon/project-concept.md#read-reach)).
`parse_section` calls `validate_home_dirs`, refusing at load (messages prefixed `home_dirs:`) an
empty entry, an absolute one, and one that climbs out of the home with `..` — any of those would put a
directory outside the home into reach. Every shipped spec declares one: antigravity `.gemini`, claude `.claude`, codex
`.codex`, cursor `.cursor`, muse `.muse`, opencode `.local/share/opencode`.

Tests: `tests/spec_home_dirs_acceptance.rs`.

## Peer name (`coding_agent.peer_name`)

`CodingAgentSection.peer_name: Option<PeerNameSlot>` (read through `CodingAgentSpec::peer_name`)
declares that the agent has **native peer messaging** — sessions of it on one host message each
other by name — and the flag a session's name is passed with:

```yaml
peer_name: { flag: --name }   # claude.yaml: `claude --name <name>` (Claude Code 2.1.323)
```

`PeerNameSlot` denies unknown fields. The name itself is not the spec's: `tddy-agent-launch`'s
`back_channel::native_peer_name_of` derives it from the session id, and launches an orchestrator, or a
child reporting to one on the same host, under it
([project concept § Reporting to the orchestrator](../../../docs/ft/daemon/project-concept.md#reporting-to-the-orchestrator)).
An agent without the slot has no native channel: its children report with `tddy-tools send`. Only
`specs/claude.yaml` declares one.

Tests: `tests/spec_peer_name_acceptance.rs`.
