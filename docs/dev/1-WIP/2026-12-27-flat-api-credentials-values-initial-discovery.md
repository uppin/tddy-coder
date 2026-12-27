# credentials-values — initial discovery (2026-12-27)

Node n3 of `#flat-api`. Exploration 1 is the whole-work discovery of the streak, copied in full.

# Exploration 1 — whole work

## Combined conclusions

- **Baseline** (master `80471b21f` + #1385): 540 allowlist rows (487 `P`, 53 `T`) into 89 deep modules; only `tddy-credentials` and `tddy-session-tool-client` have an `api/`.
- **Policy kept** (operator, via the orchestrator): a shared library is the `library` / `contract` class only. **Operator decision for `tddy-fs`:** one shared `Fs` port owned by `tddy-fs`, used by every package directly; `DiskFs` is the adapter, built only at program entry points. That port is `tddy-fs-contract` (`packages/tddy-fs/contract`, a part of `tddy-fs`, re-exported by it). It stays a contract, not an `:api`: libraries (`tddy-fs-mem`) and libraries for tests (`tddy-fs-testing`) may depend on a contract and may not depend on an interface.
- **No dead dependency.** The seven candidates a path scan found unused (P200, P226, P239, P287, P530, T39, T74) are used by generated code, by tests, or as test data.
- **A row's kind is binding.** Moving a dependency from `deps` to `dev_deps` turns a `P` edge into a `T` edge, which no row permits. A crate whose tests still build another module's implementation keeps that edge, so a node cuts only rows whose callers, tests included, need nothing but values and traits.
- **A library for tests may not depend on an `:api`** (`guard.py`): test doubles of an `:api` trait live in the crate's own in-memory adapter or in a tests-only wiring package.
- **Tranche 2 is values-first**: each node gives one crate an `:api` (or an interface crate) with its value types, errors and existing traits, and cuts the rows that need nothing more. Rows that need an injected port and moved tests go to tranche 3.
- **`tddy_rust_api`** (`bazel/rust.bzl`) is a bare `rust_library`: no build script, no protoc, no `compile_data`. Generated code therefore needs an interface crate (`tddy-service-interface`), and `include_str!` data stays in the implementation.


## Exploration: discovery-service-github-sshkey

## service: tddy_rust_api has no build script/protoc -> NEW CRATE packages/tddy-service-interface (class interface), tddy_rust_crate(build_script=True, protoc=True, build_deps codegen).
- tddy-codegen/src/generator.rs:884 TONIC_STATUS_PATH="tddy_service"; 913/915 emit use tddy_service::{to_tonic_status,to_rpc_status} -> change to new crate; tonic_status.rs moves. Affects tddy-index-daemon/build.rs:25, tddy-terminal-rpc/build.rs:18.
- build.rs + build/{core_services,unbundled_families,platform_services,descriptors}.rs + exec_tool_tonic_adapter_supplement.rs; layout crate::proto/gen/tonic_* kept. Protos stay; export filegroup. redacted Debug files move (orphan rule).
- Moves: generated code, descriptor bytes, tonic_status, service_coordinates, session_activity consts, session_agents, worktree_activity, participant_identity, TokenProvider, SessionTokenAuthenticator, json_to_proto_value, pure convert_acp fns, pure acp_replay fns, conversation_transcript_dir + CONVERSATION_ROW_*, CodexOAuthDetected::from_authorize_url, session_document_approval_to_server_message.
- Stays: service impls, Presenter conversions, agent_activity_to_proto (changeset deep), frame_for_agent_activity/tool_use_frame, transcript I/O.
- CUT 33: P2 P25 P43 P52 P63 P109 P162 P167 P173 P179 P185 P192 P200 P212 P221 P223 P226(test-only use) P232 P238 P241 P275 P330 P336 P339 P351 P356 P362 P369 P378 P389 P395 P408 P204(examples/echo_server.rs uses EchoServiceImpl -> move/delete example).
- Later: P104 daemon-auth (TokenServiceEntry port), P118 daemon-livekit, P143 daemon-rpc, P253 session-activity, P267 session-agents (TranscriptStore + AgentActivityWire ports), P302 session-lifecycle (tests). KEEP P80 coder.
- Churn ~1042 caller files name tddy_service (953 proto/gen/tonic_). Fixes todo 2026-09-10-tddy-livekit-depends-on-tddy-service; relieves service->tui todo.
## github: BLOCKERS: WorkflowError (tddy-session-store/src/error.rs, deps only tddy-workflow) -> move WorkflowError/BackendError/ParseError into tddy-workflow (contract), re-export. Session tokens (session_token_v2.rs) -> library part tddy-github/session-token (+GitHubUser).
- PR A (api+lib+error move) 11 rows: P41 P108 P180 P251(move TrunkPoller into session-activity) P263 P325 P338 P350 P393 P401(move github_pr.rs to tddy-tools) P404. PR B ports: P17 P135 P293 T48. PR C auth: P103 P79 T41.
## ssh-key: needs tddy-remote-shell:api first (KeyRefusal holds ShellAddress; KeySettler needs RemoteShell trait). login_run::target_login_run + shell_single_quote -> library. PR A 9 rows: P3 P110 P149(move SettlingGitKeyGate to tddy-daemon) P194 P239 P309 P381 P409 T6. PR B: P31 (KeySettler port; ~9 agent-launch test files). Also P346/P347 (ssh-key -> core/remote-shell) cut with library + remote-shell api.

## Exploration: discovery-task-credentials

KEY: removing a P edge while from-crate tests still build the impl => new T edge (forbidden). library_for_tests may NOT depend on an :api (guard.py) -> fakes cannot implement api ports there; tests must move to wiring_tests_only packages, use crate's own in-memory adapter, or policy change.
## credentials: api/ has only ProviderId, AccountId.
- Values to move: SecretString, SecretBytes, CredentialRecord, Tombstone, VaultEntry, FIRST_VERSION, VaultState, VaultError, UnlockKey(to_wire/from_wire; open_slot_in -> free fn in vault; duplicate/is_the_same_key_as pub), Retained, Reset, Throttled, ThrottleStopped, Clock, PENDING_LOGIN_LIFETIME, MAX_PASSPHRASE_CHARS, FREE_WRONG_PASSPHRASES. api deps serde thiserror zeroize subtle. ~400 lines.
- Confident cuts: P99 credential-sync, P224 remote-shell (SecretString), T18 host-service (SecretString).
- Need ports Vaults/OpenVault/PassphraseThrottle (+ test relocation): P129 daemon-rpc, P235 screen-sharing, P1 accounts, P178 github, P101 daemon-auth (constructs; move construction to tddy-daemon), P11 agent-launch, P287 session-lifecycle (tests only, ~9 files).
## task:
- Values: TaskId, TaskStatus(is_terminal), ChannelKind, TaskLabels, Retention, TaskFilter, TaskState, TaskRegistryEvent, log/grep types, ChildExit/ExitSender/ExitReceiver/exit_channel, CaptureChunk, ScreenSnapshot, CancellationToken, TaskBody.
- Library candidate: TerminalCapture, TextGrid, crop, highlighted_rows, styles, paging, CaptureRecording codec (~1500 lines; record_on/read_on via Fs). IdleTimeoutTracker -> small library.
- Behaviour: TaskRegistry -> Tasks port (spawn<B> -> Box<dyn TaskBody>); TaskContext/TaskHandle/TaskChannel/TaskLog stateful — DECISION needed (api or traits).
- Confident cuts: P549 spawn, P515 session-actions (values api); P457 daemon-kernel, P577 worktree-service (+ idle tracker library).
- Rest (24 rows) need the registry port + test relocation; index-daemon, sandbox-runner, code-restructuring, terminal-rpc construct registries (need wiring targets).

## Exploration: discovery-remoteshell-actions-hostservice-sessionstore

## remote-shell: api = RemoteShell trait, ExecObserver, ShellAddress, ExecRequest/Output, InteractiveCommand/Exit, FileMode, StreamedExec/Exit, ShellStdin/Output (tokio io-util), RemoteShellError, UnreachableKind, AgentForwarding, RemoteCallSink, InteractiveCall, RemoteCallId/Start/Report/Outcome, CoderCredentials (needs SecretString in credentials api), CoderWorkspaceRef, TDDY_AGENT_LINK. New library for redact.rs (command_head, scrub_credentials, tail, STDERR_TAIL_CHARS). New library_for_tests tddy-remote-shell/testing (InMemoryShell 668 lines + contract suite 201), depends on :api only.
- CONFIDENT 7: P62 cli-sessions, P176 git, P184 host-roster, P328 session-split, P347 ssh-key, T12 daemon-rpc, P191 host-service (after SecretString moves). P299 session-lifecycle +1 if 2 test files move to session-lifecycle/whole.
- Later: P21 agent-launch (ShellFactory), P368 tool-engine, P407 worktree-service, P344 spawn (ChildRunner).
## actions: api = spec.rs types (+validate), ActionError, ActionCatalog, SessionManifestFields/BuildActionFields (+into_spec), tool/ vocabulary (ToolDef::parse, ToolError, RunSection+render_argv, TemplateParams, NetworkSection/HostPattern::parse, ResolvedTool, ExtensionOwner), ToolHost port, ToolRegistry in-memory parts (judgement). testing.rs -> library_for_tests (re-implement file checks over Fs). tddy_rust_api has no compile_data -> BUILTIN_TOOLS include_str! needs macro change.
- CONFIDENT 5: T58 coding-subagent, T66 telegram-control, P502 sandbox-recipes, P460 daemon-rpc, P526 session-lifecycle. P446 coding-agent-specs +1 (loader port + YAML).
- Later: host injection P426 bsp, P441 coder, P417 agent-launch; runner (needs task api) P428 build, P464 daemon-sandbox, P537 session-store.
## session-store: api = error.rs whole (BackendError, WorkflowError, ParseError; needs tddy-workflow + thiserror), SESSIONS_SUBDIR, default_tddy_data_dir(_for), slugify_directory_name, plan_artifacts_root, ActionManifest/ActionSummary/ActionListResult/DiscoveryQuery/SessionActionsError/TestSummary. create_session_dir_*_on (output/writer.rs:95-182) move to tddy-changeset.
- CONFIDENT 7: P416 agent-backend, P546 session-worktree, P572 workflow-engine, P580 zed-extensions, P432 changeset, P490 presenter, P449 core (re-export api + changeset creators; keeps tddy_core::output::* paths). P521 session-catalog +1 with ActionDiscovery port (filled tddy-coder run.rs:1535). P514 later (SessionActionEngine port). Don't move session_actions into tddy-session-actions (forbidden edge to actions).
## host-service: NOTHING cuttable without prerequisite apis (service-interface, task api, daemon-kernel api, ssh-key/accounts api, toolcall). P116/P183/P388 after service+task apis; PeerRouter port (needs kernel types decision) for P264/P274/P326; P237, P355 (GithubAuth); last P138, P19, P295. Also over 10k-line limit -> split. => DEFER to tranche 3.

## Exploration: per-row usage scan

Regex scan of `<crate>::…` paths per row (misses glob imports, generated code and data deps):

```
P1     tddy-accounts                -> tddy-credentials           files= 14 items= 12 ['ProviderId', '{AccountId,CredentialRecord,ProviderId,SecretString,FIRST_VERSION}', '{Account
P2     tddy-accounts                -> tddy-service               files=  7 items=  8 ['proto::accounts::AccountSummary::has_secret', 'proto::accounts::AccountsServiceServer', 'pro
P3     tddy-accounts                -> tddy-ssh-key               files=  1 items=  1 ['{AskpassOutcome,Passphrase,PromptWait}']
P4     tddy-acp                     -> tddy-core                  files=  1 items=  2 ['{ActivityEntry,ActivityKind,ClarificationQuestion,ExecutionStatus,PresenterEvent,ProgressEve
P5     tddy-acp                     -> tddy-discovery             files=  1 items=  3 ['agent_def::default_max_turns', 'openai::{ChatCompletionRequest,ChatMessage,OpenAiClient,Tool
P6     tddy-agent-backend           -> tddy-toolcall              files=  1 items=  1 ['toolcall']
P7     tddy-agent-launch            -> tddy-accounts              files=  7 items= 13 ['AccountsError', 'ProviderAccount', 'VaultOperation::AgentGithub', 'default_account_for', 'lo
P8     tddy-agent-launch            -> tddy-cli-sessions          files= 48 items= 43 ['cli_session_manager::CliSessionManager', 'cli_session_manager::CliSessionManager::new', 'cli
P9     tddy-agent-launch            -> tddy-coding-agent-specs    files= 35 items= 42 ['AgentEnvBase', 'AgentEnvBase::builtin', 'Capability', 'Capability::Hooks', 'Capability::Requ
P10    tddy-agent-launch            -> tddy-core                  files=107 items=139 ['AWAIT_CLIENT_MARGIN_SECS', 'BranchWorktreeIntent', 'BranchWorktreeIntent::NewBranchFromBase'
P11    tddy-agent-launch            -> tddy-credentials           files=  6 items=  6 ['SecretString', 'SessionVaults', 'UnlockThrottle', '{AccountId,CredentialRecord,ProviderId,Se
P12    tddy-agent-launch            -> tddy-daemon-auth           files=  1 items=  2 ['SessionTokens', 'SessionTokens::renew_agent']
P13    tddy-agent-launch            -> tddy-daemon-kernel         files= 47 items= 40 ['AgentActivityHub', 'SessionUserResolver', 'agent_tool_sockets::AgentToolSockets', 'agent_too
P14    tddy-agent-launch            -> tddy-daemon-sandbox        files= 14 items= 23 ['sandbox_session::SandboxSessionManager', 'sandbox_session::SessionScopedResource', 'sandbox_
P15    tddy-agent-launch            -> tddy-discovery             files=  7 items=  4 ['agent_def::SpecializedAgentDef', 'harness_profile::HarnessProfile', 'harness_profile::{load_
P16    tddy-agent-launch            -> tddy-git                   files=  2 items=  5 ['as_user_branches::{canonicalize_dir_via_shell,detect_default_remote_name_via_shell,}', 'as_u
P17    tddy-agent-launch            -> tddy-github                files=  2 items=  3 ['SessionTokenVerifier', 'github_rest_common::GITHUB_API_BASE', 'user_api::fetch_authenticated
P18    tddy-agent-launch            -> tddy-host-roster           files=  4 items= 12 ['HostLaunchScript', 'HostLaunchScriptSet', 'LAUNCH_BIN_DIR', 'LaunchScriptStore', 'LaunchScri
P19    tddy-agent-launch            -> tddy-host-service          files= 16 items= 11 ['GithubCli', 'askpass::AskpassEndpoint', 'coder_workspaces::CoderCredentialSource', 'coder_wo
P20    tddy-agent-launch            -> tddy-projects              files=  9 items= 11 ['project_provision::ensure_project_available_from_facilitator', 'project_provision::ensure_pr
P21    tddy-agent-launch            -> tddy-remote-shell          files= 54 items= 44 ['AgentForwarding::On', 'AgentForwarding::from_flag', 'CoderShell', 'CoderShell::through', 'Co
P22    tddy-agent-launch            -> tddy-sandbox-recipes       files=  1 items=  1 ['homes::{persistent_home_on,HomeError}']
P23    tddy-agent-launch            -> tddy-sandbox-runner        files=  4 items=  4 ['ExecPlan', 'HostRpcHandler', '{EgressGuard,ExecPlan,ExecPlanFile}', '{EgressGuard,ExecPlan}'
P24    tddy-agent-launch            -> tddy-semantic-index        files=  1 items=  1 ['semantic_index::semantic_index_env']
P25    tddy-agent-launch            -> tddy-service               files= 58 items= 72 ['proto::activity::AwaitQuestionAnswerRequest', 'proto::activity::AwaitQuestionAnswerResponse'
P26    tddy-agent-launch            -> tddy-session-activity      files= 17 items= 25 ['SESSION_NOT_REGISTERED_YET', 'TranscriptLine', 'answer_wait::record_answer_wait_on', 'hook_d
P27    tddy-agent-launch            -> tddy-session-agents        files= 14 items= 20 ['agent_host_callbacks::AgentRoster', 'agent_host_callbacks::AgentRoster::resolve_specialized_
P28    tddy-agent-launch            -> tddy-session-files         files= 27 items=  9 ['attachment_progress::AttachmentMaterialization', 'attachment_progress::AttachmentProgressSin
P29    tddy-agent-launch            -> tddy-session-split         files= 34 items= 29 ['agent_argv::tddy_tools_mcp_env', 'as_user_project_git::effective_remote_name_for_project_as_
P30    tddy-agent-launch            -> tddy-spawn                 files= 19 items= 24 ['child_exit::SpawnedTool', 'child_exit::spawn_tool_as_user', 'child_exit::spawn_tool_via_supe
P31    tddy-agent-launch            -> tddy-ssh-key               files= 12 items= 30 ['AskpassOutcome', 'KeyLifetime', 'KeyLifetime::default', 'KeyLifetime::from_config_seconds', 
P32    tddy-agent-launch            -> tddy-subagent-worktree     files=  1 items=  1 ['{ConversationId,ConversationWorktree,ConversationWorktrees,PullRange,ResetTarget,SyncOutcome
P33    tddy-agent-launch            -> tddy-terminal-rpc          files=  3 items=  3 ['TmuxSession', 'login_shell_for', 'service::TMUX_KIND']
P34    tddy-agent-launch            -> tddy-tool-engine           files=  4 items=  5 ['project_home_tools::SessionToolRole', 'read_only::project_home_allowed_tools', 'start_ledger
P35    tddy-agent-launch            -> tddy-work-queue            files=  2 items=  1 ['rpc::WorkQueueHandler']
P36    tddy-agent-launch            -> tddy-workflow-recipes      files=  3 items=  1 ['resolve_workflow_recipe_from_cli_name']
P37    tddy-agent-launch            -> tddy-worktree-service      files= 14 items= 21 ['base_freshness::CutBase', 'base_freshness::CutBase::of_worktree', 'base_freshness::{CUT_BASE
P38    tddy-app-debug               -> tddy-core                  files=  1 items=  3 ['read_session_metadata_on', 'session_lifecycle::unified_session_dir_path', 'session_metadata:
P39    tddy-app-debug               -> tddy-daemon-auth           files=  1 items=  1 ['SessionTokens']
P40    tddy-app-debug               -> tddy-daemon-kernel         files=  5 items=  6 ['config::AppDebugToolsConfig', 'config::CANONICAL_TDDY_CODER_REMOTES', 'config::LiveUsers', '
P41    tddy-app-debug               -> tddy-github                files=  1 items=  3 ['TokenKind::Access', 'TokenPrincipal::Agent', 'TokenPrincipal::Relay']
P42    tddy-app-debug               -> tddy-projects              files=  1 items=  1 ['project_storage::read_projects_on']
P43    tddy-app-debug               -> tddy-service               files=  4 items=  9 ['proto::app_debug::AppDebugFrame', 'proto::app_debug::AuditEntry', 'proto::app_debug::Availab
P44    tddy-bsp                     -> tddy-build                 files=  4 items= 11 ['BuildMode::Compile', 'PluginRegistry', 'capabilities::BuildMode', 'capabilities::resolve_tar
P45    tddy-bsp                     -> tddy-build-buildroot       files=  1 items=  1 ['BuildrootPlugin']
P46    tddy-bsp                     -> tddy-build-docker          files=  1 items=  1 ['DockerPlugin']
P47    tddy-bsp                     -> tddy-build-qemu            files=  1 items=  1 ['QemuPlugin']
P48    tddy-bsp                     -> tddy-build-rust            files=  1 items=  1 ['RustPlugin']
P49    tddy-bsp                     -> tddy-build-typescript      files=  1 items=  1 ['TypeScriptPlugin']
P50    tddy-bsp                     -> tddy-core                  files=  1 items=  3 ['BuildExecutor', 'output::default_tddy_data_dir', 'toolcall::dispatch_toolcall']
P51    tddy-bsp                     -> tddy-daemon-sandbox        files=  1 items=  1 ['build_action_sandbox::DaemonActionSandbox']
P52    tddy-bsp                     -> tddy-service               files=  3 items=  3 ['BspServiceServer::new', 'proto::bsp::{ActionOutcome,BspServiceasBspServiceTrait,BuildTarget,
P53    tddy-bsp                     -> tddy-session-catalog       files=  3 items=  5 ['BuildCatalogProvider', 'CatalogCapabilities', 'build_catalog_provider', '{BuildTargetSummary
P54    tddy-build-buildroot         -> tddy-build                 files=  1 items=  6 ['BuildError', 'OutputSpec', 'outputs_to_decls', 'plugin::{BuildPlugin,LowerContext}', 'proto:
P55    tddy-build-docker            -> tddy-build                 files=  1 items=  6 ['BuildError', 'OutputSpec', 'outputs_to_decls', 'plugin::{BuildPlugin,LowerContext}', 'proto:
P56    tddy-build-qemu              -> tddy-build                 files=  1 items=  6 ['BuildError', 'OutputSpec', 'outputs_to_decls', 'plugin::{BuildPlugin,LowerContext}', 'proto:
P57    tddy-build-rust              -> tddy-build                 files=  1 items=  7 ['BuildError', 'OutputSpec', 'capabilities::BuildMode', 'outputs_to_decls', 'plugin::{BuildPlu
P58    tddy-build-typescript        -> tddy-build                 files=  1 items=  6 ['BuildError', 'OutputKind::Directory', 'capabilities::BuildMode', 'plugin::{BuildPlugin,Lower
P59    tddy-cli-sessions            -> tddy-core                  files=  6 items= 16 ['StubBackend', 'backend::CodingBackend', 'presenter::WorkflowEvent', 'session_lifecycle::unif
P60    tddy-cli-sessions            -> tddy-daemon-kernel         files=  4 items= 10 ['live_sessions', 'live_sessions::HeldSessions', 'live_sessions::LiveSessions', 'live_sessions
P61    tddy-cli-sessions            -> tddy-daemon-sandbox        files=  1 items=  1 ['sandbox_session::SessionScopedResource']
P62    tddy-cli-sessions            -> tddy-remote-shell          files=  2 items=  2 ['ExecRequest::new', 'RemoteShell']
P63    tddy-cli-sessions            -> tddy-service               files=  1 items=  2 ['proto::terminal::TerminalInput', 'proto::terminal::TerminalOutput']
P64    tddy-cli-sessions            -> tddy-session-activity      files=  1 items=  2 ['session_deletion::signal_pid', 'session_reader::is_pid_alive']
P65    tddy-cli-sessions            -> tddy-spawn                 files=  3 items=  8 ['brokered_user_runner::BackendUserRunner', 'brokered_user_runner::UserRunOutput', 'supervisor
P66    tddy-cli-sessions            -> tddy-terminal-rpc          files=  6 items=  7 ['TmuxSession', 'pty_runtime::PtyRuntime', 'pty_runtime::PtySpawnSpec', 'service::ControlChang
P67    tddy-code-restructuring      -> tddy-lsp                   files= 18 items= 18 ['Client', 'LanguageId', 'LaunchSpec', 'LspError', 'OperationContext', 'RootSettingsSource', '
P68    tddy-coder                   -> tddy-acp                   files=  2 items=  3 ['mapping::clarification_permission_options', 'mapping::session_update_to_presenter_event', 'm
P69    tddy-coder                   -> tddy-bsp                   files=  2 items=  4 ['BspServiceImpl', 'BspServiceImpl::new', 'plugin_registry', 'register_catalog_provider']
P70    tddy-coder                   -> tddy-build                 files=  1 items=  4 ['BuildMode::Compile', 'service::BuildListQuery', 'service::build_json', 'service::build_list_
P76    tddy-coder                   -> tddy-coding-agent-specs    files=  5 items=  8 ['CodingAgentRegistry', 'CodingAgentRegistry::builtin_cached', 'CodingAgentRegistry::load', 'L
P77    tddy-coder                   -> tddy-core                  files= 22 items= 91 ['AcpAgentCommand', 'CODEX_DEFAULT_CLI_BINARY', 'CODEX_OAUTH_AUTHORIZE_URL_FILENAME', 'CODEX_T
P78    tddy-coder                   -> tddy-discovery             files=  2 items=  4 ['agent_def::SpecializedAgentDef', 'agent_def::resolve_agent_defs', 'agent_def::{SpecializedAg
P79    tddy-coder                   -> tddy-github                files=  1 items=  5 ['AuthServiceImpl::new', 'GitHubOAuthProvider', 'RealGitHubProvider::new', 'StubGitHubProvider
P80    tddy-coder                   -> tddy-service               files=  8 items= 57 ['AuthServiceServer::new', 'BspServiceServer', 'BspServiceServer::new', 'CodexOAuthPending', '
P81    tddy-coder                   -> tddy-session-catalog       files=  1 items=  5 ['PopulateCatalogTask', 'build_catalog_provider', 'populate::POPULATE_TASK_KIND', 'read::catal
P82    tddy-coder                   -> tddy-terminal-rpc          files=  3 items= 10 ['NoMainReattach', 'NoRecordedHistory', 'NoTmux', 'bridge::DEFAULT_INITIAL_FRAME_BYTES', 'brid
P83    tddy-coder                   -> tddy-tool-engine           files=  2 items=  3 ['EXEC_TOOL_SERVICE', 'execute_tool', 'tool_catalog']
P84    tddy-coder                   -> tddy-tui                   files=  2 items=  2 ['disable_raw_mode', 'run_event_loop']
P85    tddy-coder                   -> tddy-workflow-recipes      files=  3 items=  4 ['permissions::build_remote_allowlist', 'resolve_workflow_recipe_from_cli_name', '{BugfixRecip
P86    tddy-coding-agent-specs      -> tddy-agent-backend         files= 14 items= 26 ['AcpAgentCommand', 'McpServerSpec', 'SessionMode', 'adapters::AcpHooksAdapters', 'adapters::A
P87    tddy-coding-subagent         -> tddy-agent-backend         files= 10 items= 12 ['AcpSession', 'AcpStopReason', 'AcpUpdate', 'ConversationDriver', 'HeadlessCommand', 'adapter
P88    tddy-coding-subagent         -> tddy-coding-agent-specs    files=  3 items=  3 ['CodingAgentRegistry', '{CodingAgentRegistry,CodingAgentSpec,HeadlessPermissionPolicy}', '{Co
P89    tddy-coding-subagent         -> tddy-discovery             files= 10 items= 15 ['harness_profile::HarnessProfile', 'harness_profile::load_harness_profiles_on', 'openai::Toke
P90    tddy-core                    -> tddy-agent-backend         files=  1 items=  1 ['testing']
P91    tddy-core                    -> tddy-agent-skills          files=  0 items=  0 []
P92    tddy-core                    -> tddy-changeset             files=  2 items=  2 ['changeset', 'testing']
P93    tddy-core                    -> tddy-git                   files=  1 items=  1 ['ssh_exec']
P94    tddy-core                    -> tddy-presenter             files=  0 items=  0 []
P95    tddy-core                    -> tddy-session-actions       files=  0 items=  0 []
P96    tddy-core                    -> tddy-session-worktree      files=  0 items=  0 []
P97    tddy-core                    -> tddy-toolcall              files=  0 items=  0 []
P98    tddy-core                    -> tddy-workflow-engine       files=  1 items=  1 ['start_goal_for_session_continue']
P99    tddy-credential-sync         -> tddy-credentials           files=  3 items=  6 ['SecretBytes', 'SecretString', 'SecretString::new', 'SessionVault::entries', 'vault', '{Accou
P101   tddy-daemon-auth             -> tddy-credentials           files=  5 items=  5 ['SessionVaults', 'UnlockThrottle', '{AccountId,ProviderId,VaultError,VaultState}', '{SessionV
P102   tddy-daemon-auth             -> tddy-daemon-kernel         files= 10 items= 12 ['SessionUserResolver', 'config::DaemonConfig', 'config::DaemonConfig::load_on', 'config::GitH
P103   tddy-daemon-auth             -> tddy-github                files= 12 items= 19 ['AGENT_TOKEN_TTL', 'GITHUB_PROVIDER', 'GitHubUser', 'LoginAdmission', 'REFRESH_TOKEN_TTL', 'S
P104   tddy-daemon-auth             -> tddy-service               files=  5 items= 15 ['AuthServiceServer', 'LiveKitTokenServiceServer', 'LocalTokenServiceServer', 'RESERVED_DAEMON
P105   tddy-daemon-kernel           -> tddy-accounts              files=  1 items=  1 ['VaultOperation']
P106   tddy-daemon-kernel           -> tddy-core                  files=  5 items=  8 ['LogConfig', 'agent_activity::ActivityItemNotice', 'agent_activity::AgentActivityRecord', 'ag
P107   tddy-daemon-kernel           -> tddy-discovery             files=  4 items=  4 ['agent_list_mapping', 'agent_list_mapping::{agent_allowlist_rowsasagent_allowlist_rows_from_c
P108   tddy-daemon-kernel           -> tddy-github                files=  1 items=  1 ['{GitHubUser,SessionTokenSigner}']
P109   tddy-daemon-kernel           -> tddy-service               files=  8 items= 20 ['RESERVED_DAEMON_IDENTITY_PREFIX', 'SESSION_FILES_SERVICE', 'acp_replay::agent_text_frame', '
P110   tddy-daemon-kernel           -> tddy-ssh-key               files=  2 items=  2 ['KeyLifetime', 'KeyOperation']
P112   tddy-daemon-livekit          -> tddy-core                  files=  5 items=  6 ['agent_activity::AGENT_ACTIVITY_FILENAME', 'agent_activity::AGENT_ACTIVITY_READ_CAP', 'agent_
P114   tddy-daemon-livekit          -> tddy-daemon-kernel         files= 28 items= 21 ['HOST_DOCUMENT_FRAME_BYTES', 'SessionUserResolver', 'config::DEFAULT_SESSION_ROOM_GIT_TIMEOUT
P115   tddy-daemon-livekit          -> tddy-daemon-sandbox        files=  1 items=  1 ['workspace_tool_sandbox::workspace_sandbox_platform_support']
P116   tddy-daemon-livekit          -> tddy-host-service          files=  4 items= 12 ['host_registry::HostRegistry', 'host_registry::HostSighting', 'host_registry::KnownHostView',
P117   tddy-daemon-livekit          -> tddy-livekit               files= 17 items= 23 ['BroadcastPublisher', 'ContinualGatheringPolicy', 'ContinualGatheringPolicy::GatherContinuall
P118   tddy-daemon-livekit          -> tddy-service               files= 15 items= 20 ['LiveKitServiceServer::from_arc', 'agent_activity_to_proto', 'may_be_daemon_discovery_identit
P119   tddy-daemon-livekit          -> tddy-session-activity      files=  5 items=  2 ['codebase_connection::CodebaseConnectionWatcher', 'service::{DeltaLookup,DeltaScope,MeasuredD
P120   tddy-daemon-livekit          -> tddy-worktree-service      files=  5 items=  5 ['remote_git_service::UserResolver', 'worktree_measurement::git_output', 'worktree_measurement
P121   tddy-daemon-rpc              -> tddy-accounts              files=  5 items=  5 ['AccountsServiceImpl', 'VaultOperation', 'acting_token', '{AccountStore,AccountsServiceImpl}'
P122   tddy-daemon-rpc              -> tddy-agent-launch          files= 16 items=  8 ['back_channel::native_peer_name_of', 'conversation_spawn::session_tool_role', 'session_acting
P123   tddy-daemon-rpc              -> tddy-app-debug             files=  4 items=  4 ['AppDebug', 'ToolCall', '{Admitted,AppDebug,AuditOutcome,Outgoing,WindowInfo}', '{run_eval,Ad
P124   tddy-daemon-rpc              -> tddy-automations           files=  7 items=  7 ['AutomationEngine', 'AutomationEngine::new', 'AutomationStore', 'limits::EXCLUDED_EVENT_KINDS
P125   tddy-daemon-rpc              -> tddy-code-restructuring    files=  3 items=  5 ['LanguageBackend', 'LanguageSupport', 'ServerHandle', 'SupportRegistry', '{Anchor,Plan,Refact
P126   tddy-daemon-rpc              -> tddy-coding-agent-specs    files=  6 items=  5 ['Capability', 'Capability::RequiresModel', 'CodingAgentRegistry', 'CodingAgentRegistry::empty
P127   tddy-daemon-rpc              -> tddy-coding-subagent       files=  3 items=  4 ['ApprovalRoutes', 'CodingAgentDef', 'CodingAgentLauncher', 'transport_and_policy_wire_of_spec
P128   tddy-daemon-rpc              -> tddy-core                  files= 76 items= 64 ['AgentIdError', 'GitRemoteSshEnv::ambient', 'GitRemoteSshEnv::with_agent_socket', 'SessionGit
P129   tddy-daemon-rpc              -> tddy-credentials           files=  4 items=  1 ['SessionVaults']
P130   tddy-daemon-rpc              -> tddy-daemon-auth           files=  3 items=  2 ['SessionTokens', 'SessionTokens::renew_agent']
P131   tddy-daemon-rpc              -> tddy-daemon-kernel         files= 48 items= 36 ['HOST_DOCUMENT_FRAME_BYTES', 'SessionUserResolver', 'config::DaemonConfig', 'config::UserMapp
P132   tddy-daemon-rpc              -> tddy-daemon-sandbox        files=  1 items=  1 ['workspace_tool_sandbox::WorkspaceSandboxProvisioner']
P133   tddy-daemon-rpc              -> tddy-discovery             files=  6 items=  7 ['CatalogServiceImpl', 'agent_def::SpecializedAgentDef', 'build_catalog_entry', 'catalog_servi
P134   tddy-daemon-rpc              -> tddy-git                   files=  4 items=  3 ['add_worktree_for_existing_branch_on', 'batch_mode_ssh_command', 'worktree_path_for_branch']
P135   tddy-daemon-rpc              -> tddy-github                files= 16 items= 28 ['GitHubUser', 'SessionTokenSigner', 'conditional::{ConditionalAnswer,ConditionalRead,GithubRe
P136   tddy-daemon-rpc              -> tddy-github-inbox          files=  4 items=  6 ['EventKind', 'InboxError', 'RepoReaders', 'STACK_POLL_INTERVAL_MS', 'paths', '{EventKind,Gith
P137   tddy-daemon-rpc              -> tddy-host-roster           files=  1 items=  8 ['HostLaunchScript', 'HostRoster', 'RosterHostKind', 'RosterHostKind::Coder', 'RosterHostKind:
P138   tddy-daemon-rpc              -> tddy-host-service          files= 18 items= 12 ['GithubCli', 'HostServiceImpl', 'derived_hosts::kind_segment', 'host_lifecycle::HOST_START_TA
P139   tddy-daemon-rpc              -> tddy-index-daemon          files=  8 items=  4 ['host_supports', 'proto::code_index', 'proto::tonic_code_index::code_index_service_client::Co
P140   tddy-daemon-rpc              -> tddy-metrics-store         files=  3 items=  4 ['MetricsStore', 'SeriesKind::Counter', 'SeriesKind::Gauge', '{Aggregate,SeriesQuery,StoreErro
P141   tddy-daemon-rpc              -> tddy-model-registry        files=  2 items=  1 ['ModelRegistryStore']
P142   tddy-daemon-rpc              -> tddy-projects              files= 31 items= 15 ['ProjectHandler', 'ProjectServiceImpl', 'build_project_entry', 'project_storage', 'project_st
P143   tddy-daemon-rpc              -> tddy-service               files= 90 items=142 ['RESERVED_DAEMON_IDENTITY_PREFIX', 'acp_replay', 'acp_replay::read_session_transcript', 'acp_
P144   tddy-daemon-rpc              -> tddy-session-activity      files= 33 items= 67 ['answers::{answer_permission,answer_question,AnswerContext,AnsweringCaller,QuestionAnswer,}',
P145   tddy-daemon-rpc              -> tddy-session-files         files=  3 items=  4 ['host_documents::HostDocumentRoots', 'host_documents::resolve_host_document_on', 'session_att
P146   tddy-daemon-rpc              -> tddy-session-lifecycle     files= 41 items= 42 ['WorkQueueHandler', 'agent_list_mapping::agent_allowlist_rows', 'build_pr_stack_entry', 'cli_
P148   tddy-daemon-rpc              -> tddy-spawn                 files=  5 items= 10 ['brokered_user_runner::BackendUserRunner', 'brokered_user_runner::BackendUserRunner::new', 'o
P149   tddy-daemon-rpc              -> tddy-ssh-key               files=  4 items=  7 ['KeyOperation::AddProject', 'KeyOperation::Fetch', 'PromptWait::AtStart', 'PromptWait::MidSes
P150   tddy-daemon-rpc              -> tddy-terminal-rpc          files=  5 items=  5 ['ControlClaim', 'TerminalControl', 'bridge::MAIN_TERMINAL_ID', 'session::TerminalSessionStore
P151   tddy-daemon-rpc              -> tddy-tool-engine           files= 49 items=131 ['EXEC_TOOL_SERVICE', 'ExecToolServiceImpl', 'ToolOutcome', 'app_debug_tools::APP_DEBUG_EVAL',
P152   tddy-daemon-rpc              -> tddy-work-queue            files= 40 items= 89 ['WORK_QUEUE_SERVICE', 'assess::NodeView', 'chain_health::{Leak,LineState}', 'chain_health_rea
P153   tddy-daemon-rpc              -> tddy-worktree-service      files= 54 items= 40 ['WorktreeServiceImpl', 'base_freshness::{base_freshness,refresh_home,BaseFreshness}', 'base_s
P154   tddy-daemon-sandbox          -> tddy-build                 files=  1 items=  2 ['executor::ActionOutcome', '{ActionSandbox,BuildError}']
P155   tddy-daemon-sandbox          -> tddy-core                  files=  4 items= 12 ['agent_activity::AGENT_ACTIVITY_FILENAME', 'agent_activity::AgentActivityRecord', 'agent_acti
P156   tddy-daemon-sandbox          -> tddy-daemon-kernel         files=  6 items=  8 ['AgentActivityHub', 'AgentActivityHub::default', 'SessionUserResolver', 'live_sessions::LiveS
P157   tddy-daemon-sandbox          -> tddy-sandbox-cgroups       files=  2 items=  1 ['spawn_plan_on']
P158   tddy-daemon-sandbox          -> tddy-sandbox-darwin        files=  4 items=  2 ['detect_allow_read_paths', 'spawn_plan']
P159   tddy-daemon-sandbox          -> tddy-sandbox-qemu          files=  2 items=  1 ['spawn_plan']
P160   tddy-daemon-sandbox          -> tddy-sandbox-recipes       files=  6 items= 12 ['HostBinaryLibraries', 'RunnerPlanRequest', 'SandboxRecipe::Shell', 'build_runner_plan', 'hom
P161   tddy-daemon-sandbox          -> tddy-sandbox-runner        files=  5 items= 15 ['CONVERSATION_WORKTREES_DIR', 'EgressGuard', 'EgressGuard::unrestricted', 'HostRelayConfig::n
P162   tddy-daemon-sandbox          -> tddy-service               files=  5 items=  8 ['proto::actions::{ActionKindInfo,ActionService,ActionTaskInfo,GetActionRequest,GetActionRespo
P163   tddy-daemon-sandbox          -> tddy-subagent-worktree     files=  2 items=  2 ['SUBAGENT_WORKTREES_DIR', '{run_in_conversation,ConversationId,ConversationWorktrees}']
P164   tddy-daemon-sandbox          -> tddy-tool-engine           files=  1 items=  1 ['{execute_tool_with_env,ToolOutcome}']
P165   tddy-demo-vm-service         -> tddy-core                  files=  1 items=  1 ['session_lifecycle::{unified_session_dir_path,validate_session_id_segment}']
P166   tddy-demo-vm-service         -> tddy-daemon-kernel         files=  1 items=  3 ['SessionUserResolver', 'config::DaemonConfig', 'relay_idle::RpcActivity']
P167   tddy-demo-vm-service         -> tddy-service               files=  2 items=  2 ['proto::demo_vm::{DemoVmService,GetDemoVmStatusRequest,GetDemoVmStatusResponse,StartDemoVmReq
P168   tddy-demo-vm-service         -> tddy-session-activity      files=  2 items=  2 ['streams::relay_agent_activity', 'user_sessions_path::sessions_base_for_user']
P169   tddy-demo-vm-service         -> tddy-vm                    files=  2 items=  8 ['PortForward', 'QemuVm', 'RunningVm', 'Vm', 'VmAccel::Tcg', 'VmArch::X86_64', 'VmConfig', 'Vm
P170   tddy-demo-vm-service         -> tddy-workflow-recipes      files=  1 items=  1 ['writer::read_demo_plan_file_on']
P171   tddy-discovery               -> tddy-agent-backend         files=  1 items=  1 ['AcpUpdate']
P172   tddy-discovery               -> tddy-core                  files=  9 items= 16 ['ProgressEvent', 'ProgressEvent::TaskProgress', 'ProgressEvent::ToolUse', 'backend::AgentOutp
P173   tddy-discovery               -> tddy-service               files=  9 items= 21 ['proto::catalog::CatalogService', 'proto::catalog::ListAgentModelsRequest', 'proto::catalog::
P174   tddy-discovery               -> tddy-session-tool-client   files=  4 items= 10 ['LiveKitRoomKey', 'SessionToolEnvelope', 'connect_sandbox_ipc', 'daemon_http_rpc::DaemonHttpR
P175   tddy-discovery               -> tddy-subagent-worktree     files=  5 items=  7 ['ConversationWorktree::sync_with_caller', 'WorktreeChange', '{FileCounts,LineCounts,WorktreeC
P176   tddy-git                     -> tddy-remote-shell          files=  3 items=  6 ['ExecOutput', 'ExecRequest', 'ExecRequest::new', '{ExecOutput,ExecRequest,RemoteShell}', '{Ex
P177   tddy-github                  -> tddy-core                  files=  4 items=  3 ['WorkflowError', 'WorkflowError::WriteFailed', 'toolcall::request_github_token_from_session']
P178   tddy-github                  -> tddy-credentials           files=  2 items=  4 ['FREE_WRONG_PASSPHRASES', 'UnlockThrottle', '{AccountId,CredentialRecord,ProviderId,SecretStr
P179   tddy-github                  -> tddy-service               files=  2 items=  3 ['proto::auth::AuthServiceServer', 'proto::auth::{AuthServiceasAuthServiceTrait,DeviceLoginSta
P180   tddy-github-inbox            -> tddy-github                files=  7 items= 14 ['check_runs::parse_check_runs', 'conditional::{ConditionalAnswer,ConditionalRead,GithubReadEr
P181   tddy-host-roster             -> tddy-core                  files=  3 items=  4 ['session_work_queue::SessionWorkQueues', 'shell_single_quote', 'unified_session_dir_path', '{
P182   tddy-host-roster             -> tddy-daemon-kernel         files=  1 items=  1 ['session_notification::{SessionNotification,SessionNotificationKind,SessionNotificationSource
P183   tddy-host-roster             -> tddy-host-service          files=  6 items=  7 ['host_lifecycle::HostLifecycleResolver', 'host_lifecycle::HostLifecycleState', 'host_lifecycl
P184   tddy-host-roster             -> tddy-remote-shell          files=  3 items=  3 ['ExecRequest', 'RemoteShell', '{ExecOutput,ExecRequest,RemoteShell}']
P185   tddy-host-roster             -> tddy-service               files=  1 items=  1 ['proto::host::{HostDiskasProtoDisk,HostLaunchScriptasProtoScript,HostLifecycleCapabilitiesasP
P186   tddy-host-roster             -> tddy-session-activity      files=  2 items=  2 ['session_notification_publishing::resolve_session_label', 'session_notifications::SessionNoti
P187   tddy-host-roster             -> tddy-worktree-service      files=  1 items=  2 ['filesystem_space::free_space_is_low', 'filesystem_space::parse_df_portable']
P188   tddy-host-service            -> tddy-accounts              files=  3 items=  2 ['VaultOperation', '{VaultPassphraseAsker,VaultPassphraseRequest}']
P189   tddy-host-service            -> tddy-core                  files=  1 items=  4 ['toolcall::ssh_key::SshKeyHandler', 'toolcall::ssh_key::SshKeyRequest', 'toolcall::{CONVERSAT
P190   tddy-host-service            -> tddy-daemon-kernel         files= 20 items= 29 ['CallerPrincipal::Agent', 'CallerPrincipal::Operator', 'CallerPrincipal::Relay', 'SessionCall
P191   tddy-host-service            -> tddy-remote-shell          files=  3 items=  2 ['CoderCredentials', '{CoderCredentials,CoderWorkspaceRef}']
P192   tddy-host-service            -> tddy-service               files= 23 items= 58 ['proto::host::AddHostKeyOutcome', 'proto::host::AddHostKeyRequest', 'proto::host::AddHostKeyR
P193   tddy-host-service            -> tddy-spawn                 files=  6 items=  6 ['brokered_user_runner::BackendUserRunner', 'brokered_user_runner::BackendUserRunner::new', 'b
P194   tddy-host-service            -> tddy-ssh-key               files=  9 items= 15 ['AskpassOutcome', 'KeyOperation', 'KeyOperation::AddProject', 'KeyOperation::AgentGit', 'KeyO
P195   tddy-host-service            -> tddy-worktree-service      files=  1 items=  2 ['filesystem_space::free_space_is_low', 'filesystem_space::local_filesystem_space']
P196   tddy-index-daemon            -> tddy-code-analysis         files=  3 items=  7 ['AnalysisError', 'Result', 'complexity_cache::InMemoryComplexityCache', 'complexity_cache::ca
P197   tddy-index-daemon            -> tddy-code-restructuring    files= 16 items= 54 ['Anchor', 'BackendRegistry', 'Journal', 'LanguageSupport', 'Plan', 'Position', 'Range', 'Refa
P198   tddy-index-daemon            -> tddy-core                  files=  2 items=  4 ['default_log_config', 'init_tddy_logger', 'stdio_safety::enforce_stdio_safe_log_output', 'std
P199   tddy-index-daemon            -> tddy-lsp                   files= 17 items= 18 ['LanguageId', 'LanguageId::RUST', 'LspClient', 'LspError', 'LspRegistry', 'SymbolInfo', 'clie
P200   tddy-index-daemon            -> tddy-service               files=  0 items=  0 []
P201   tddy-index-daemon            -> tddy-zed-extensions        files=  5 items=  5 ['ExtensionSupport', 'ExtensionVerify::for_languages', 'ExtensionsDir::resolve', 'InstalledExt
P203   tddy-livekit                 -> tddy-changeset             files=  2 items=  1 ['session_participant_metadata::merge_participant_metadata_json']
P204   tddy-livekit                 -> tddy-service               files=  4 items=  5 ['TerminalServiceServer', 'codex_oauth_scan::codex_oauth_from_authorize_url_only', 'proto::liv
P205   tddy-lsp-executor            -> tddy-build                 files=  1 items=  1 ['service::{build_list_json,BuildListQuery}']
P206   tddy-lsp-executor            -> tddy-core                  files=  3 items=  3 ['toolcall::lsp::{LspExecutor,LspQuery}', 'toolcall::lsp::{register_lsp_executor,LspExecutor,L
P207   tddy-lsp-executor            -> tddy-index-daemon          files=  2 items=  6 ['SupportRegistry', 'proto::code_index', 'proto::code_index::restructure_event::Event', 'proto
P208   tddy-lsp-executor            -> tddy-lsp                   files=  2 items=  5 ['LspError', 'registry::workspace_root_for_on', '{Diagnostic,Location,Position,Range,SymbolInf
P209   tddy-model-registry          -> tddy-acp                   files=  2 items=  2 ['provider_agent::{ProviderAcpAgent,ProviderAgentConfig}', 'provider_agent::{ProviderTool,Tool
P210   tddy-model-registry          -> tddy-daemon-kernel         files=  3 items=  1 ['SessionUserResolver']
P211   tddy-model-registry          -> tddy-discovery             files=  3 items=  3 ['agent_def::SubagentTool', 'agent_def::load_agent_defs_on', 'agent_def::{SpecializedAgentDef,
P212   tddy-model-registry          -> tddy-service               files=  8 items= 19 ['AcpServiceServer', 'AcpServiceServer::new', 'ModelRegistryServiceServer::new', 'convert_acp:
P213   tddy-model-registry          -> tddy-tool-engine           files=  3 items=  3 ['catalog::tool_catalog', 'execute_tool', 'tool_catalog']
P214   tddy-presenter               -> tddy-agent-backend         files=  1 items=  2 ['QuestionOption', '{backend,ClarificationQuestion,ProgressEvent,SharedBackend}']
P215   tddy-presenter               -> tddy-agent-skills          files=  1 items=  1 ['feature_start_slash']
P216   tddy-presenter               -> tddy-changeset             files=  1 items=  2 ['{agent_activity,changeset,session_metadata}', '{get_session_for_tag,read_changeset_on,write_
P217   tddy-presenter               -> tddy-session-worktree      files=  1 items=  1 ['git_head']
P218   tddy-presenter               -> tddy-toolcall              files=  1 items=  1 ['toolcall']
P219   tddy-presenter               -> tddy-workflow-engine       files=  1 items=  1 ['{workflow,WorkflowEngine,WorkflowRecipe}']
P220   tddy-projects                -> tddy-core                  files=  2 items=  3 ['resolve_default_integration_base_ref_with_remote', 'validate_chain_pr_integration_base_ref',
P221   tddy-projects                -> tddy-service               files=  3 items= 30 ['proto::project::AddProjectToHostRequest', 'proto::project::AddProjectToHostResponse', 'proto
P223   tddy-remote-git-repo         -> tddy-service               files=  2 items=  2 ['proto::auth::{MintLiveKitTokenRequest,MintLiveKitTokenResponse,RefreshSessionRequest,Refresh
P224   tddy-remote-shell            -> tddy-credentials           files=  1 items=  1 ['SecretString']
P225   tddy-sandbox-darwin          -> tddy-sandbox-runner        files=  1 items=  1 ['{connect_sandbox_client,connect_sandbox_client_uds,run_sandbox_runner,SandboxRunnerArgs,}']
P226   tddy-sandbox-darwin          -> tddy-service               files=  0 items=  0 []
P227   tddy-sandbox-qemu            -> tddy-sandbox-runner        files=  2 items=  4 ['HostRelayConfig::new', 'NullToolHandler', 'connect_sandbox_client', 'run_host_relay']
P228   tddy-sandbox-recipes         -> tddy-core                  files=  2 items=  1 ['provider_route::HarnessRoute']
P230   tddy-sandbox-runner          -> tddy-core                  files=  1 items=  2 ['stdio_safety', 'stdio_safety::redirect_fd_to_file']
P231   tddy-sandbox-runner          -> tddy-discovery             files=  1 items=  1 ['roster']
P232   tddy-sandbox-runner          -> tddy-service               files=  4 items= 19 ['proto::exec_tools::ConversationWorktreeRequest', 'proto::exec_tools::ExecuteToolResponse', '
P233   tddy-sandbox-runner          -> tddy-tool-engine           files=  2 items=  3 ['EXEC_TOOL_SERVICE', 'IN_JAIL_RELAYABLE_EXEC_TOOLS', 'execute_tool_with_env']
P234   tddy-screen-sharing          -> tddy-core                  files=  1 items=  1 ['session_metadata::read_session_metadata_on']
P235   tddy-screen-sharing          -> tddy-credentials           files=  4 items=  5 ['SessionVault', 'SessionVaults', '{AccountId,CredentialRecord,ProviderId,SecretString,FIRST_V
P236   tddy-screen-sharing          -> tddy-daemon-kernel         files=  5 items=  3 ['config::DaemonConfig', 'config::{resolve_ios_simulator_binary_path,resolve_rdp_binary_path,r
P237   tddy-screen-sharing          -> tddy-host-service          files=  5 items= 10 ['host_desktop_targets::HostDesktopTarget', 'host_desktop_targets::HostDesktopTargetStore', 'h
P238   tddy-screen-sharing          -> tddy-service               files=  9 items= 11 ['SCREEN_SHARE_HOST_IDENTITY_PREFIX', 'ScreenSharingServiceServer::new', 'proto::screen_sharin
P239   tddy-screen-sharing          -> tddy-ssh-key               files=  0 items=  0 []
P240   tddy-screenshare             -> tddy-livekit               files=  2 items=  3 ['ContinualGatheringPolicy::GatherOnce', 'tddy_room_options', '{tddy_room_options,LiveKitParti
P241   tddy-screenshare             -> tddy-service               files=  1 items=  1 ['proto::screen_sharing_input::{screen_sharing_input_event::Event,ScreenSharingInputAck,Screen
P242   tddy-service                 -> tddy-core                  files= 10 items= 22 ['ActivityEntry', 'ActivityKind::AgentOutput', 'ClarificationQuestion', 'Presenter::connect_vi
P243   tddy-service                 -> tddy-tui                   files=  1 items=  1 ['{run_virtual_tui,VIRTUAL_TUI_REPAINT_REQUEST}']
P244   tddy-session-actions         -> tddy-changeset             files=  1 items=  1 ['read_changeset_on']
P245   tddy-session-activity        -> tddy-changeset             files=  6 items=  6 ['agent_activity', 'agent_activity::ActivityItemNotice', 'agent_activity::ActivityItemNotice::
P246   tddy-session-activity        -> tddy-coding-agent-specs    files= 13 items= 12 ['ActivitySlot', 'Capability', 'Capability::KeepWorktreeOnDelete', 'CodingAgentRegistry', 'Cod
P247   tddy-session-activity        -> tddy-core                  files= 29 items= 71 ['ASK_USER_QUESTION_TOOL', 'Changeset', 'Changeset::default', 'HookEvent', 'OrchestrationMark'
P248   tddy-session-activity        -> tddy-daemon-kernel         files= 33 items= 33 ['AgentActivityHub', 'HOST_DOCUMENT_FRAME_BYTES', 'SessionUserResolver', 'agent_notification_l
P249   tddy-session-activity        -> tddy-daemon-sandbox        files=  1 items=  1 ['workspace_tool_sandbox::RUNNER_PID_FILE']
P250   tddy-session-activity        -> tddy-discovery             files=  5 items=  4 ['subagent::AnsweredBy', 'subagent::PermissionAnswer', 'subagent::{AnsweredBy,PermissionAnswer
P251   tddy-session-activity        -> tddy-github                files=  1 items=  1 ['trunk_feed::{TrunkChange,TrunkPoller}']
P252   tddy-session-activity        -> tddy-projects              files=  2 items=  2 ['project_storage', 'project_storage::{write_projects_on,ProjectData}']
P253   tddy-session-activity        -> tddy-service               files= 23 items= 55 ['acp_replay::count_activity_entries', 'acp_replay::frame_for_agent_activity', 'acp_replay::fr
P254   tddy-session-activity        -> tddy-session-files         files=  2 items=  5 ['service::OsUserResolver', 'session_attachments::copy_attachment_into_session_on', 'session_c
P255   tddy-session-activity        -> tddy-tool-engine           files=  4 items=  4 ['project_home_inbox_tools::MAX_WAIT_MS', 'project_home_watch_stream_tools::MAX_EVENTS_PER_WAI
P256   tddy-session-activity        -> tddy-worktree-service      files=  8 items=  9 ['bazel_cache::release_on_this_host', 'branch_owner', 'branch_owner::SessionClaim', 'branch_ow
P257   tddy-session-agents          -> tddy-agent-backend         files=  2 items=  2 ['AcpUpdate', '{AcpToolStatus,AcpUpdate}']
P258   tddy-session-agents          -> tddy-coding-agent-specs    files=  5 items=  4 ['CodingAgentRegistry', 'CodingAgentRegistry::builtin_cached', 'CodingAgentRegistry::empty', '
P259   tddy-session-agents          -> tddy-coding-subagent       files=  3 items=  8 ['ApprovalRoutes', 'CodingAgentLauncher', 'UsageReading', 'coding_agent_defs_from', 'launcher:
P260   tddy-session-agents          -> tddy-core                  files= 21 items= 28 ['AgentId', 'AgentId::parse', 'AgentIdError', 'AgentIdError::Unqualified', 'AgentKindRecord', 
P261   tddy-session-agents          -> tddy-daemon-kernel         files= 22 items= 20 ['AgentActivityHub', 'HOST_DOCUMENT_FRAME_BYTES', 'SessionUserResolver', 'config::DaemonConfig
P262   tddy-session-agents          -> tddy-discovery             files= 14 items= 32 ['agent_def::SpecializedAgentDef', 'agent_def::resolve_agent_defs', 'openai::TokenUsage', 'ros
P263   tddy-session-agents          -> tddy-github                files=  1 items=  1 ['SessionTokenVerifier::unverified_expiry']
P264   tddy-session-agents          -> tddy-host-service          files=  2 items=  1 ['peer_routing::PeerRouting']
P265   tddy-session-agents          -> tddy-model-registry        files=  4 items=  3 ['ModelRegistryStore', 'registry_agent_def_with_credential', 'registry_agent_defs']
P266   tddy-session-agents          -> tddy-projects              files=  1 items=  1 ['project_storage']
P267   tddy-session-agents          -> tddy-service               files= 26 items= 52 ['acp_replay', 'acp_replay::read_acp_transcript_on', 'acp_replay::{agent_text_frame,session_up
P268   tddy-session-agents          -> tddy-session-files         files=  3 items=  2 ['SessionFilesPorts', 'attachment_progress::AttachmentProgressSink']
P269   tddy-session-agents          -> tddy-session-sync          files=  1 items=  7 ['Delta', 'LOCAL_WIP_REF', 'MIRROR_DELTA_SCOPE', 'STREAM_DELTA_METHOD', 'mirror::MARKER_FILENA
P270   tddy-session-agents          -> tddy-subagent-worktree     files=  4 items=  5 ['ConversationId', 'ConversationId::parse', 'ToolEffect::ReadOnly', 'ToolEffect::of', '{Conver
P271   tddy-session-agents          -> tddy-worktree-service      files=  2 items=  2 ['project_provision::resolve_remote_git_repo_path', 'stream::MpscResultStream']
P272   tddy-session-files           -> tddy-core                  files=  6 items=  6 ['SessionMetadata', 'output::SESSIONS_SUBDIR', 'paired_agent', 'read_session_metadata_on', 'se
P273   tddy-session-files           -> tddy-daemon-kernel         files=  6 items= 10 ['HOST_DOCUMENT_FRAME_BYTES', 'SessionUserResolver', 'config::DaemonConfig', 'daemon_identity:
P274   tddy-session-files           -> tddy-host-service          files=  1 items=  1 ['peer_routing::PeerRouting']
P275   tddy-session-files           -> tddy-service               files=  9 items= 19 ['proto::session::CloneProgress', 'proto::session::HostDocumentRef', 'proto::session::SessionA
P276   tddy-session-files           -> tddy-work-queue            files=  2 items=  2 ['docs::{NODE_CHANGESET_BASENAME,NODE_DOCS_SUBDIR,NODE_PRD_BASENAME,PR_STACK_PLAN_MD_BASENAME,
P277   tddy-session-files           -> tddy-workflow-recipes      files=  2 items=  2 ['writer::EXPLORATION_BASENAME', '{workflow_recipe_and_manifest_from_cli_name,SessionArtifactM
P278   tddy-session-files           -> tddy-worktree-service      files=  9 items=  8 ['base_freshness::CutBase', 'project_storage', 'stream::MpscResultStream', 'worktree_files', '
P279   tddy-session-lifecycle       -> tddy-accounts              files=  3 items=  7 ['VaultOperation::AgentGithub', 'VaultOperation::Resume', 'VaultOperation::SessionStart', 'Vau
P280   tddy-session-lifecycle       -> tddy-agent-launch          files= 34 items= 74 ['back_channel::RemoteMessage', 'claude_cli_tmux::agent_tmux_session_is_alive', 'claude_cli_tm
P281   tddy-session-lifecycle       -> tddy-automations           files=  2 items=  2 ['AutomationError', 'AutomationStore']
P282   tddy-session-lifecycle       -> tddy-cli-sessions          files= 13 items= 20 ['cli_session_manager::AgentEnd', 'cli_session_manager::AgentEndCause::Exited', 'cli_session_m
P284   tddy-session-lifecycle       -> tddy-coding-agent-specs    files= 10 items= 16 ['Capability::RequiresModel', 'Capability::SplitHost', 'CodingAgentRegistry', 'CodingAgentSpec
P285   tddy-session-lifecycle       -> tddy-coding-subagent       files=  6 items= 12 ['ApprovalRoutes', 'CodingAgentDef', 'CodingAgentLaunch', 'CodingAgentLauncher', 'launcher::HE
P286   tddy-session-lifecycle       -> tddy-core                  files= 34 items= 52 ['AcpAgentCommand', 'Changeset', 'HeadlessCommand', 'McpServerSpec', 'SessionAgentRecord', 'Se
P287   tddy-session-lifecycle       -> tddy-credentials           files=  0 items=  0 []
P288   tddy-session-lifecycle       -> tddy-daemon-auth           files=  8 items=  5 ['SessionTokens', 'SessionVaults', 'UnlockThrottle', 'build_auth_entries_with', '{auth,github_
P289   tddy-session-lifecycle       -> tddy-daemon-kernel         files= 33 items= 43 ['AgentActivityHub', 'AgentActivityHub::default', 'SessionUserResolver', 'SessionsBaseResolver
P290   tddy-session-lifecycle       -> tddy-daemon-sandbox        files=  9 items= 15 ['install_stdio_framing', 'sandbox_session::SandboxSessionManager', 'sandbox_session::SandboxS
P291   tddy-session-lifecycle       -> tddy-demo-vm-service       files=  2 items=  2 ['activity_hub::DemoVmHandle', '{activity_hub,demo_vm_coordinate_handlers,demo_vm_service}']
P292   tddy-session-lifecycle       -> tddy-discovery             files=  7 items=  3 ['agent_def::SpecializedAgentDef', 'subagent::SubagentError', 'subagent::{AnsweredBy,SubagentS
P293   tddy-session-lifecycle       -> tddy-github                files=  4 items= 11 ['SessionTokenSigner', 'TokenPrincipal::Agent', 'conditional::{ConditionalRead,GhCliConditiona
P294   tddy-session-lifecycle       -> tddy-github-inbox          files=  2 items=  2 ['{EventKind,GithubInbox,InboxEvent,InboxSubscription,PrConversation,RepoSlug,RowKey,}', '{Git
P295   tddy-session-lifecycle       -> tddy-host-service          files= 12 items= 11 ['GithubCli', 'GithubCli::on_spawn_child_path', 'HostServiceImpl::new', 'askpass::AskpassEndpo
P296   tddy-session-lifecycle       -> tddy-metrics-store         files=  3 items=  3 ['MetricsStore', 'SessionProcessRoots', 'SessionProcessSource']
P297   tddy-session-lifecycle       -> tddy-model-registry        files=  3 items=  1 ['ModelRegistryStore']
P298   tddy-session-lifecycle       -> tddy-projects              files=  4 items=  4 ['project_storage::ProjectData', 'project_storage::effective_integration_base_ref_for_project'
P299   tddy-session-lifecycle       -> tddy-remote-shell          files=  4 items=  3 ['ExecRequest::new', 'RemoteShell', '{ExecOutput,ExecRequest,InteractiveCommand,InteractiveExi
P300   tddy-session-lifecycle       -> tddy-sandbox-runner        files=  5 items=  2 ['ExecuteToolResponse', 'HostRpcHandler']
P302   tddy-session-lifecycle       -> tddy-service               files= 33 items=119 ['ActivityServiceServer::new', 'DemoVmServiceServer', 'SESSION_FILES_SERVICE', 'SessionAgentSe
P303   tddy-session-lifecycle       -> tddy-session-activity      files= 19 items= 35 ['NoSessionDeltaStores', 'TranscriptLine', 'codebase_connection', 'codebase_connection::{Codeb
P304   tddy-session-lifecycle       -> tddy-session-agents        files= 17 items= 26 ['ClosedTurnLoop', 'OpenAgentConversations', 'OpenAgentConversations::new', 'SERVICE_NAME', 'S
P305   tddy-session-lifecycle       -> tddy-session-files         files=  7 items=  7 ['SessionFilesServiceImpl', 'attachment_progress::AttachmentProgressSink', 'context_files::con
P306   tddy-session-lifecycle       -> tddy-session-split         files= 11 items=  8 ['coding_agent_wiring', 'coding_agent_wiring::CodingAgentToolHost', 'service_util::git_remote_
P308   tddy-session-lifecycle       -> tddy-spawn                 files= 10 items= 10 ['brokered_user_runner::BackendUserRunner', 'brokered_user_runner::BackendUserRunner::new', 'o
P309   tddy-session-lifecycle       -> tddy-ssh-key               files=  1 items=  3 ['KeyLifetime::from_config_seconds', 'KeyLoading', 'KeySite::DaemonHost']
P310   tddy-session-lifecycle       -> tddy-subagent-worktree     files=  4 items=  4 ['ConversationId', 'ConversationWorktree', '{ConversationId,ConversationWorktrees,SUBAGENT_WOR
P311   tddy-session-lifecycle       -> tddy-supervisor            files=  2 items=  5 ['SpawnRelayedRequest', 'SpawnedProcess', 'SupervisorError', 'relay', '{SpawnRelayedRequest,Sp
P312   tddy-session-lifecycle       -> tddy-terminal-rpc          files= 11 items= 20 ['RecordedTerminalHistory', 'TerminalSessionServiceImpl', 'TerminalSessionServiceImpl::new', '
P313   tddy-session-lifecycle       -> tddy-tool-engine           files=  4 items= 10 ['EXEC_TOOL_SERVICE', 'project_home_tools::session_offered_catalog_for', 'start_session_args::
P314   tddy-session-lifecycle       -> tddy-work-queue            files=  1 items=  2 ['rpc', 'rpc::{build_pr_stack_entry,WorkQueueHandler,WorkQueueServiceImpl}']
P315   tddy-session-lifecycle       -> tddy-workflow-recipes      files=  1 items=  1 ['approval_policy::supported_workflow_recipe_cli_names']
P316   tddy-session-lifecycle       -> tddy-worktree-service      files= 18 items= 21 ['git_key_gate::GitKeyGate', 'pull_request_view::SessionPullRequests', 'pull_request_view::{pu
P317   tddy-session-split           -> tddy-cli-sessions          files=  6 items=  6 ['cli_session_manager::CliSessionManager', 'cli_session_manager::CliSessionManager::with_launc
P318   tddy-session-split           -> tddy-coding-agent-specs    files=  8 items= 16 ['AgentEnvBase', 'CodingAgentRegistry', 'CodingAgentRegistry::builtin', 'CodingAgentSpec', 'DE
P319   tddy-session-split           -> tddy-core                  files= 16 items= 31 ['BranchWorktreeIntent', 'Changeset', 'Changeset::default', 'GitRemoteSshEnv', 'GitRemoteSshEn
P320   tddy-session-split           -> tddy-daemon-auth           files=  4 items=  3 ['SessionTokens', 'SessionTokens::renew_agent', '{DaemonSigningKey,StandaloneKeyDirectory,SIGN
P321   tddy-session-split           -> tddy-daemon-kernel         files= 15 items= 22 ['agent_tool_sockets::AgentToolSockets', 'config::DaemonConfig', 'daemon_hook_urls', 'daemon_h
P322   tddy-session-split           -> tddy-daemon-sandbox        files=  3 items=  4 ['sandbox_session::sandbox_error_to_status', 'workspace_tool_sandbox::WorkspaceSandboxProvisio
P323   tddy-session-split           -> tddy-discovery             files=  2 items=  4 ['roster::ROSTER_SEED_ENV', 'roster::roster_seed_env', 'roster::roster_seed_from_value', 'suba
P324   tddy-session-split           -> tddy-git                   files=  2 items=  7 ['as_user_branches::detect_default_remote_name_via_shell', 'as_user_branches::list_recent_remo
P325   tddy-session-split           -> tddy-github                files=  3 items=  7 ['AGENT_TOKEN_TTL', 'GitHubUser', 'SESSION_TOKEN_TTL', 'SessionTokenError', 'TokenPrincipal::A
P326   tddy-session-split           -> tddy-host-service          files=  2 items=  3 ['peer_routing::PeerRouting', 'ssh_agent::AgentSocketResolver', 'ssh_agent::WellKnownAgentSock
P327   tddy-session-split           -> tddy-projects              files=  3 items=  5 ['project_storage', 'project_storage::ProjectData', 'project_storage::find_project_on', 'proje
P328   tddy-session-split           -> tddy-remote-shell          files=  3 items=  1 ['RemoteShell']
P329   tddy-session-split           -> tddy-semantic-index        files=  1 items=  3 ['production_embedder', 'semantic_index::run_semantic_index_blocking', 'semantic_index::semant
P330   tddy-session-split           -> tddy-service               files= 16 items= 19 ['proto::session::DeleteSessionRequest', 'proto::session::SplitAgentPlacement', 'proto::sessio
P331   tddy-session-split           -> tddy-session-activity      files=  5 items=  5 ['answer_wait::record_answer_wait_on', 'codebase_connection::CodebaseConnectionWatcher', 'code
P332   tddy-session-split           -> tddy-session-agents        files=  6 items=  5 ['agent_host_callbacks::{AgentHostCallbacks,AgentRoster}', 'agent_roster', 'peer_session_answe
P333   tddy-session-split           -> tddy-session-files         files=  8 items= 13 ['attachment_progress::AttachmentProgressSink', 'attachment_progress::{AttachmentMaterializati
P334   tddy-session-split           -> tddy-spawn                 files=  1 items=  4 ['os_user_shell::OsUserShell', 'os_user_shell::OsUserShell::new', 'supervisor_client::SpawnBac
P335   tddy-session-split           -> tddy-worktree-service      files=  5 items=  7 ['branch_intent::BranchIntentPolicy', 'branch_intent::BranchIntentPolicy::workspace', 'branch_
P336   tddy-session-sync            -> tddy-service               files=  4 items= 14 ['RESERVED_DAEMON_IDENTITY_PREFIX', 'proto::activity::{AgentActivityDeltaChunk,AgentActivityDe
P337   tddy-session-tool-client     -> tddy-core                  files=  1 items=  1 ['spawn_env::env_non_empty']
P338   tddy-session-tool-client     -> tddy-github                files=  1 items=  2 ['AGENT_TOKEN_TTL', 'SessionTokenVerifier::unverified_expiry']
P339   tddy-session-tool-client     -> tddy-service               files=  6 items= 11 ['proto::exec_tools::ExecuteToolChunk', 'proto::exec_tools::ExecuteToolRequest', 'proto::exec_
P340   tddy-session-worktree        -> tddy-changeset             files=  2 items=  2 ['read_session_stack', '{branch_worktree_intent,changeset,session_lifecycle}']
P341   tddy-session-worktree        -> tddy-git                   files=  1 items=  2 ['resolve_default_integration_base_ref', '{resolve_default_integration_base_ref_with_ssh_env,G
P342   tddy-spawn                   -> tddy-core                  files=  2 items=  7 ['LogConfig', 'output::default_tddy_data_dir', 'provider_route_file', 'provider_route_file::PR
P343   tddy-spawn                   -> tddy-daemon-kernel         files=  4 items= 17 ['config::DaemonConfig', 'config::default_spawn_startup_grace_period_ms', 'config::default_spa
P344   tddy-spawn                   -> tddy-remote-shell          files=  2 items=  3 ['ExecRequest::new', 'RemoteShell', '{command_head,run_to_end,stream,ChildOutput,ExecObserver,
P345   tddy-spawn                   -> tddy-supervisor            files=  5 items= 14 ['SessionState::Exited', 'SessionState::Running', 'SupervisorClient', 'proto::supervisor::stre
P346   tddy-ssh-key                 -> tddy-core                  files=  3 items=  2 ['shell_single_quote', 'ssh_exec::shell_single_quote']
P347   tddy-ssh-key                 -> tddy-remote-shell          files=  4 items=  5 ['RemoteShell', 'ShellAddress', 'TDDY_AGENT_LINK', '{ExecRequest,FileMode,RemoteShell,ShellOut
P349   tddy-telegram                -> tddy-daemon-kernel         files=  5 items=  4 ['config::DaemonConfig', 'config::TelegramConfig', 'operator_channel::OperatorChannel', 'opera
P350   tddy-telegram                -> tddy-github                files=  1 items=  4 ['GitHubOAuthProvider', 'GitHubUser', 'StubGitHubProvider', 'StubGitHubProvider::new']
P351   tddy-telegram                -> tddy-service               files=  2 items=  4 ['gen::ModeChanged', 'gen::app_mode_proto', 'gen::app_mode_proto::Variant', 'gen::{AppModeDocu
P352   tddy-telegram-control        -> tddy-coding-agent-specs    files=  4 items=  4 ['CodingAgentRegistry', 'CodingAgentRegistry::empty', 'CodingAgentSpec', '{Capability,CodingAg
P353   tddy-telegram-control        -> tddy-core                  files=  7 items=  8 ['ChangesetWorkflow', 'SessionMetadata::previous_session_id', 'changeset::BranchWorktreeIntent
P354   tddy-telegram-control        -> tddy-daemon-kernel         files=  7 items= 10 ['live_sessions::HeldSessions', 'live_sessions::LiveSessions::none', 'live_sessions::NoHeldSes
P355   tddy-telegram-control        -> tddy-host-service          files=  1 items=  3 ['GithubCli', 'GithubCli::at', 'GithubCli::on_spawn_child_path']
P356   tddy-telegram-control        -> tddy-service               files=  2 items= 12 ['convert::session_document_approval_to_server_message', 'gen::ClarificationQuestionProto', 'g
P357   tddy-telegram-control        -> tddy-session-activity      files=  1 items=  3 ['presenter_observer_task', 'session_notifications::LastDeliveredPerSession', 'session_notific
P358   tddy-telegram-control        -> tddy-session-lifecycle     files= 10 items= 19 ['branch_owner::SessionClaim', 'branch_owner::find_session_owning_branch', 'cli_session_manage
P359   tddy-telegram-control        -> tddy-spawn                 files=  3 items=  7 ['spawn_worker', 'spawner::SpawnResult', 'spawner::{self,SpawnOptions}', 'supervisor_client::S
P360   tddy-telegram-control        -> tddy-telegram              files=  5 items= 13 ['active_elicitation::should_emit_primary_elicitation_keyboard', 'active_elicitation::{ActiveE
P361   tddy-terminal-rpc            -> tddy-daemon-kernel         files=  3 items=  7 ['privilege_drop', 'privilege_drop::CannotBecomeUser', 'privilege_drop::EffectiveIdentity', 'p
P362   tddy-terminal-rpc            -> tddy-service               files=  3 items=  6 ['proto::auth::{ExchangeCodeRequest,ExchangeCodeResponse,GetAuthUrlRequest,GetAuthUrlResponse,
P364   tddy-tool-engine             -> tddy-coding-agent-specs    files=  2 items=  3 ['CodingAgentSpec', 'embedded_spec', 'terminal_keys::named_key_bytes']
P365   tddy-tool-engine             -> tddy-core                  files= 14 items= 24 ['agent_activity::SequencedActivity', 'changeset::WorkItem', 'changeset::WorkQueue', 'changese
P366   tddy-tool-engine             -> tddy-daemon-kernel         files=  1 items=  2 ['agent_notification_limits', 'agent_notification_limits::validate_agent_notification']
P367   tddy-tool-engine             -> tddy-discovery             files=  4 items=  4 ['subagent', 'subagent::ContextLine', 'subagent::GREP_CONTEXT_LINE_CEILING', 'subagent::Permis
P368   tddy-tool-engine             -> tddy-remote-shell          files=  3 items=  8 ['ExecOutput', 'ExecRequest', 'RemoteShell', 'STDERR_TAIL_CHARS', 'SshShell::new', 'command_he
P369   tddy-tool-engine             -> tddy-service               files= 10 items= 15 ['proto::activity::NotificationLevel', 'proto::activity::QuestionAnswer', 'proto::exec_tools::
P370   tddy-tool-engine             -> tddy-worktree-service      files= 29 items= 23 ['base_freshness::BaseFreshness', 'filesystem_space', 'filesystem_space::LOW_FREE_SPACE_BYTES'
P371   tddy-toolcall                -> tddy-session-actions       files=  1 items=  1 ['session_actions']
P372   tddy-tools                   -> tddy-code-restructuring    files=  2 items= 14 ['Position', 'Range', 'SupportRegistry', 'console', 'item_anchor::plan_file_has_item_anchors_o
P373   tddy-tools                   -> tddy-core                  files= 15 items= 33 ['adapters::LaunchAdapters', 'backend::{render_models_json,BackendModel,BackendModels}', 'outp
P374   tddy-tools                   -> tddy-discovery             files= 14 items= 29 ['roster', 'roster::NO_TRANSPORT', 'roster::seed_subagents_or_report', 'subagent::MessageId', 
P375   tddy-tools                   -> tddy-index-daemon          files=  2 items=  3 ['proto::code_index::{AnchorsRequest,ApplyRequest,CheckRequest,ListPlansRequest,LoadPlansReque
P376   tddy-tools                   -> tddy-lsp-executor          files=  3 items=  3 ['lsp_tools::lsp_tool_catalog', 'lsp_tools::lsp_tools_enabled', 'restructure_via_index::IndexR
P377   tddy-tools                   -> tddy-sandbox-runner        files=  1 items=  1 ['connect_uds_channel']
P378   tddy-tools                   -> tddy-service               files= 14 items= 31 ['proto::activity::OwnSshKeyOutcome::Cancelled', 'proto::activity::OwnSshKeyOutcome::Expired',
P379   tddy-tools                   -> tddy-session-activity      files=  2 items=  8 ['antigravity_guard::AntigravityGuardDecision::Allow', 'antigravity_guard::AntigravityGuardDec
P380   tddy-tools                   -> tddy-session-tool-client   files=  6 items=  5 ['SessionExecToolAnswer', 'connect_sandbox_ipc', 'diff_conversation_worktree', 'reset_conversa
P381   tddy-tools                   -> tddy-ssh-key               files=  1 items=  1 ['SshDestination']
P382   tddy-tools                   -> tddy-terminal-rpc          files=  1 items=  3 ['pty_relay', 'pty_relay::PtyRelayConfig', 'pty_relay::run_pty_relay']
P383   tddy-tools                   -> tddy-tool-engine           files=  3 items= 18 ['base_freshness_tools::base_freshness_tool_defs', 'execute_tool_with_env', 'lsp_root_tools::{
P384   tddy-tools                   -> tddy-workflow-recipes      files=  4 items=  4 ['github_pr::{create_pull_request_via_rest_api,update_pull_request_via_rest_api,CreatePullRequ
P385   tddy-tui                     -> tddy-core                  files= 12 items= 35 ['AGENTS_SKILLS_DIR', 'AppMode', 'AppMode::Select', 'ClarificationQuestion', 'CriticalPresente
P386   tddy-vm                      -> tddy-build                 files=  1 items=  5 ['BuildMode::Compile', 'discovery::discover_build_manifests_on', 'executor::{execute_target,Ex
P387   tddy-vm                      -> tddy-build-qemu            files=  1 items=  1 ['QemuPlugin']
P388   tddy-vm                      -> tddy-host-service          files=  2 items=  2 ['derived_hosts::DerivedHostSource', 'host_lifecycle::{HostLifecycle,HostLifecycleCapabilities
P389   tddy-vm                      -> tddy-service               files=  4 items= 11 ['DemoVmServiceServer::new', 'proto::demo_vm::DemoVmService', 'proto::demo_vm::GetDemoVmStatus
P391   tddy-work-queue              -> tddy-core                  files= 24 items= 30 ['WorkflowError', 'WorkflowError::Backend', 'WorkflowError::WriteFailed', 'changeset::GithubPr
P392   tddy-work-queue              -> tddy-git                   files=  5 items=  7 ['GitRemoteSshEnv::ambient', 'checked_out_branch_name', 'detect_default_remote_name', 'local_b
P393   tddy-work-queue              -> tddy-github                files=  9 items=  7 ['pr_api::GithubPrApi', 'pr_api::GithubPrInsightApi', 'pr_api::PrState', 'pr_api::{CheckRun,Ch
P394   tddy-work-queue              -> tddy-github-inbox          files=  4 items=  4 ['PrCommit', '{GithubInbox,InboxError,RepoSlug}', '{GithubInbox,PrCommit,RepoSlug}', '{GithubI
P395   tddy-work-queue              -> tddy-service               files=  4 items= 47 ['proto::work_queue::AddWorkItemRequest', 'proto::work_queue::AddWorkItemResponse', 'proto::wo
P396   tddy-work-queue              -> tddy-session-worktree      files=  2 items=  1 ['base_sync::count_divergence']
P397   tddy-workflow-engine         -> tddy-agent-backend         files=  1 items=  1 ['{backend,SharedBackend}']
P398   tddy-workflow-engine         -> tddy-changeset             files=  1 items=  1 ['{changeset,session_lifecycle}']
P399   tddy-workflow-engine         -> tddy-toolcall              files=  1 items=  1 ['toolcall']
P400   tddy-workflow-recipes        -> tddy-core                  files= 39 items= 61 ['GoalId', 'ParseError', 'ProgressEvent', 'WorkflowRecipe', 'backend::AgentOutputSink', 'backe
P401   tddy-workflow-recipes        -> tddy-github                files=  2 items=  2 ['github_pr', 'github_rest_common']
P402   tddy-worktree-service        -> tddy-core                  files= 11 items= 12 ['SessionMetadata', 'SessionTarget', 'base_sync::{BaseSyncRefs,BranchBaseSync}', 'output::SESS
P403   tddy-worktree-service        -> tddy-daemon-kernel         files=  8 items= 16 ['HOST_DOCUMENT_FRAME_BYTES', 'SessionUserResolver', 'config::DEFAULT_SESSION_ROOM_GIT_TIMEOUT
P404   tddy-worktree-service        -> tddy-github                files=  1 items=  1 ['pr_api::{CheckRun,CheckStatus,PrState}']
P405   tddy-worktree-service        -> tddy-github-inbox          files=  1 items=  1 ['{EventKind,GithubInbox,InboxError,InboxEvent,PrConversation,RepoSlug,RowKey,}']
P406   tddy-worktree-service        -> tddy-projects              files=  2 items=  2 ['project_storage::ProjectData', '{project_provision,project_storage}']
P407   tddy-worktree-service        -> tddy-remote-shell          files=  9 items=  9 ['ExecRequest::new', 'RemoteShell', 'ShellStdin', 'SshShell::new', 'StreamedExec', 'StreamedEx
P408   tddy-worktree-service        -> tddy-service               files= 10 items= 12 ['proto::remote_git::GitServerFrame', 'proto::remote_git::RemoteGitService', 'proto::remote_gi
P409   tddy-worktree-service        -> tddy-ssh-key               files=  2 items=  5 ['KeyOperation', 'KeyOperation::Fetch', 'KeyOperation::Push', 'PromptWait::MidSession', '{KeyO
P410   tddy-zed-extensions          -> tddy-code-restructuring    files=  4 items= 12 ['Fingerprint::of', 'RestructureError::ServerDefect', 'Result', 'backends::ServerBackend', 'ba
P411   tddy-zed-extensions          -> tddy-lsp                   files=  5 items=  7 ['LanguageId', 'LaunchSpec', 'LspError', 'Position', 'Position::at', '{Diagnostic,LanguageId,L
P413   tddy-actions                 -> tddy-task                  files=  3 items=  3 ['TaskHandle', 'TaskRegistry', '{ChannelKind,TaskBody,TaskChannel,TaskContext,TaskHandle,TaskR
P416   tddy-agent-backend           -> tddy-session-store         files=  2 items=  2 ['error', 'error::BackendError']
P417   tddy-agent-launch            -> tddy-actions               files= 11 items= 10 ['testing::a_tool_host', 'tool::ResolvedTool', 'tool::RunSection', 'tool::TemplateParams', 'to
P421   tddy-agent-launch            -> tddy-pty                   files=  1 items=  3 ['ExitCodeInOutput', 'runtime::set_terminal_variables', 'terminal_variables::TERMINAL_VARIABLE
P422   tddy-agent-launch            -> tddy-sandbox               files=  4 items=  9 ['EgressPolicy', 'MountSpec', 'SandboxHandle', 'SandboxPlan', 'SandboxSpec::short_ipc_socket_p
P424   tddy-agent-launch            -> tddy-task                  files= 26 items= 16 ['CancellationToken', 'CancellationToken::new', 'LogLine', 'LogStream::Info', 'TaskContext', '
P426   tddy-bsp                     -> tddy-actions               files=  1 items=  1 ['tool::ProcessToolHost']
P427   tddy-bsp                     -> tddy-task                  files=  1 items=  1 ['TaskRegistry']
P428   tddy-build                   -> tddy-actions               files=  5 items= 11 ['ActionInput', 'ActionSpec', 'ProcessRuntime', 'tool::ResolvedTool', 'tool::TargetBinary', 't
P430   tddy-build                   -> tddy-task                  files=  1 items=  1 ['{TaskHandle,TaskRegistry,TaskStatus}']
P432   tddy-changeset               -> tddy-session-store         files=  1 items=  2 ['error::WorkflowError', '{error,output}']
P434   tddy-cli-sessions            -> tddy-pty                   files=  6 items= 15 ['AdoptedPtySpec', 'DEFAULT_TERM_COLS', 'DEFAULT_TERM_ROWS', 'ExitCodeInOutput', 'PtyEnvBase',
P436   tddy-cli-sessions            -> tddy-task                  files= 10 items= 12 ['ExitReceiver', 'RECORDING_INTERVAL', 'ScreenSnapshot', 'TaskHandle', 'TaskId', 'TaskStatus',
P439   tddy-code-restructuring      -> tddy-git-exec              files=  1 items=  2 ['git_command', 'git_program']
P440   tddy-code-restructuring      -> tddy-task                  files=  1 items=  1 ['TaskRegistry']
P441   tddy-coder                   -> tddy-actions               files=  4 items=  4 ['tool::ProcessToolHost::new', 'tool::TargetBinary', 'tool::ToolHost', 'tool::{ResolvedTool,To
P443   tddy-coder                   -> tddy-pty                   files=  3 items=  9 ['Bytes', 'PtyEnvBase::Inherited', 'PtyReady', 'PtyRegistry', 'PtyRegistry::new', 'PtyRuntime:
P445   tddy-coder                   -> tddy-task                  files=  4 items=  6 ['TaskHandle', 'TaskRegistry', 'TaskRegistry::new', 'TaskStatus::is_terminal', 'TerminalCaptur
P446   tddy-coding-agent-specs      -> tddy-actions               files=  9 items= 15 ['tool::ArgvItem', 'tool::ExtensionOwner', 'tool::NetworkSection::default', 'tool::RunSection'
P449   tddy-core                    -> tddy-session-store         files=  2 items=  2 ['error', 'output']
P455   tddy-daemon-kernel           -> tddy-sandbox               files=  1 items=  2 ['CgroupConfig', 'CgroupConfig::default']
P457   tddy-daemon-kernel           -> tddy-task                  files=  1 items=  1 ['IdleTimeoutTracker']
P460   tddy-daemon-rpc              -> tddy-actions               files=  1 items=  1 ['tool::HomeSection']
P461   tddy-daemon-rpc              -> tddy-fs                    files= 75 items=  3 ['DiskFs', 'Fs', 'FsKind::File']
P462   tddy-daemon-rpc              -> tddy-git-exec              files= 21 items=  2 ['git_command', 'resolved_git_program']
P463   tddy-daemon-rpc              -> tddy-task                  files=  3 items=  3 ['TextGrid', '{GrepQuery,LogLine,LogStream,TaskFilter,TaskHandle,TaskRegistry,TaskState,TaskSt
P464   tddy-daemon-sandbox          -> tddy-actions               files=  7 items= 10 ['tool::{Egress,ResolvedTool}', 'tool::{FileItem,PolicySection,ResolvedTool,SecretItem,ToolDef
P466   tddy-daemon-sandbox          -> tddy-sandbox               files= 11 items= 21 ['CgroupConfig', 'ReadReason::Custom', 'ReadSpec::metadata', 'SandboxHandle', 'SandboxHandle::
P468   tddy-daemon-sandbox          -> tddy-task                  files= 11 items= 31 ['ChannelKind::Combined', 'ChannelKind::Log', 'ChannelKind::Pty', 'ChannelKind::Stderr', 'Chan
P474   tddy-host-roster             -> tddy-task                  files=  3 items=  3 ['TaskRegistry', '{TaskFilter,TaskState}', '{TaskRegistry,TaskRegistryEvent,TaskStatus,LABEL_H
P476   tddy-host-service            -> tddy-task                  files=  4 items=  5 ['IdleTimeoutTracker', 'LoggedProcess', 'TaskRegistry', '{LoggedProcess,Retention,TaskLabels,T
P477   tddy-index-daemon            -> tddy-fs                    files=  1 items=  2 ['DiskFs', 'Fs']
P478   tddy-index-daemon            -> tddy-stdio                 files=  1 items=  1 ['StdioEndpoint::from_process_stdio']
P479   tddy-index-daemon            -> tddy-task                  files=  2 items=  1 ['TaskRegistry']
P482   tddy-lsp                     -> tddy-task                  files=  2 items=  3 ['TaskRegistry', '{ChannelKind,IdleTimeoutTracker,TaskChannel,TaskId,TaskRegistry}', '{TaskBod
P484   tddy-lsp-executor            -> tddy-task                  files=  1 items=  1 ['TaskRegistry']
P488   tddy-model-registry          -> tddy-task                  files=  3 items=  1 ['TaskRegistry']
P490   tddy-presenter               -> tddy-session-store         files=  1 items=  1 ['output']
P493   tddy-pty                     -> tddy-task                  files=  5 items=  6 ['Task', 'TaskChannel', 'TaskStatus', '{TaskBody,TaskChannel,TaskContext,TaskHandle,TaskId,Tas
P497   tddy-sandbox-cgroups         -> tddy-sandbox               files=  1 items= 11 ['CgroupConfig', 'CgroupConfig::default', 'MountSpec::read_write', 'ReadKind', 'ReadSpec', 'Re
P499   tddy-sandbox-darwin          -> tddy-sandbox               files=  2 items= 13 ['MountSpec::read_only', 'MountSpec::read_write', 'ReadKind::Metadata', 'SANDBOX_RUNNER_LOG', 
P500   tddy-sandbox-qemu            -> tddy-fs                    files=  1 items=  1 ['DiskFs']
P501   tddy-sandbox-qemu            -> tddy-sandbox               files=  4 items=  5 ['MountSpec', 'SandboxBuilder::new', 'SandboxHandle', 'SandboxPlan', '{SandboxError,SandboxHan
P502   tddy-sandbox-recipes         -> tddy-actions               files=  1 items=  1 ['tool::{Egress,FileItem,HomeSection,PolicySection,ResolvedTool,RouteGuard,SecretItem,SecretIt
P504   tddy-sandbox-recipes         -> tddy-sandbox               files=  3 items=  7 ['EgressPolicy::Any', 'ReadSpec', 'SandboxError', 'builder::MachPolicy::Names', 'builder::{Mac
P505   tddy-sandbox-runner          -> tddy-fs                    files=  1 items=  1 ['DiskFs']
P506   tddy-sandbox-runner          -> tddy-pty                   files=  1 items=  2 ['strip_resize', 'terminal_writer']
P507   tddy-sandbox-runner          -> tddy-sandbox               files=  2 items=  4 ['EgressPolicy', 'EgressPolicy::to_runner_arg', 'HostPattern::new', '{append_line_on,egress_lo
P508   tddy-sandbox-runner          -> tddy-stdio                 files=  1 items=  2 ['StdioEndpoint::from_duplex', 'StdioEndpoint::from_process_stdio']
P509   tddy-sandbox-runner          -> tddy-task                  files=  1 items=  2 ['TaskRegistry', 'TaskRegistry::new']
P511   tddy-semantic-index          -> tddy-task                  files=  3 items=  6 ['TaskRegistry', 'TaskStatus::Cancelled', 'TaskStatus::Completed', 'TaskStatus::Failed', 'Task
P514   tddy-session-actions         -> tddy-session-store         files=  2 items=  3 ['error::WorkflowError', 'session_actions', '{error,output}']
P515   tddy-session-actions         -> tddy-task                  files=  1 items=  1 ['TaskStatus']
P521   tddy-session-catalog         -> tddy-session-store         files=  5 items=  5 ['session_actions', 'session_actions::ActionSummary', 'session_actions::{ActionListResult,Acti
P522   tddy-session-catalog         -> tddy-task                  files=  2 items=  3 ['TaskBody', '{TaskBody,TaskContext,TaskStatus}', '{TaskHandle,TaskRegistry}']
P525   tddy-session-files           -> tddy-sandbox               files=  6 items= 17 ['CONTEXT_EXCLUDE_GLOBS', 'ContextManifest', 'ContextManifest::of_worktree', 'allow_listed_lin
P526   tddy-session-lifecycle       -> tddy-actions               files=  2 items=  2 ['testing::a_tool_host_with_envs_on', 'tool::ToolHost']
P527   tddy-session-lifecycle       -> tddy-fs                    files= 49 items=  4 ['DiskFs', 'Fs', 'FsKind::Dir', 'write_atomic_with_mode']
P528   tddy-session-lifecycle       -> tddy-git-exec              files=  8 items=  2 ['git_command', 'resolved_git_program']
P529   tddy-session-lifecycle       -> tddy-metrics               files=  5 items=  3 ['DaemonMetrics', 'OsProcesses', 'process_tree::walk']
P530   tddy-session-lifecycle       -> tddy-sandbox               files=  0 items=  0 []
P531   tddy-session-lifecycle       -> tddy-stdio                 files=  2 items=  1 ['framing']
P532   tddy-session-lifecycle       -> tddy-task                  files= 11 items=  7 ['CaptureRecording', 'TaskHandle', 'TaskRegistry', 'TerminalCapture', '{ChannelKind,TaskChanne
P535   tddy-session-split           -> tddy-sandbox               files=  3 items=  5 ['ContextEntry', 'SubagentReplacement', 'managed_codebase_preamble', 'prepend_preamble', 'sha2
P536   tddy-session-split           -> tddy-task                  files=  3 items=  3 ['CancellationToken', 'TaskRegistry', 'TaskStatus']
P537   tddy-session-store           -> tddy-actions               files=  1 items=  1 ['{action_spec_from_session_manifest,ActionSpec,ProcessRuntime,SessionManifestFields,}']
P539   tddy-session-store           -> tddy-task                  files=  1 items=  1 ['{TaskHandle,TaskId,TaskRegistry,TaskStatus}']
P541   tddy-session-sync            -> tddy-git-exec              files=  2 items=  2 ['git_command', 'tokio_git_command']
P542   tddy-session-tool-client     -> tddy-sandbox               files=  1 items=  1 ['session_id_from_env']
P546   tddy-session-worktree        -> tddy-session-store         files=  1 items=  1 ['error::WorkflowError']
P549   tddy-spawn                   -> tddy-task                  files=  2 items=  2 ['TaskStatus', 'child_exit::{exit_channel,ChildExit,ExitReceiver,ExitSender,HolderGone}']
P552   tddy-supervisor              -> tddy-fs                    files= 11 items=  6 ['DiskFs', 'Fs', 'FsKind::Dir', 'FsKind::File', 'FsKind::Socket', 'FsMetadata']
P553   tddy-supervisor              -> tddy-stdio                 files=  2 items=  2 ['StdioEndpoint', '{StdioEndpoint,StdioRpcClient}']
P556   tddy-telegram-control        -> tddy-fs                    files= 11 items=  3 ['DiskFs', 'Fs', 'FsKind::File']
P557   tddy-terminal-rpc            -> tddy-pty                   files=  2 items= 11 ['ExitCodeInOutput', 'PtyEnvBase', 'PtyEnvBase::Inherited', 'PtyExitHook', 'PtyReady', 'PtyReg
P558   tddy-terminal-rpc            -> tddy-task                  files=  5 items= 10 ['CaptureChunk', 'CaptureRecording', 'Task', 'TaskChannel::pty', 'TaskHandle', 'TaskRegistry',
P561   tddy-tool-engine             -> tddy-task                  files=  6 items=  7 ['ChannelKind', 'TaskChannel', 'TaskRegistry', 'TerminalCapture::text_grid', 'TextGrid::bracke
P568   tddy-vm                      -> tddy-task                  files=  3 items= 10 ['TaskBody', 'TaskChannel', 'TaskChannel::output_only', 'TaskContext', 'TaskStatus', 'TaskStat
P572   tddy-workflow-engine         -> tddy-session-store         files=  1 items=  2 ['error', 'error::{ParseError,WorkflowError}']
P577   tddy-worktree-service        -> tddy-task                  files=  2 items=  1 ['IdleTimeoutTracker']
P580   tddy-zed-extensions          -> tddy-session-store         files=  1 items=  1 ['output::default_tddy_data_dir']
P581   tddy-agent-backend           -> tddy-usage                 files=  2 items=  2 ['FieldEq', 'token_accounting']
P582   tddy-agent-launch            -> tddy-process-capture       files=  2 items=  5 ['CaptureRequest', 'CaptureTrigger::StopGraceExpired', 'DEFAULT_TOOL_TIMEOUT', 'capture_proces
P583   tddy-agent-launch            -> tddy-usage                 files=  3 items=  4 ['UsageSection', 'read_usage_context_on', 'write_usage_context', '{write_usage_context_on,Usag
P584   tddy-changeset               -> tddy-graph                 files=  4 items=  2 ['context::Context', 'session::Session']
P585   tddy-coding-agent-specs      -> tddy-usage                 files=  4 items=  4 ['FieldEq', 'UsageSection', 'validate_usage_section', '{FieldEq,FieldPath,PathTemplate,Templat
P586   tddy-coding-subagent         -> tddy-usage                 files=  2 items=  4 ['UsageContext', 'UsageSection', 'account_on', '{UsageContext,UsageSection}']
P587   tddy-core                    -> tddy-log                   files=  0 items=  0 []
P590   tddy-presenter               -> tddy-log                   files=  1 items=  1 ['{redirect_debug_output,resolve_log_defaults}']
P592   tddy-session-activity        -> tddy-usage                 files=  3 items=  4 ['UsageSection', 'gather_session_usage_for_on', 'token_accounting::ConversationRecord', '{acco
P593   tddy-session-agents          -> tddy-usage                 files=  1 items=  6 ['RegisteredConversation', 'UsageContext', 'read_usage_context_on', 'register_conversation_on'
P594   tddy-session-lifecycle       -> tddy-process-capture       files=  1 items=  1 ['{capture_process,CaptureRequest,CaptureTrigger,DEFAULT_TOOL_TIMEOUT}']
P595   tddy-spawn                   -> tddy-usage                 files=  1 items=  2 ['UsageContextFile', 'write_usage_context_on']
P597   tddy-workflow-engine         -> tddy-graph                 files=  3 items= 11 ['context', 'context::Context', 'graph', 'graph::Graph', 'hooks', 'runner', 'session', 'task',
T1     tddy-agent-launch            -> tddy-changeset             files=  1 items=  2 ['changeset::{WorkItem,WorkItemFile,WorkQueue}', 'session_work_queue::SessionWorkQueues']
T4     tddy-daemon-auth             -> tddy-accounts              files=  1 items=  2 ['settle_vault', '{settle_vault,VaultOperation,VaultPassphraseAsker,VaultPassphraseRequest,Vau
T5     tddy-daemon-auth             -> tddy-daemon-livekit        files=  5 items=  2 ['AdvertisedSigningKey', 'room_tokens::room_token_minter']
T6     tddy-daemon-auth             -> tddy-ssh-key               files=  1 items=  1 ['{AskpassOutcome,Passphrase,PromptWait}']
T8     tddy-daemon-rpc              -> tddy-changeset             files= 10 items=  7 ['InitialToolSessionMetadataOpts', 'session_work_queue_files', 'work_queue_fixtures::AStackHos
T9     tddy-daemon-rpc              -> tddy-daemon-livekit        files= 20 items=  7 ['livekit_peer_discovery::LiveKitDiscoveryHandles', 'livekit_peer_discovery::PEER_FORWARD_STRE
T11    tddy-daemon-rpc              -> tddy-lsp                   files=  1 items=  5 ['LanguageId', 'LanguageId::new', 'LaunchSpec', 'LaunchSpec::new', 'LspError']
T12    tddy-daemon-rpc              -> tddy-remote-shell          files=  2 items=  3 ['ExecOutput', '{ExecOutput,InMemoryShell}', '{InMemoryShell,RemoteShell}']
T13    tddy-daemon-rpc              -> tddy-workflow-recipes      files=  1 items=  1 ['approval_policy::supported_workflow_recipe_cli_names']
T14    tddy-daemon-sandbox          -> tddy-coding-agent-specs    files=  1 items=  1 ['claude_tools::workspace_exec_tool_names']
T15    tddy-daemon-sandbox          -> tddy-session-tool-client   files=  2 items=  1 ['dispatch_via_sandbox_ipc']
T18    tddy-host-service            -> tddy-credentials           files=  9 items=  1 ['SecretString']
T21    tddy-lsp-executor            -> tddy-code-restructuring    files=  1 items=  1 ['{LanguageBackend,LanguageSupport,ServerHandle}']
T22    tddy-model-registry          -> tddy-session-lifecycle     files=  1 items=  1 ['agent_list_mapping::agent_allowlist_rows']
T23    tddy-sandbox-darwin          -> tddy-sandbox-recipes       files=  2 items=  1 ['shell_interactive_policy']
T24    tddy-sandbox-darwin          -> tddy-session-tool-client   files=  1 items=  2 ['dispatch_session_tool', 'install_stdio_framing']
T25    tddy-screen-sharing          -> tddy-credential-sync       files=  1 items=  1 ['{Reconciliation,RecordKey,SyncEngine}']
T26    tddy-screen-sharing          -> tddy-livekit               files=  1 items=  1 ['token::DEFAULT_LIVEKIT_JWT_TTL_SECS']
T27    tddy-service                 -> tddy-terminal-rpc          files=  1 items=  1 ['TERMINAL_SESSION_SERVICE']
T28    tddy-service                 -> tddy-workflow-recipes      files=  1 items=  1 ['TddRecipe']
T29    tddy-session-files           -> tddy-livekit               files=  2 items=  1 ['chunking::MAX_CHUNK_FRAME_BYTES']
T30    tddy-session-lifecycle       -> tddy-changeset             files=  7 items=  4 ['tab_roster::{write_tab_roster_on,LaunchNode,TabEntry,TabRoster,START_PROPERTY,}', 'work_queu
T31    tddy-session-lifecycle       -> tddy-daemon-livekit        files=  7 items= 10 ['livekit_peer_discovery::LiveKitDiscoveryHandles', 'livekit_rooms_stream::room_roster_from_co
T32    tddy-session-lifecycle       -> tddy-host-roster           files=  1 items=  3 ['LaunchScriptStore::new', 'START_SCRIPT_NAME', '{AutoHost,DiskProbe,DiskProbeFailure,HostDesc
T33    tddy-session-lifecycle       -> tddy-livekit               files=  2 items=  4 ['client_connect::connect_client', 'room_connector::LiveKitRoomConnector', '{LiveKitParticipan
T34    tddy-session-lifecycle       -> tddy-sandbox-cgroups       files=  4 items=  1 ['unprivileged_userns_available']
T35    tddy-session-lifecycle       -> tddy-session-tool-client   files=  2 items=  4 ['dispatch_session_tool', 'install_stdio_framing', 'session_token::RENEWAL_MARGIN', 'session_t
T37    tddy-spawn                   -> tddy-coder                 files=  1 items=  2 ['config::Config', 'run']
T38    tddy-spawn                   -> tddy-discovery             files=  1 items=  1 ['agent_def::{SpecializedAgentDef,SubagentTool}']
T39    tddy-supervisor              -> tddy-coding-agent-specs    files=  0 items=  0 []
T40    tddy-telegram-control        -> tddy-agent-launch          files=  1 items=  2 ['host_coding_agents::no_coding_agents', 'spec_launch::HostCodingAgents']
T41    tddy-telegram-control        -> tddy-github                files=  1 items=  1 ['{GitHubUser,StubGitHubProvider}']
T42    tddy-telegram-control        -> tddy-projects              files=  3 items=  2 ['project_storage::{AccountAssignment,ProjectData}', 'project_storage::{self,ProjectData}']
T43    tddy-tool-engine             -> tddy-changeset             files=  1 items=  1 ['work_queue_fixtures::{a_stack_host,AStackHost,A_PROJECT}']
T44    tddy-tool-engine             -> tddy-session-lifecycle     files=  1 items=  2 ['tool_engine::ToolOutcome', 'tool_engine::execute_tool']
T45    tddy-tool-engine             -> tddy-work-queue            files=  1 items=  2 ['item_ops::item_links::LinkedSession', 'item_ops::item_links::link_session']
T47    tddy-tools                   -> tddy-coding-agent-specs    files=  1 items=  1 ['claude_tools::workspace_exec_tool_names']
T48    tddy-tools                   -> tddy-github                files=  1 items=  1 ['pr_api::RealGithubPrApi']
T49    tddy-work-queue              -> tddy-changeset             files=  3 items=  4 ['session_work_queue_files', 'work_queue_fixtures::a_stack_session_dir', 'work_queue_fixtures:
T50    tddy-workflow-recipes        -> tddy-changeset             files= 11 items=  5 ['work_queue_fixtures::ASessionDir', 'work_queue_fixtures::a_stack_session_dir', 'work_queue_f
T51    tddy-workflow-recipes        -> tddy-work-queue            files= 12 items= 12 ['assess::{ChildPhase,NodeView,PrLiveStatus}', 'internal_status::derive_internal_status', 'int
T52    tddy-worktree-service        -> tddy-daemon-auth           files=  1 items=  4 ['SessionTokens', 'StandaloneKeyDirectory', 'auth::build_auth_entries', 'build_session_identit
T53    tddy-worktree-service        -> tddy-daemon-livekit        files=  1 items=  1 ['room_tokens::room_token_minter']
T54    tddy-worktree-service        -> tddy-livekit               files=  4 items=  2 ['chunking::MAX_CHUNK_FRAME_BYTES', '{LiveKitParticipant,RoomOptions}']
T55    tddy-worktree-service        -> tddy-session-lifecycle     files=  2 items=  2 ['pty_runtime::ResolvedPtyUser', 'session_reader::DaemonSessionListing']
T58    tddy-coding-subagent         -> tddy-actions               files=  1 items=  1 ['tool::RunSection']
T62    tddy-daemon-rpc              -> tddy-sandbox               files=  4 items=  4 ['SandboxError', 'SandboxHandle', 'SandboxHandle::new', 'format_egress_logs_on']
T66    tddy-telegram-control        -> tddy-actions               files=  1 items=  1 ['tool::ToolHost']
T70    tddy-zed-extensions          -> tddy-task                  files=  2 items=  1 ['TaskRegistry']
T71    tddy-daemon-rpc              -> tddy-process-capture       files=  1 items=  1 ['{read_summary,PS_FILE}']
T72    tddy-presenter               -> tddy-graph                 files=  1 items=  1 ['task::EndTask']
T73    tddy-session-lifecycle       -> tddy-usage                 files=  2 items=  4 ['USAGE_CONTEXT_FILE', 'UsageContextFile', 'read_usage_context_on', 'write_usage_context_on']
T74    tddy-usage                   -> tddy-coding-agent-specs    files=  0 items=  0 []
```
