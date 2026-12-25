# Initial discovery — refactor(deps): delete 25 dependencies no source file uses (#flat-deps 3/15)

Exploration 1–5 are the streak's whole-work discovery, copied whole.

**Date**: 2026-12-25 · **Base**: master `25277ee5b` · **Streak**: `#flat-deps` (migrate the Rust packages to flat dependencies, docs/dev/guides/flat-dependencies.md)

## Combined conclusions

- **Baseline (Bazel, master `25277ee5b`)**: `//tools/flat-dependencies:guard_test` PASSED, `:lines_test` PASSED (1m35s cold). Allowlist: **661 rows — 592 `P`, 69 `T`**; 115 rows still `waits_for` a crate that the `#bazel-rust-3` stack moves onto Bazel (`#1343` session-lifecycle 56, `#1345` daemon-rpc 45, `#1346` telegram-control 14). **546 rows are visible to the guard today.**
- **Fan-in (visible rows, by target crate)**: `tddy-fs` 66, `tddy-service` 37, `tddy-core` 37, `tddy-task` 29, `tddy-git-exec` 21, `tddy-daemon-kernel` 20, `tddy-github` 15, `tddy-discovery` 13, `tddy-changeset` 13, `tddy-sandbox` 13, `tddy-stdio` 12, … 89 target crates in all.
- **Leaf deep modules** (targets with no outgoing row): `tddy-fs`, `tddy-git-exec`, `tddy-stdio`, `tddy-metrics`, `tddy-automations`. Their interfaces need no other module's interface, so they are tranche 1.
- **Dead edges**: 25 visible rows whose `from` crate never names the `to` crate in any `.rs` file (`grep -rlw <ident>` over `src/`, `tests/`, `api/`) — Bazel `deps`/`dev_deps` (and often a Cargo entry) with no use. Cut by deleting the dependency (lesson 71f). `tddy-coder` → `tddy-build-{buildroot,docker,qemu,rust,typescript}` (P71–P75) have no reference and no `inventory`/`linkme` registration in the plugins; still verify by build + tests that no plugin registry loses an entry.
- **The fs problem is injection, not types.** 750 `DiskFs`/`AsyncFs::new`/`MemFs` sites in dependents' `src/`, 160 `DiskFs` + 26 `MemFs` in their `tests/`. Most crates already have an `*_on(fs, …)` form beside a convenience form that builds `DiskFs` itself (`tddy-task` `CaptureRecording::record_on` / `record`, `tddy-credentials` `create_on` / `create`); cutting a row means deleting the convenience form and making the caller pass the `Fs`. Callers above that are still on a row keep passing `Arc::new(DiskFs)` until their own batch, so the fs batches go **bottom-up by crate depth**.
- **Where the `Fs` trait lives.** A deep module's test may depend on libraries, contracts, interfaces and **libraries for tests** — and a library for tests depends on **libraries and contracts only**. Tests that today use `tddy_fs::DiskFs`/`MemFs` need a test adapter from `tddy-fs-testing` (library for tests), which can only implement a trait that lives in a **contract**. So the trait and its value types (`Fs`, `FsKind`, `FsMetadata`) move to a contract part `packages/tddy-fs/contract` (Cargo `tddy-fs-contract`, crate `tddy_fs_contract`, class `contract`), re-exported by `tddy-fs`; `MemFs` (an in-memory implementation used by tests) and a disk-backed test adapter go to `tddy-fs-testing`. An `:api` (interface) would not work here: a library for tests may not depend on an interface.
- **git-exec**: `git_command()` (20 crates) resolves `TDDY_GIT_BIN`/`PATH` and builds a `std::process::Command`. The same contract-part shape applies: a `GitProgram` value (the resolved program) in `packages/tddy-git-exec/contract`, resolved once by each wiring node through `tddy-git-exec` and passed down; dependents build `Command::new(program.path())` through a contract helper with no env read.
- **stdio**: dependents build `StdioEndpoint::from_duplex` / `from_process_stdio` (11 + 3 sites) and hold `StdioRpcClient`. Same treatment: endpoint/client port in a contract or `:api`, construction at the wiring node.
- **Size (rule 10)**: no tranche-1 node grows a package; the oversized ones it touches (`tddy-code-restructuring` 39,687, `tddy-agent-launch` 34,711, `tddy-git-stub`, `tddy-tool-engine` 11,774, `tddy-session-activity` 11,512, `tddy-host-service` 11,503) get treatment `none`: 0 net lines added beyond signature threading. The size splits stay with [`2026-12-25-flat-dependencies-split-order.md`](../todo/2026-12-25-flat-dependencies-split-order.md).
- **Bazel on this host**: `scripts/bazel-acceptance.sh` / `scripts/flat-dependencies-check.sh` look for `bazel` on a clean PATH without `~/.local/bin`, where it lives here; the streak runs the same commands through a clean-env wrapper (`env -i … ~/.local/bin/bazel --nohome_rc`).

## Exploration 1 — allowlist shape and fan-in

```
rows 661 {'P': 592, 'T': 69} waits_for {None: 546, '#1345': 45, '#1343': 56, '#1346': 14}
visible rows by target: [('tddy-fs', 66), ('tddy-service', 37), ('tddy-core', 37), ('tddy-task', 29), ('tddy-git-exec', 21), ('tddy-daemon-kernel', 20), ('tddy-github', 15), ('tddy-discovery', 13), ('tddy-changeset', 13), ('tddy-sandbox', 13), ('tddy-stdio', 12), ('tddy-coding-agent-specs', 11), ('tddy-remote-shell', 11), ('tddy-build', 10), ('tddy-actions', 10), ('tddy-worktree-service', 9), ('tddy-session-store', 9), ('tddy-credentials', 8), ('tddy-ssh-key', 8), ('tddy-host-service', 8), ('tddy-agent-backend', 8), ('tddy-session-activity', 7), ('tddy-tool-engine', 7), ('tddy-workflow-recipes', 7), ('tddy-usage', 7), ('tddy-daemon-sandbox', 6), ('tddy-git', 6), ('tddy-projects', 6), ('tddy-sandbox-runner', 5), ('tddy-terminal-rpc', 5), ('tddy-livekit', 5), ('tddy-metrics', 5), ('tddy-pty', 5), ('tddy-toolcall', 4), ('tddy-accounts', 4), ('tddy-daemon-auth', 4), ('tddy-session-files', 4), ('tddy-spawn', 4), ('tddy-subagent-worktree', 4), ('tddy-work-queue', 4), ('tddy-lsp', 4), ('tddy-session-worktree', 4), ('tddy-session-tool-client', 4), ('tddy-code-restructuring', 4), ('tddy-sandbox-recipes', 3), ('tddy-build-qemu', 3), ('tddy-session-catalog', 3), ('tddy-graph', 3), ('tddy-cli-sessions', 2), ('tddy-semantic-index', 2), ('tddy-session-agents', 2), ('tddy-build-buildroot', 2), ('tddy-build-docker', 2), ('tddy-build-rust', 2), ('tddy-build-typescript', 2), ('tddy-acp', 2), ('tddy-tui', 2), ('tddy-agent-skills', 2), ('tddy-session-actions', 2), ('tddy-workflow-engine', 2), ('tddy-index-daemon', 2), ('tddy-github-inbox', 2), ('tddy-log', 2), ('tddy-daemon-livekit', 2), ('tddy-host-roster', 1), ('tddy-session-split', 1), ('tddy-bsp', 1), ('tddy-presenter', 1), ('tddy-sandbox-cgroups', 1), ('tddy-sandbox-darwin', 1), ('tddy-sandbox-qemu', 1), ('tddy-vm', 1), ('tddy-code-analysis', 1), ('tddy-zed-extensions', 1), ('tddy-coding-subagent', 1), ('tddy-model-registry', 1), ('tddy-session-sync', 1), ('tddy-supervisor', 1), ('tddy-automations', 1), ('tddy-lsp-executor', 1), ('tddy-process-capture', 1), ('tddy-credential-sync', 1), ('tddy-coder', 1)]
rows by source: [('tddy-session-lifecycle', 53), ('tddy-daemon-rpc', 45), ('tddy-agent-launch', 42), ('tddy-coder', 24), ('tddy-session-split', 23), ('tddy-daemon-sandbox', 19), ('tddy-tools', 19), ('tddy-session-agents', 18), ('tddy-core', 15), ('tddy-session-activity', 15), ('tddy-worktree-service', 15), ('tddy-telegram-control', 14), ('tddy-tool-engine', 14), ('tddy-bsp', 12), ('tddy-cli-sessions', 12), ('tddy-daemon-kernel', 11), ('tddy-host-service', 11), ('tddy-presenter', 11), ('tddy-session-files', 11), ('tddy-daemon-livekit', 10), ('tddy-sandbox-runner', 10), ('tddy-spawn', 10), ('tddy-daemon-auth', 9), ('tddy-host-roster', 9), ('tddy-index-daemon', 9)]
```

## Exploration 2 — items each target crate's dependents use (grep of `<ident>::path` and `use <ident>::{…}`; P rows over src/api, T rows over tests/)

```
## tddy-fs [deep_module] rows=69 api=no
  top items: DiskFs(65), Fs(62), FsKind::File(26), FsKind::Dir(24), Fs::create_dir_all(7), AsyncFs::new(6), FsKind::Symlink(6), Fs::read_to_string(6), Fs::write(6), FsMetadata(4), FsKind::Socket(4), MemFs::new(3), Fs::write_atomic(3), Fs::read(3), AsyncFs(3), MemFs(2), FsKind(2), Fs::exists(2), regular_files_in(2), first_existing_file(2), Fs::remove_file(2), Fs::metadata_follow(2), Fs::canonicalize(2), Fs::set_mode(1), Fs::remove_dir_all(1)
  zero-use rows: ['P569:tddy-work-queue', 'T60:tddy-core']
## tddy-service [deep_module] rows=40 api=no
  top items: proto::session(11), proto::exec_tools(11), proto::activity(7), proto::exec_tools::ExecuteToolResponse(7), proto::session::start_session_event::Event(6), proto::exec_tools::ExecuteToolRequest(6), proto::session::StartSessionRequest(5), acp_replay(5), proto::acp(5), session_activity::ACTIVITY_SERVICE(5), proto::auth(5), proto::session_agents_svc(5), proto::session_agents_svc::SessionAgentRoster(5), proto::session::StartSessionResponse(4), proto::session::StartRemoteCall(4), proto::session::SessionEntry(4), proto::project::ProjectEntry(4), proto::types::HostDocumentScope(4), proto::acp::AcpAgentMessage(4), RESERVED_DAEMON_IDENTITY_PREFIX(4), gen::app_mode_proto::Variant(4), gen(4), proto::project(4), proto::session_files(4), worktree_activity::WORKTREE_ACTIVITY_TOPIC(4)
  zero-use rows: ['P200:tddy-index-daemon', 'P226:tddy-sandbox-darwin']
## tddy-core [deep_module] rows=40 api=no
  top items: read_session_metadata(13), session_lifecycle::unified_session_dir_path(12), output::SESSIONS_SUBDIR(10), SessionMetadata(9), read_changeset(9), changeset(8), write_session_metadata(7), session_lifecycle(7), toolcall(7), WorkflowError(6), SessionTarget(6), agent_activity(6), agent_activity::AgentActivityRecord(6), provider_route::HarnessRoute(5), write_changeset(5), SESSION_METADATA_FILENAME(5), output::default_tddy_data_dir(5), shell_single_quote(5), ActivityEntry(4), ActivityKind(4), ClarificationQuestion(4), PresenterEvent(4), QuestionOption(4), session_metadata::is_orchestrator_role(4), workflow::recipe::WorkflowRecipe(4)
  zero-use rows: ['P100:tddy-daemon-auth', 'P348:tddy-telegram', 'T19:tddy-livekit']
## tddy-task [deep_module] rows=31 api=no
  top items: TaskRegistry(26), TaskStatus(19), TaskHandle(12), TaskBody(11), TaskContext(11), TaskChannel(9), TaskId(8), TerminalCapture(7), ChannelKind(6), LogStream(5), Retention(5), TaskFilter(4), TaskSpec(4), TaskState(4), TaskStatus::Completed(4), CaptureRecording(4), IdleTimeoutTracker(4), LABEL_HOST(4), LogLine(3), TaskRegistryEvent(3), TaskLabels(3), TaskStatus::Cancelled(3), TaskStatus::Failed(3), CancellationToken(2), TaskLog(2)
  zero-use rows: ['T61:tddy-core']
## tddy-daemon-kernel [deep_module] rows=23 api=no
  top items: config::DaemonConfig(14), SessionUserResolver(13), daemon_identity::local_instance_id_for_config(10), user_paths::sessions_base_for_user(9), now_unix_ms(8), live_sessions::LiveSessions(7), config(7), peer_forwarding::CommonRoom(7), user_paths::projects_path_for_user(6), session_notification(6), HOST_DOCUMENT_FRAME_BYTES(6), AgentActivityHub(5), peer_forwarding::PeerRoute(5), daemon_identity(5), user_paths(5), user_paths::home_dir_for_user(4), daemon_hook_urls(4), daemon_identity::local_base_instance_id_for_config(4), privilege_drop(4), live_sessions::HeldSessions(4), peer_forwarding(4), privilege_drop::EffectiveIdentity::current(3), peer_calls::forward_cancel_task(3), agent_tool_sockets::AgentToolSockets(3), privilege_drop::resolve_pty_os_user(3)
  zero-use rows: []
## tddy-git-exec [deep_module] rows=23 api=no
  top items: git_command(20), tokio_git_command(4), git_program(2), GIT_BIN_ENV(1)
  zero-use rows: ['T63:tddy-daemon-sandbox', 'T64:tddy-presenter']
## tddy-github [deep_module] rows=18 api=no
  top items: GitHubUser(9), SessionTokenSigner(6), pr_api(5), AGENT_TOKEN_TTL(4), TokenPrincipal::Agent(4), SessionTokenVerifier(3), GitHubOAuthProvider(3), TokenPrincipal(3), StubGitHubProvider(3), conditional(3), trunk_feed(3), TokenKind::Access(2), TokenPrincipal::Relay(2), StubGitHubProvider::new(2), SessionTokenError(2), TokenKind(2), SESSION_TOKEN_TTL(2), stacks(2), pr_api::PrRef(2), pr_api::PrLookupOutcome(2), pr_api::owner_repo_from_remote_url(2), stacks::GithubStack(2), SessionTokenVerifier::unverified_expiry(2), pr_api::PrState::Open(2), github_rest_common::GITHUB_API_BASE(1)
  zero-use rows: ['T48:tddy-tools']
## tddy-discovery [deep_module] rows=15 api=no
  top items: subagent(7), agent_def::SpecializedAgentDef(5), subagent::SubagentError(4), subagent::PermissionAnswer(4), agent_def(3), subagent::normalize_replaced_tools(3), harness_profile(2), harness_profile::HarnessProfile(2), agent_def::resolve_agent_defs(2), subagent::PermissionAnswering(2), openai::TokenUsage(2), subagent::answer_delivered_while_held(2), roster(2), subagent::CodebaseAccess(2), subagent::SubagentSession(2), subagent::Replacement(2), subagent::validate_replacement(2), subagent::YieldCondition(2), subagent::refuse_blank_system_prompt(2), openai(1), agent_def::default_max_turns(1), warmup::warm_up_agents(1), backend::SpecializedAgentBackend::from_def(1), harness_profile::load_harness_profiles(1), agent_list_mapping(1)
  zero-use rows: []
## tddy-changeset [deep_module] rows=15 api=no
  top items: changeset(5), work_queue_fixtures::write_changeset_with_stack(3), work_queue_fixtures::stack_on_disk(3), agent_activity(2), read_changeset(2), session_lifecycle(2), testing(1), session_participant_metadata::merge_participant_metadata_json(1), session_metadata(1), get_session_for_tag(1), write_changeset_atomic(1), GithubPrStatus(1), pending_question::PendingQuestion(1), agent_activity::ActivityItemNotice(1), agent_activity::ActivityItemNotice::of_record(1), agent_activity::cut_on_a_char_boundary(1), branch_worktree_intent(1), read_session_stack(1), session_work_queue::SessionWorkQueues(1), write_initial_tool_session_metadata(1), InitialToolSessionMetadataOpts(1), tab_roster(1), work_queue_fixtures::a_stack_session_dir(1), work_queue_fixtures::seed_session_stack(1), work_queue_fixtures::ASessionDir(1)
  zero-use rows: ['T2:tddy-coder', 'T43:tddy-tool-engine', 'T46:tddy-tools', 'T49:tddy-work-queue']
## tddy-sandbox [deep_module] rows=15 api=no
  top items: SandboxError(7), SandboxHandle(6), SandboxPlan(5), EgressPolicy(4), MountSpec(4), ReadReason(4), ReadSpec(4), PolicySpec(4), scratch_runner_env(3), SubagentReplacement(3), HostPattern(3), CgroupConfig(3), egress_log_path(3), SandboxSpec(3), SandboxSpec::short_ipc_socket_path(2), format_egress_logs(2), process_jail_env(2), CgroupConfig::default(2), SandboxHandle::new(2), builder(2), SANDBOX_EXEC_STDERR_LOG(2), SANDBOX_EXEC_STDOUT_LOG(2), SecretSpec(2), SymlinkSpec(2), ReadKind(2)
  zero-use rows: ['P565:tddy-tools', 'T56:tddy-agent-backend']
## tddy-coding-agent-specs [deep_module] rows=14 api=no
  top items: CodingAgentRegistry(9), CodingAgentSpec(7), Capability(4), is_no_agent_session_type(4), McpSlot(3), load_agent_registry(3), NO_AGENT_SESSION_TYPE(3), embedded_spec(3), AgentEnvBase(3), Capability::RequiresModel(3), CodingAgentRegistry::builtin_cached(3), CodingAgentRegistry::empty(3), DEFAULT_ANSWER_WAIT_SECS(3), claude_tools::workspace_exec_tool_names(3), slots::McpServerCommand(2), claude_tools(2), slots(2), ToolSlot(2), routed_agent(2), AgentEnvBase::builtin(2), CodingAgentRegistry::builtin(2), Capability::SplitHost(2), slots::render(2), slots::SlotInputs(2), builtin_specs(2)
  zero-use rows: ['T39:tddy-supervisor', 'T74:tddy-usage']
## tddy-remote-shell [deep_module] rows=13 api=no
  top items: RemoteShell(11), ExecRequest(8), ExecOutput(8), ExecRequest::new(6), RemoteShellError(5), StreamedExec(5), ShellAddress(4), InMemoryShell(3), SshShell::new(3), InteractiveExit(3), FileMode(2), scrub_credentials(2), InteractiveCommand(2), command_head(2), StreamedExit(2), SshShell(1), RecordedShell(1), RecordedShell::new(1), RemoteCallSink(1), RemoteCallStart(1), RemoteCallId(1), RemoteCallReport(1), RemoteCallOutcome(1), CoderShell(1), CoderWorkspaceRef::new(1)
  zero-use rows: ['T36:tddy-session-worktree']
## tddy-actions [deep_module] rows=13 api=no
  top items: tool(6), tool::RunSection(3), tool::ProcessToolHost(3), ActionSpec(3), ProcessRuntime(3), tool::ToolHost(3), tool::ResolvedTool(2), testing::a_tool_host(2), OutputKind(2), tool::TargetBinary(2), ActionInput(2), action_spec_from_session_manifest(2), SessionManifestFields(2), tool::ToolRegistry(1), tool::TemplateParams(1), tool::ToolRegistry::from_embedded(1), build_action_fields_to_spec(1), BuildActionFields(1), tool::ToolRegistry::resolve_closure(1), tool::ArgvItem(1), tool::ToolDef(1), tool::render_argv(1), tool::ToolDef::parse(1), tool::Transport::Pty(1), tool::ExtensionOwner(1)
  zero-use rows: ['T59:tddy-core']
## tddy-stdio [deep_module] rows=13 api=no
  top items: StdioEndpoint::from_duplex(11), StdioRpcClient(4), StdioEndpoint::from_process_stdio(3), StdioEndpoint(1)
  zero-use rows: []
## tddy-host-service [deep_module] rows=11 api=no
  top items: peer_routing::PeerRouting(6), ssh_agent::AgentSocketResolver(4), GithubCli(4), ssh_agent::WellKnownAgentSockets(4), host_lifecycle(3), GithubCli::on_spawn_child_path(3), askpass::AskpassEndpoint(2), ssh_agent(2), host_session_service(2), host_session_service::RegisteredSession(2), coder_workspaces::CoderCredentialSource(2), GithubCli::at(2), multi_host::EligibleDaemonSource(2), multi_host::DaemonInstanceId(2), peer_routing(2), multi_host(2), host_registry(2), host_roster_port::RosterCaller(2), host_keypair(2), host_prompts(2), coder_workspaces(1), host_session_service::HOST_SESSION_SERVICE(1), coder_derived_hosts::CoderAccountRef(1), test_util(1), host_registry::HostRegistry(1)
  zero-use rows: []
## tddy-worktree-service [deep_module] rows=11 api=no
  top items: stream::MpscResultStream(8), worktrees(4), worktree_removed_marker::worktree_removal_recorded(3), pull_request_view::SessionPullRequests(3), pull_request_view(3), session_git_ops::run_git_op(3), worktree_files(3), base_freshness::CutBase(2), base_freshness(2), branch_intent::BranchIntentPolicy(2), session_git_ops::SessionGitOpRunner(2), branch_intent::BranchIntentRequest(2), home_worktree(2), worktree_measurement::snapshot_worktree_within(2), branch_owner::find_session_owning_branch(2), target_worktrees::remove_target_worktree(2), branch_intent(2), worktree_files::validate_rel_path_shape(2), worktrees::WorktreeSizeCalculator(2), git_key_gate::GitKeyGate(2), session_target::HomeCaller(2), session_target(2), session_target::SessionTarget(2), session_git_ops::PushIdentity(2), session_git_ops::GitOp(2)
  zero-use rows: []
## tddy-credentials [deep_module] rows=10 api=yes
  top items: SecretString(9), ProviderId(8), AccountId(8), CredentialRecord(7), SessionVaults(7), FIRST_VERSION(6), UnlockThrottle(4), VaultError(4), VaultState(4), CredentialStore(4), SessionVault(2), SecretBytes(1), SessionVault::entries(1), vault(1), SecretString::new(1), Tombstone(1), VaultEntry(1), api(1), PENDING_LOGIN_LIFETIME(1), FREE_WRONG_PASSPHRASES(1), ThrottleStopped(1), Throttled(1), UnlockKey(1), MAX_PASSPHRASE_CHARS(1), MIN_PASSPHRASE_CHARS(1)
  zero-use rows: []
## tddy-ssh-key [deep_module] rows=10 api=no
  top items: AskpassOutcome(4), Passphrase(4), PromptWait(4), KeyOperation(4), SshDestination(4), KeyLoading(3), PromptContext(3), OperatorPassphrase(3), PromptWait::MidSession(3), KeyOperation::Fetch(3), settle_key_for_ssh_host(2), KeyLifetime(2), KeyPrompting(2), KeyLifetime::from_config_seconds(2), KeySite::DaemonHost(2), PromptWait::AtStart(2), PassphraseRequest(2), KeyOperation::TargetConnection(2), SshDestination::of_git_url(2), KeyOperation::Clone(2), KeyOperation::AgentGit(2), KeyOperation::AddProject(2), KeyOperation::Push(2), KeySite(1), KeyLifetime::default(1)
  zero-use rows: []
## tddy-session-activity [deep_module] rows=10 api=no
  top items: session_notification_publishing::resolve_session_label(5), session_notifications::SessionNotificationBus(4), session_watches::SessionWatchStore(3), project_notification_log::ProjectNotificationLog(3), session_reader(3), session_reader::list_sessions_in_dir(3), session_deletion(3), session_notifications(3), answer_wait::record_answer_wait(2), user_sessions_path::username_for_uid(2), hook_decision::question_decision_json_for(2), hook_decision::permission_decision_json(2), TranscriptLine(2), hook_request(2), hook_request::session_status_request(2), hook_request::agent_activity_request(2), session_list_enrichment(2), session_reader::is_pid_alive(2), user_sessions_path::sessions_base_for_user(2), codebase_connection::CodebaseConnectionWatcher(2), service(2), codebase_connection(2), pr_activity::PrWatcher(2), pending_answers::PendingAnswers(2), path_access::PathAccessRequests(2)
  zero-use rows: []
## tddy-build [deep_module] rows=10 api=no
  top items: BuildError(6), plugin(5), proto(5), srcs_to_inputs(5), OutputSpec(4), outputs_to_decls(4), BuildMode::Compile(3), capabilities::BuildMode(3), executor(2), service(2), plugin::PluginRegistry(2), discovery::discover_build_manifests(2), service::build_json(2), lower::lower_target(1), capabilities::resolve_target_metadata(1), proto::BuildAction(1), PluginRegistry(1), OutputKind::Directory(1), service::BuildListQuery(1), service::build_list_json(1), executor::ActionOutcome(1), ActionSandbox(1), graph::BuildGraph(1)
  zero-use rows: []
## tddy-projects [deep_module] rows=9 api=no
  top items: project_storage(8), project_storage::ProjectData(5), project_storage::effective_integration_base_ref_for_project(3), project_storage::read_projects(3), project_storage::find_project(3), project_storage::refuse_if_project_deleted(2), project_provision(2), project_storage::AccountAssignment(1), project_provision::ensure_project_available_from_facilitator(1), project_provision::ensure_project_available_locally(1), project_provision::resolve_remote_git_repo_path(1), ProjectServiceImpl(1), build_project_entry(1), project_storage::main_repo_path_for_host(1), ProjectHandler(1), project_storage::add_project(1), project_storage::refuse_if_deleted(1)
  zero-use rows: []
## tddy-tool-engine [deep_module] rows=9 api=no
  top items: tool_catalog(4), EXEC_TOOL_SERVICE(4), start_session_args(3), work_queue_tools::is_stack_tool(3), execute_tool_with_env(3), project_home_tools::SessionToolRole(2), start_ledger::StartLedger(2), start_ledger(2), execute_tool(2), lsp_root_tools(2), ToolOutcome(2), work_item_git_tools::is_stack_git_tool(2), session_follow::FollowPage(2), work_group_session_tools::is_work_group_session_tool(2), session_follow(2), start_session_args::AgentChoice(2), tool_call_log::ToolCallRecord(2), tool_call_log::append_tool_call(2), start_session_args::StartSessionArgs(2), read_only::project_home_allowed_tools(1), ExecToolServiceImpl(1), build_exec_tool_entry(1), app_debug_tools(1), app_debug_tools::APP_DEBUG_EVAL(1), base_freshness_tools(1)
  zero-use rows: []
## tddy-workflow-recipes [deep_module] rows=9 api=no
  top items: resolve_workflow_recipe_from_cli_name(2), approval_policy::supported_workflow_recipe_cli_names(2), permissions::build_remote_allowlist(1), parse_evaluate_response(1), parse_refactor_response(1), BugfixRecipe(1), TddRecipe(1), writer::read_demo_plan_file(1), workflow_recipe_and_manifest_from_cli_name(1), SessionArtifactManifest(1), writer::EXPLORATION_BASENAME(1), schema(1), schema_manifest(1), github_pr(1)
  zero-use rows: ['T20:tddy-livekit', 'T28:tddy-service']
## tddy-session-store [deep_module] rows=9 api=no
  top items: error(5), output(4), atomic_file(3), error::WorkflowError(3), session_actions(2), error::BackendError(1), session_actions::ActionSummary(1), output::default_tddy_data_dir(1)
  zero-use rows: []
## tddy-daemon-sandbox [deep_module] rows=8 api=no
  top items: workspace_tool_sandbox::WorkspaceSandboxRegistry(3), workspace_tool_sandbox::WorkspaceSandboxProvisioner(3), sandbox_session(2), sandbox_session::SessionScopedResource(2), workspace_tool_sandbox(2), sandbox_session::SandboxSessionManager(2), tab_jails::TabJails(2), tab_jails::TabJailSpawn(2), tab_jails(2), sandbox_session::resolve_tddy_tools_path(1), tool_jail(1), workspace_tool_sandbox::ToolDispatchOutcome::TransportFailed(1), sandbox_session::prepare_context_dir_with_subagent(1), sandbox_session::copy_dir_all(1), sandbox_session::terminate_sandbox_process(1), tool_jail::lower_tool_jail(1), tab_jails::TabJailSpawn::spawn_agent(1), tool_jail::build_tool_jail_plan(1), sandbox_session::spawn_sandbox_plan(1), tool_jail::route_hosts(1), build_action_sandbox::DaemonActionSandbox(1), workspace_tool_sandbox::workspace_sandbox_platform_support(1), workspace_tool_sandbox::RUNNER_PID_FILE(1), workspace_tool_sandbox::WorkspaceSandbox(1), sandbox_session::SandboxSessionManager::new(1)
  zero-use rows: []
## tddy-agent-backend [deep_module] rows=8 api=no
  top items: AcpUpdate(3), McpServerSpec(2), AcpAgentCommand(2), AcpToolStatus(2), backend(2), SharedBackend(2), agent_env::agent_child_env(1), adapters(1), SessionMode(1), provider_route(1), adapters::LaunchAdapters(1), claude_hooks::HookCommandParams(1), cursor_hooks::CURSOR_HOOK_EVENTS(1), build_cursor_hooks_settings(1), antigravity_hooks(1), claude_hooks::session_file::LegacyRelease(1), claude_hooks::session_file(1), claude_hooks(1), muse_hooks(1), build_claude_hooks_settings(1), build_muse_hooks_config_value(1), adapters::AcpHooksAdapters(1), adapters::AdapterRegistry(1), agent_env::TDDY_ENV_PREFIX(1), agent_env::matches_env_pattern(1)
  zero-use rows: ['P229:tddy-sandbox-runner']
## tddy-usage [deep_module] rows=8 api=no
  top items: UsageSection(4), read_usage_context(4), write_usage_context(4), UsageContextFile(4), UsageContext(3), FieldEq(2), USAGE_CONTEXT_FILE(2), account(2), gather_session_usage_for(2), token_accounting(1), validate_usage_section(1), FieldPath(1), PathTemplate(1), TemplateError(1), token_accounting::ConversationRecord(1), RegisteredConversation(1), register_conversation(1), registered_conversations(1)
  zero-use rows: []
## tddy-git [deep_module] rows=7 api=no
  top items: as_user_worktree::check_repo_dir_exists(2), as_user_worktree(2), worktree_path_for_branch(2), as_user_worktree::ensure_home_worktree_via_shell(1), as_user_worktree::read_worktree_head_and_branch_via_shell(1), as_user_branches(1), ssh_exec(1), batch_mode_ssh_command(1), add_worktree_for_existing_branch(1), as_user_branches::detect_default_remote_name_via_shell(1), as_user_branches::list_recent_remote_branches_via_shell(1), local_branch_name(1), slugify_for_branch(1), as_user_worktree::push_branch_via_shell(1), remote_git_command(1), GitRemoteSshEnv::ambient(1), run_bounded_remote_git(1), checked_out_branch_name(1), detect_default_remote_name(1), local_branch_name_for_remote(1)
  zero-use rows: ['P341:tddy-session-worktree', 'T16:tddy-github']
## tddy-spawn [deep_module] rows=7 api=no
  top items: supervisor_client::SpawnBackendChoice::Supervisor(7), supervisor_client::SpawnBackendChoice(6), supervisor_client::SpawnBackendChoice::ForkedWorker(5), spawn_worker(4), spawner(4), brokered_user_runner::BackendUserRunner(4), os_user_shell::OsUserShell(3), spawn_worker::SpawnClient(3), os_user_shell::OsUserShell::new(3), brokered_user_runner::BackendUserRunner::new(3), supervisor_spawn::clone_repo_via_supervisor_with_progress(2), spawner::SpawnResult(2), supervisor_client::connect_supervisor(2), brokered_user_runner::UserRunOutput(2), clone_run::CloneHandle(1), git_progress::GitProgress(1), spawn_worker::WorkerEvent(1), clone_run(1), clone_env::CloneSshEnv(1), supervisor_client(1), child_signal::ToolSignal(1), child_exit::SpawnedTool(1), child_signal(1), child_exit::spawn_tool_via_supervisor(1), child_exit::spawn_tool_as_user(1)
  zero-use rows: []
## tddy-terminal-rpc [deep_module] rows=7 api=no
  top items: TmuxSession(3), bridge::MAIN_TERMINAL_ID(3), session::TerminalSessionStore(3), service::TMUX_KIND(2), session::TerminalSession(2), build_terminal_session_entry(2), bridge::DEFAULT_INITIAL_FRAME_BYTES(2), ControlClaim(2), TerminalControl(2), session(2), login_shell_for(1), service::ControlClaim(1), service::ControlChange(1), pty_runtime::PtyRuntime(1), pty_runtime::PtySpawnSpec(1), session::snapshot_and_subscribe(1), session::TerminalSession::resizable(1), NoRecordedHistory(1), NoMainReattach(1), NoTmux(1), ControlChange(1), TerminalDescriptor(1), TerminalKind(1), TerminalLaunch(1), TerminalRoster(1)
  zero-use rows: ['T27:tddy-service']
## tddy-livekit [deep_module] rows=7 api=no
  top items: LiveKitParticipant(4), chunking::MAX_CHUNK_FRAME_BYTES(3), room_connector::LiveKitRoomConnector(2), ContinualGatheringPolicy::GatherOnce(2), LiveKitRpcClientFactory(2), RpcClient(2), tddy_room_options(2), RoomOptions(2), BroadcastPublisher(1), TokenGenerator::new(1), DEFAULT_LIVEKIT_JWT_TTL_SECS(1), ContinualGatheringPolicy(1), ContinualGatheringPolicy::GatherContinually(1), RpcClient::new_shared(1), room_roster::LiveKitRoomRoster(1), TokenGenerator(1), broadcast::MAX_BROADCAST_PAYLOAD_BYTES(1), spawn_local_participant_metadata_watcher(1), JoinedParticipant::serve(1), LiveKitParticipant::join(1), pin_webrtc_runtime(1), RoomMetadataClient(1), JoinedParticipant(1), RpcService(1), client_connect::connect_client(1)
  zero-use rows: ['T10:tddy-daemon-rpc(w:#1345)', 'T26:tddy-screen-sharing']
## tddy-accounts [deep_module] rows=6 api=no
  top items: VaultOperation(5), VaultPassphraseAsker(4), PROVIDER_GITHUB(3), VaultPassphraseRequest(3), VaultOperation::AgentGithub(2), acting_token(2), AccountStore(2), META_SUBJECT(2), META_SUBJECT_ID(2), settle_vault(2), VaultPromptAbout(2), VaultPrompting(2), endpoints_for(1), preset(1), ProviderAccount(1), META_DEFAULT_FOR(1), AccountsError(1), local_gh(1), default_account_for(1), acting_identity(1), git_identity_of(1), ActingIdentity(1), ActingToken(1), IdentityError(1), LinkedIdentity(1)
  zero-use rows: []
## tddy-daemon-auth [deep_module] rows=6 api=no
  top items: SessionTokens(6), StandaloneKeyDirectory(4), SessionTokens::renew_agent(3), DaemonSigningKey(2), SIGNING_KEY_FILE(2), SessionVaults(1), auth(1), github_pr_credentials(1), UnlockThrottle(1), build_auth_entries_with(1), DaemonSigningKey::load_or_generate(1), SessionTokens::new(1), build_session_identity(1), auth::build_auth_entries(1)
  zero-use rows: []
## tddy-sandbox-runner [deep_module] rows=6 api=no
  top items: HostRpcHandler(3), EgressGuard(2), connect_sandbox_client_uds(2), HostRelayConfig::new(2), run_host_relay(2), NullToolHandler(2), connect_sandbox_client(2), ExecPlan(1), ExecPlanFile(1), HostToolHandler(1), EgressGuard::unrestricted(1), StdioSandboxClient::new(1), run_host_relay_with_rpc(1), HostTerminalEvent(1), HostTerminalEvent::Output(1), HostTerminalEvent::Resized(1), CONVERSATION_WORKTREES_DIR(1), HostRelayConfig(1), NullRpcHandler(1), SessionChannelClient(1), IN_JAIL_TOOL_TIMEOUT(1), run_sandbox_runner(1), SandboxRunnerArgs(1), ExecuteToolResponse(1), connect_uds_channel(1)
  zero-use rows: []
## tddy-session-files [deep_module] rows=6 api=no
  top items: attachment_progress::AttachmentProgressSink(4), svc_materialize_staged_attachment::AttachmentState(2), attachment_prompt(2), context_files::context_globs(2), session_attachment_staging(2), SessionFilesPorts(2), context_files(2), attachment_progress::AttachmentProgressSink::discarding(1), attachment_progress::AttachmentProgressSink::streaming(1), attachment_progress::AttachmentMaterialization(1), attachment_prompt::TARGET_ATTACHMENTS_DIR(1), session_attachments::list_session_attachments_on(1), session_attachments::list_session_attachments(1), session_files(1), host_documents::resolve_host_document(1), session_context_docs::ContextDocKind(1), session_context_docs::context_docs_for_session(1), session_attachments::copy_attachment_into_session(1), session_context_docs::ATTACHMENT_DOC_DESCRIPTION(1), service::OsUserResolver(1), svc_materialize_staged_attachment(1), context_sync(1), host_documents(1), session_attachments(1), session_context_docs(1)
  zero-use rows: []
## tddy-work-queue [deep_module] rows=6 api=no
  top items: item_ops(2), internal_status(2), pr_insight(2), item_ops::sync_node_to_github_pr(2), item_ops::repoint_work_item(2), rpc::WorkQueueHandler(1), pr_insight::pull_number_for_node(1), git_ops::merge_base(1), git_ops::rebase_onto(1), op_journal::WorkQueueOpJournal(1), engine(1), lineage(1), op_journal(1), waves::queue_waves(1), group_session(1), item_ops::groups(1), group_rollup(1), item_ops::item_links::assign_pr(1), item_ops::groups::members_in_order(1), inbox_reads::work_queue_status_view(1), item_ops::item_files(1), item_ops::WorkQueueHome(1), item_ops::item_annotations(1), item_ops::item_links(1), assess::NodeView(1)
  zero-use rows: []
## tddy-session-tool-client [deep_module] rows=6 api=no
  top items: connect_sandbox_ipc(2), dispatch_session_tool(2), session_token::RENEW_AGENT_SESSION_TOKEN_TOOL(1), SessionToolEnvelope(1), detect_session_tool_transport(1), daemon_http_rpc::DaemonHttpRpcClient(1), LiveKitRoomKey(1), livekit_session(1), SessionToolTransport(1), session_id_from_env(1), SessionExecToolAnswer(1), diff_conversation_worktree(1), reset_conversation_worktree(1), sync_conversation_worktree(1), dispatch_via_sandbox_ipc(1), session_token::SESSION_TOKEN_FILE_ENV(1), session_token::RENEWAL_MARGIN(1)
  zero-use rows: []
## tddy-metrics [deep_module] rows=6 api=no
  top items: DaemonMetrics(5), StartResult::Started(1), StartResult::Failed(1), listeners::AGENT_SOCKET(1), ReconnectPhase(1), listeners::LIVEKIT_ROSTER(1), JoinResult(1), LiveKitRoomKind(1), process_tree::ProcessTree(1), process_stats::ProcessStats::sample(1), MetricSample(1), process_tree::ProcessTree::walk(1), process_tree(1)
  zero-use rows: []
## tddy-subagent-worktree [deep_module] rows=5 api=no
  top items: ConversationId(4), ConversationWorktrees(4), ConversationWorktree(3), ResetTarget(2), SyncOutcome(2), WorktreeSync(2), SYNC_NOTICE_PATHS(2), run_in_conversation(2), SUBAGENT_WORKTREES_DIR(2), PullRange(1), WorktreeError(1), FileCounts(1), LineCounts(1), WorktreeChange(1), WORKTREE_CHANGE_KEY(1), WorktreeReset(1), ConversationWorktree::sync_with_caller(1), ToolEffect::of(1), ToolEffect::ReadOnly(1), ConversationId::parse(1)
  zero-use rows: []
## tddy-lsp [deep_module] rows=5 api=no
  top items: LanguageId(4), LaunchSpec(4), LspError(4), Position(3), client::LspClient(2), LspAllowList(2), SpawnObserver(2), LspRegistry(2), registry::workspace_root_for_on(2), LspClient(2), Location(2), SymbolInfo(2), Diagnostic(2), Range(2), Client(1), allowlist::LanguageId(1), registry(1), OperationContext(1), ProcessOutcome(1), ProcessStart(1), ProcessToken(1), client::ExecutedCommand(1), registry::workspace_root_within(1), NotificationEvent(1), NotificationStream(1)
  zero-use rows: ['T11:tddy-daemon-rpc(w:#1345)']
## tddy-code-restructuring [deep_module] rows=5 api=no
  top items: SupportRegistry(4), LanguageSupport(3), ServerHandle(3), LanguageBackend(3), RefactorOp(3), Range(3), Position(3), verify(3), Anchor(2), Plan(2), restructure_cli::step_delta(2), registry::Workspace(2), runner(2), Resolution(2), Result(2), RestructureError(2), runner::Finding(2), item_anchor(2), console(2), runner::apply(1), runner::open_plan_run(1), runner::restore_ledger(1), runner::commit_operation(1), backends::rust::ProgressSink(1), plan_store::PlanKey(1)
  zero-use rows: ['T21:tddy-lsp-executor']
## tddy-session-lifecycle [deep_module] rows=5 api=no
  top items: agent_list_mapping::agent_allowlist_rows(2), cli_session_manager::CliSessionManager(2), session_reader::DaemonSessionListing(2), connection_service::DaemonSessionHost(1), relay_idle::RpcActivity(1), connection_service::launch_ports::LaunchSessions(1), connection_service(1), peer_routing::PeerRouting(1), terminal_session_adapter::DaemonTerminalSessionStore(1), connection_service::PeerRoutedActivity(1), test_util::test_host(1), build_pr_stack_entry(1), DaemonRpcFamilies(1), WorkQueueHandler(1), WorkQueueServiceImpl(1), test_util(1), test_util::TestDaemon(1), test_util::TestDaemon::from_arc(1), test_util::test_service(1), test_util::TEST_TOKEN(1), test_util::TEST_USER(1), test_util::signing_test_host(1), test_util::SignedTestCredentials(1), connection_service::coding_agent_defs_for(1), cli_session_manager::AgentEnd(1)
  zero-use rows: []
## tddy-pty [deep_module] rows=5 api=no
  top items: ExitCodeInOutput(3), PtyRegistry(3), strip_resize(3), PtyReady(3), PtyEnvBase::Inherited(3), PtyEnvBase(2), PtyExitHook(2), DEFAULT_TERM_ROWS(2), DEFAULT_TERM_COLS(2), PtySpawnSpec(2), terminal_variables::TERMINAL_VARIABLES(1), runtime::set_terminal_variables(1), PtyEnvBase::Cleared(1), runtime::DEFAULT_TERM_COLS(1), runtime::DEFAULT_TERM_ROWS(1), runtime::PtyReady(1), AdoptedPtySpec(1), PtyRuntime::adopt_with_exit_hook(1), PtyRegistry::new(1), PtyRuntime::spawn(1), Bytes(1), PtySpawnSpec::session_id(1), PtyRuntime(1), PtyRuntime::spawn_with_exit_hook(1)
  zero-use rows: []
## tddy-toolcall [deep_module] rows=4 api=no
  top items: toolcall(3)
  zero-use rows: ['P97:tddy-core']
## tddy-session-worktree [deep_module] rows=4 api=no
  top items: git_head(1), base_sync::count_divergence(1)
  zero-use rows: ['P96:tddy-core', 'T17:tddy-github']
## tddy-github-inbox [deep_module] rows=4 api=no
  top items: GithubInbox(4), InboxError(4), RepoSlug(4), EventKind(3), RepoReaders(2), InboxEvent(2), PrConversation(2), RowKey(2), paths(1), STACK_POLL_INTERVAL_MS(1), StackWatch(1), InboxSubscription(1), InboxTrunkFeed(1), PrCommit(1)
  zero-use rows: []
## tddy-daemon-livekit [deep_module] rows=4 api=yes
  top items: room_tokens::room_token_minter(3), livekit_peer_discovery::LiveKitDiscoveryHandles(2), peer_routing::peer_routing_over(2), livekit_peer_discovery(1), livekit_peer_discovery::local_instance_id_for_config(1), livekit_peer_discovery::PEER_FORWARD_STREAM_IDLE_TIMEOUT(1), session_room(1), terminal_exposure::LiveKitTerminalExposure::from_config(1), livekit_rooms_stream::room_roster_from_config(1), LiveKitSessionReach(1), LiveKitSplitRooms(1), LIVEKIT_INTEGRATION_ID(1), session_delta_stores::RoomsHostedByThisDaemon(1), session_room::SessionRoomRegistry(1)
  zero-use rows: []
## tddy-cli-sessions [deep_module] rows=3 api=no
  top items: cli_session_manager::pty_handle::PtyHandle(3), cli_session_manager::ExitHook(2), cli_session_manager::CliSessionManager(2), cli_session_manager::main_capture_recording_path(2), cli_session_manager(2), tmux(2), cli_session_manager::MAIN_TERMINAL_ID(2), tmux_location::SharedTmuxLocation(2), tmux::agent_tmux_session_name(2), process_start::process_start(2), tab_roster_store::TabRosterStore(2), cli_session_manager::ReattachSkip(2), session_toolcall::ManagedWorkflow(1), tmux::pane_env(1), cli_session_manager::ReattachOutcome::Reattached(1), session_toolcall::resume_managed_workflow(1), session_toolcall::set_up_managed_workflow(1), cli_session_manager::TmuxRun::with_location(1), cli_session_manager::ClientMain(1), process_start(1), tmux::pane_pid_and_start(1), cli_session_manager::CliSessionManager::new(1), cli_session_manager::SignalRefused(1), cli_session_manager::TDDY_CODER_KIND(1), tmux::kill_tmux_session(1)
  zero-use rows: []
## tddy-host-roster [deep_module] rows=3 api=no
  top items: START_SCRIPT_NAME(2), HostLaunchScript(2), LaunchScriptStore::new(2), HostRoster(2), RosterHostKind(2), LAUNCH_BIN_DIR(1), HostLaunchScriptSet(1), LaunchScriptStore(1), repo_key_for(1), launch_script_sha256(1), LaunchScriptStore::path_in(1), shim_dir_in_worktree(1), tddy_tools_shim(1), TDDY_TOOLS_SHIM_NAME(1), RosterHostKind::Daemon(1), RosterHostKind::Ssh(1), RosterHostKind::Coder(1), RosterHostKind::Vm(1), DiskReading(1), Reachability(1), RosterEntry(1), RosterHostView(1), RosterOrigin(1), AutoHost(1), DiskProbe(1)
  zero-use rows: []
## tddy-sandbox-recipes [deep_module] rows=3 api=no
  top items: homes(1), lower_tools(1), lower_network(1), build_process_plan(1), HostBinaryLibraries(1), ProcessPlanRequest(1), SandboxRecipe(1), build_runner_plan(1), RunnerPlanRequest(1), recipe_from_name(1), lower_files(1), homes::HomeError(1), lower_home(1), lower_policy(1), lower_secrets(1), JailPaths(1), SandboxRecipe::Shell(1), shell_interactive_policy(1)
  zero-use rows: []
## tddy-semantic-index [deep_module] rows=3 api=no
  top items: semantic_index::semantic_index_env(2), production_embedder(1), semantic_index::run_semantic_index_blocking(1)
  zero-use rows: ['P301:tddy-session-lifecycle(w:#1343)']
## tddy-session-agents [deep_module] rows=3 api=no
  top items: agent_roster(3), session_agent_clone::HostedAgentClones(2), peer_session_answer::resolve_worktree_root_for_session(2), seed_codebase(2), agent_host_callbacks(2), peer_session_answer::split_pairing(2), agent_host_callbacks::DaemonSeedCloneClaimant(1), roster_replacement::roster_replacement_pairs(1), agent_host_callbacks::AgentRoster::resolve_specialized_agent_defs(1), agent_host_callbacks::AgentRoster(1), session_agent_inference::SessionAgentInferenceStore(1), seed_codebase::SeedCodebase::of_a_starting_session(1), agent_roster::started_roster_rev(1), peer_session_answer::resolve_exec_tool_worktree(1), session_agent_inference::inferred_activity(1), session_agent_inference::session_agent_status(1), session_agent_status::AgentActivity::to_proto(1), workspace_roster::workspace_roster_admits(1), seed_codebase::SeedCodebase(1), seeded_clone_guard::SeededAgent(1), seed_codebase::SeededAgentClones(1), coding_agent(1), peer_session_answer(1), roster_replacement(1), seeded_clone_guard(1)
  zero-use rows: []
## tddy-build-qemu [deep_module] rows=3 api=no
  top items: QemuPlugin(2)
  zero-use rows: ['P73:tddy-coder']
## tddy-session-catalog [deep_module] rows=3 api=no
  top items: build_catalog_provider(2), BuildCatalogProvider(1), register_build_catalog_provider(1), BuildTargetCatalogEntry(1), CatalogCapabilities(1), BuildTargetSummary(1), SessionCatalog(1), PopulateCatalogTask(1), read::catalog_db_path(1), store::open_pool(1), populate::POPULATE_TASK_KIND(1)
  zero-use rows: ['T3:tddy-core']
## tddy-agent-launch [deep_module] rows=3 api=no
  top items: spec_launch::HostCodingAgents(3), host_coding_agents::no_coding_agents(3), session_vault_settle::SessionVaultSettle(2), conversation_spawn::session_tool_role(2), session_acting_identity(2), terminate_task::StopCause(2), terminate_task::StopCause::Terminate(1), back_channel::native_peer_name_of(1), session_acting_identity::local_gh_github_token(1), session_provider_route::resolve_session_route(1), host_coding_agents::host_coding_agents(1), session_acting_identity::SessionAccountAccess::new(1), session_acting_identity::SessionAccountAccess(1), session_provider_route::routed_agent_on_host(1), placement(1), claude_cli_spawn(1), conversation_spawn(1), conversation_spawn_handler(1), conversation_worktree_op(1), family_proto_bridge(1), hooks_and_urls(1), host_session_socket(1), jail_relaunch(1), launch_ports(1), managed_launch(1)
  zero-use rows: []
## tddy-automations [deep_module] rows=3 api=no
  top items: AutomationStore(2), Action(2), AutomationPatch(2), NewAutomation(2), Trigger(2), AutomationEngine(1), AutomationEngine::new(1), limits::EXCLUDED_EVENT_KINDS(1), Automation(1), AutomationPorts(1), ProjectScope(1), SessionEvent(1), TargetState(1), RunOutcome(1), SkipReason(1), AutomationError(1)
  zero-use rows: []
## tddy-coding-subagent [deep_module] rows=3 api=no
  top items: ApprovalRoutes(3), CodingAgentLauncher(3), CodingAgentDef(3), transport_and_policy_wire_of_spec(2), refuse_unless_registry_confinable(2), transport_of_spec(2), AgentTransport(2), CodingAgentLaunch(2), LaunchedAgent(2), Transport(2), coding_agent_defs_from(1), launcher::close_headless_conversation(1), UsageReading(1), coding_agent_defs_in(1), CodingAgentSession(1), launcher::HEADLESS_DIR(1), no_launch_hooks(1), CONVERSATION_ID_ENV(1), TDDY_TOOLS_MCP_ARG(1), TDDY_TOOLS_SERVER(1), confinable_acp_agents(1), refuse_unless_spec_confinable(1), launcher(1), launcher::claim_headless_conversation_dir(1), launcher::sweep_headless_dirs(1)
  zero-use rows: []
## tddy-index-daemon [deep_module] rows=3 api=no
  top items: proto::code_index(3), proto::tonic_code_index::code_index_service_client::CodeIndexServiceClient(3), serves_workspace(2), host_supports(1), SupportRegistry(1), status(1), proto::code_index::restructure_event::Event(1)
  zero-use rows: []
## tddy-model-registry [deep_module] rows=3 api=no
  top items: ModelRegistryStore(3), registry_agent_def_with_credential(1), registry_agent_defs(1)
  zero-use rows: []
## tddy-process-capture [deep_module] rows=3 api=no
  top items: capture_process(2), CaptureRequest(2), DEFAULT_TOOL_TIMEOUT(2), CaptureReport(1), CaptureTrigger::StopGraceExpired(1), CaptureTrigger(1), read_summary(1), PS_FILE(1)
  zero-use rows: []
## tddy-graph [deep_module] rows=3 api=no
  top items: context::Context(2), session::Session(1), task::Task(1), task(1), graph::Graph(1), task::EndTask(1), context(1), graph(1), hooks(1), runner(1), session(1)
  zero-use rows: ['T72:tddy-presenter']
## tddy-session-split [deep_module] rows=2 api=no
  top items: service_util(2), worktree_cut::WorktreeCut(2), service_util::supervised_shell_for_user(2), service_util::starting_session_metadata(2), workspace_session(2), split_session::colocated_jail_tool_env(1), attached_initial_prompt::attached_initial_prompt(1), split_start::resolve_caller_chosen_session_id(1), service_util::find_registered_project(1), service_util::project_repo_root_for_user(1), worktree_cut::run_worktree_cut(1), service_util::push_new_branch_to_origin_if_requested(1), service_util::index_session_worktree(1), split_ports::SplitSessions(1), service_util::write_initial_changeset(1), split_ports::TokenBearer(1), split_session::NATIVE_FILESYSTEM_TOOLS(1), agent_argv::tddy_tools_mcp_env(1), svc_resolve_tddy_tools_path::resolve_tddy_tools_path(1), split_ports::SplitSessionPointers(1), as_user_project_git::effective_remote_name_for_project_as_user(1), as_user_session_deletion::delete_session_directory_as_user(1), split_start::resolve_split_agent_placement(1), service_util::OrchestratorLink(1), split_session::SplitAgentWiring(1)
  zero-use rows: []
## tddy-build-buildroot [deep_module] rows=2 api=no
  top items: BuildrootPlugin(1)
  zero-use rows: ['P71:tddy-coder']
## tddy-build-docker [deep_module] rows=2 api=no
  top items: DockerPlugin(1)
  zero-use rows: ['P72:tddy-coder']
## tddy-build-rust [deep_module] rows=2 api=no
  top items: RustPlugin(1)
  zero-use rows: ['P74:tddy-coder']
## tddy-build-typescript [deep_module] rows=2 api=no
  top items: TypeScriptPlugin(1)
  zero-use rows: ['P75:tddy-coder']
## tddy-acp [deep_module] rows=2 api=no
  top items: mapping(1), mapping::clarification_permission_options(1), mapping::session_update_to_presenter_event(1), provider_agent(1)
  zero-use rows: []
## tddy-tui [deep_module] rows=2 api=no
  top items: disable_raw_mode(1), run_event_loop(1), run_virtual_tui(1), VIRTUAL_TUI_REPAINT_REQUEST(1)
  zero-use rows: []
## tddy-agent-skills [deep_module] rows=2 api=no
  top items: feature_start_slash(1)
  zero-use rows: ['P91:tddy-core']
## tddy-session-actions [deep_module] rows=2 api=no
  top items: session_actions(1)
  zero-use rows: ['P95:tddy-core']
## tddy-workflow-engine [deep_module] rows=2 api=no
  top items: start_goal_for_session_continue(1), workflow(1), WorkflowEngine(1), WorkflowRecipe(1)
  zero-use rows: []
## tddy-metrics-store [deep_module] rows=2 api=no
  top items: MetricsStore(2), SeriesKind::Gauge(1), SeriesKind::Counter(1), Aggregate(1), SeriesQuery(1), StoreError(1), TimeRange(1), SessionProcessSource(1), SessionProcessRoots(1)
  zero-use rows: []
## tddy-sandbox-cgroups [deep_module] rows=2 api=no
  top items: spawn_plan(1), unprivileged_userns_available(1)
  zero-use rows: []
## tddy-session-sync [deep_module] rows=2 api=no
  top items: mirror::MARKER_FILENAME(1), wip_ref(1), LOCAL_WIP_REF(1), Delta(1), MIRROR_DELTA_SCOPE(1), STREAM_DELTA_METHOD(1), decide_record(1), reassemble(1), ApplyOutcome(1), Mirror(1), MirrorMarker(1), RecordDecision(1)
  zero-use rows: ['P307:tddy-session-lifecycle(w:#1343)']
## tddy-coder [deep_module] rows=2 api=no
  top items: 
  zero-use rows: ['P283:tddy-session-lifecycle(w:#1343)', 'T37:tddy-spawn']
## tddy-supervisor [deep_module] rows=2 api=no
  top items: SupervisorError(2), relay(2), SpawnRelayedRequest(1), SpawnedProcess(1), SERVICE_SOCKET_FD_NAME(1), user_socket_fd_name(1), USER_SOCKET_FD_NAME_PREFIX(1), spawn_broker::USERS_FILE_ENV(1), request(1), SupervisorClient(1), spawn_broker::SUPERVISOR_SOCKET_ENV(1), SessionState::Running(1), SessionState::Exited(1), pty_broker::recv_fd_over_socket(1), SessionState(1), SpawnPtyRequest(1), proto::supervisor::streamed_event::Event(1), proto::supervisor(1)
  zero-use rows: []
## tddy-log [deep_module] rows=2 api=no
  top items: redirect_debug_output(1), resolve_log_defaults(1)
  zero-use rows: ['P587:tddy-core']
## tddy-bsp [deep_module] rows=1 api=no
  top items: plugin_registry(1), register_catalog_provider(1), BspServiceImpl(1), BspServiceImpl::new(1)
  zero-use rows: []
## tddy-presenter [deep_module] rows=1 api=no
  top items: 
  zero-use rows: ['P94:tddy-core']
## tddy-app-debug [deep_module] rows=1 api=no
  top items: AppDebug(1), ToolCall(1), Admitted(1), AuditOutcome(1), Outgoing(1), WindowInfo(1), run_eval(1), EvalCall(1)
  zero-use rows: []
## tddy-sandbox-darwin [deep_module] rows=1 api=no
  top items: spawn_plan(1), detect_allow_read_paths(1)
  zero-use rows: []
## tddy-sandbox-qemu [deep_module] rows=1 api=no
  top items: spawn_plan(1)
  zero-use rows: []
## tddy-vm [deep_module] rows=1 api=no
  top items: RunningVm(1), VmConfig(1), PortForward(1), VmArch::X86_64(1), VmAccel::Tcg(1), VmLogin(1), Vm(1), QemuVm(1)
  zero-use rows: []
## tddy-code-analysis [deep_module] rows=1 api=no
  top items: complexity_cache::cached_file_complexity(1), coverage(1), duplicate_tests::DuplicateAnalysis(1), report(1), AnalysisError(1), Result(1), complexity_cache::InMemoryComplexityCache(1)
  zero-use rows: []
## tddy-zed-extensions [deep_module] rows=1 api=no
  top items: ExtensionSupport(1), InstalledExtensions(1), ExtensionsDir::resolve(1), client_capabilities(1), ExtensionVerify::for_languages(1)
  zero-use rows: []
## tddy-demo-vm-service [deep_module] rows=1 api=no
  top items: activity_hub(1), demo_vm_coordinate_handlers(1), demo_vm_service(1), activity_hub::DemoVmHandle(1)
  zero-use rows: []
## tddy-telegram [deep_module] rows=1 api=no
  top items: sender::TelegramSender(1), telegram_tracked_session::format_inbound_message_traffic_log(1), telegram_tracked_session::log_inbound_telegram_message_body(1), telegram_tracked_session::format_inbound_callback_traffic_log(1), active_elicitation(1), telegram_tracked_session(1), sender(1), active_elicitation::should_emit_primary_elicitation_keyboard(1), elicitation::telegram_elicitation_line_for_mode_changed(1), elicitation::elicitation_signature_for_mode_changed(1), telegram_tracked_session::format_inbound_mode_changed_traffic_log(1), status::TELEGRAM_INTEGRATION_ID(1), telegram_github_link::TelegramGithubMappingStore(1)
  zero-use rows: []
## tddy-lsp-executor [deep_module] rows=1 api=no
  top items: lsp_tools::lsp_tools_enabled(1), restructure_via_index::IndexRestructureExecutor(1), lsp_tools::lsp_tool_catalog(1)
  zero-use rows: []
## tddy-credential-sync [deep_module] rows=1 api=yes
  top items: Reconciliation(1), RecordKey(1), SyncEngine(1)
  zero-use rows: []
```

## Exploration 3 — tddy-fs dependents by crate depth (depth, row, from, DiskFs/AsyncFs::new/MemFs sites in src, in tests)

```
2 P425 tddy-agent-skills 5 0
2 P437 tddy-code-analysis 9 0
2 P451 tddy-credentials 4 4
2 P494 tddy-sandbox 19 1
2 P550 tddy-subagent-worktree 2 0
2 P554 tddy-task 3 6
2 P588 tddy-graph 1 0
2 P589 tddy-log 3 0
2 P596 tddy-usage 8 0
3 P412 tddy-actions 4 0
3 P450 tddy-credential-sync 1 0
3 P481 tddy-lsp 3 0
3 P496 tddy-sandbox-cgroups 5 4
3 P510 tddy-semantic-index 3 3
4 P429 tddy-build 4 0
4 P438 tddy-code-restructuring 75 30
4 P470 tddy-git 3 0
4 P485 tddy-metrics-store 0 9
4 P538 tddy-session-store 9 4
4 P552 tddy-supervisor 13 0
5 P431 tddy-changeset 37 3
5 P520 tddy-session-catalog 2 1
5 P578 tddy-zed-extensions 22 8
6 P513 tddy-session-actions 7 2
6 P544 tddy-session-worktree 2 0
7 P562 tddy-toolcall 7 0
8 P414 tddy-agent-backend 13 1
9 P447 tddy-coding-agent-specs 3 0
9 P571 tddy-workflow-engine 11 0
10 P489 tddy-presenter 4 0
11 T60 tddy-core 0 0
12 P503 tddy-sandbox-recipes 5 0
13 P512 tddy-service 2 0
14 P472 tddy-github 7 0
14 P477 tddy-index-daemon 15 0
14 P480 tddy-livekit 3 0
14 P491 tddy-projects 6 0
14 P540 tddy-session-sync 1 22
15 P483 tddy-lsp-executor 2 0
15 P573 tddy-workflow-recipes 45 13
16 P469 tddy-discovery 10 0
16 P569 tddy-work-queue 0 0
17 P448 tddy-coding-subagent 5 3
17 P453 tddy-daemon-kernel 58 1
18 P452 tddy-daemon-auth 3 1
18 P547 tddy-spawn 12 3
18 P555 tddy-telegram 1 0
18 P575 tddy-worktree-service 24 12
19 P475 tddy-host-service 13 0
19 P559 tddy-tool-engine 11 0
20 P487 tddy-model-registry 1 0
20 P505 tddy-sandbox-runner 2 0
20 P523 tddy-session-files 33 3
20 P567 tddy-vm 21 0
21 P498 tddy-sandbox-darwin 2 0
21 P500 tddy-sandbox-qemu 5 0
21 P518 tddy-session-agents 6 1
22 P465 tddy-daemon-sandbox 14 1
23 P516 tddy-session-activity 12 17
24 P433 tddy-cli-sessions 5 0
24 P442 tddy-coder 35 0
24 P458 tddy-daemon-livekit 9 13
24 P473 tddy-host-roster 0 8
24 P564 tddy-tools 4 0
25 P533 tddy-session-split 7 1
26 P418 tddy-agent-launch 58 13
```

## Exploration 4 — git-exec, stdio, metrics, automations dependents by depth

```
## tddy-git-exec
  2 P495 tddy-sandbox deep_module  src 1 tests 0
  2 P551 tddy-subagent-worktree deep_module  src 1 tests 0
  4 P439 tddy-code-restructuring deep_module  src 10 tests 0
  4 P471 tddy-git deep_module  src 61 tests 0
  5 P579 tddy-zed-extensions deep_module  src 1 tests 0
  6 P545 tddy-session-worktree deep_module  src 18 tests 3
  8 P415 tddy-agent-backend deep_module  src 1 tests 0
  10 T64 tddy-presenter deep_module  src 1 tests 0
  14 P492 tddy-projects deep_module  src 4 tests 0
  14 P541 tddy-session-sync deep_module  src 2 tests 0
  15 P574 tddy-workflow-recipes deep_module  src 6 tests 0
  16 P570 tddy-work-queue deep_module  src 31 tests 8
  18 P548 tddy-spawn deep_module  src 1 tests 0
  18 P576 tddy-worktree-service deep_module  src 25 tests 12
  19 P560 tddy-tool-engine deep_module  src 2 tests 3
  20 P524 tddy-session-files deep_module  src 1 tests 0
  21 P519 tddy-session-agents deep_module  src 2 tests 0
  22 T63 tddy-daemon-sandbox deep_module  src 1 tests 0
  23 P517 tddy-session-activity deep_module  src 1 tests 0
  25 P534 tddy-session-split deep_module  src 1 tests 0
  26 P419 tddy-agent-launch deep_module  src 7 tests 0
  27 P528 tddy-session-lifecycle deep_module #1343 src 7 tests 0
  28 P462 tddy-daemon-rpc deep_module #1345 src 6 tests 8
## tddy-stdio
  4 P553 tddy-supervisor deep_module  src 6 tests 2
  7 P563 tddy-toolcall deep_module  src 3 tests 2
  14 P478 tddy-index-daemon deep_module  src 1 tests 0
  15 P543 tddy-session-tool-client deep_module  src 3 tests 2
  15 T69 tddy-workflow-recipes deep_module  src 0 tests 1
  17 P456 tddy-daemon-kernel deep_module  src 2 tests 0
  20 P508 tddy-sandbox-runner deep_module  src 4 tests 0
  22 P467 tddy-daemon-sandbox deep_module  src 2 tests 1
  24 P435 tddy-cli-sessions deep_module  src 1 tests 0
  24 P444 tddy-coder deep_module  src 6 tests 0
  24 P566 tddy-tools deep_module  src 2 tests 5
  26 P423 tddy-agent-launch deep_module  src 2 tests 0
  27 P531 tddy-session-lifecycle deep_module #1343 src 2 tests 2
## tddy-metrics
  4 P486 tddy-metrics-store deep_module  src 8 tests 5
  4 P591 tddy-process-capture deep_module  src 1 tests 2
  17 P454 tddy-daemon-kernel deep_module  src 4 tests 0
  24 P459 tddy-daemon-livekit deep_module  src 13 tests 0
  26 P420 tddy-agent-launch deep_module  src 3 tests 0
  27 P529 tddy-session-lifecycle deep_module #1343 src 8 tests 0
## tddy-automations
  19 P363 tddy-tool-engine deep_module  src 2 tests 3
  27 P281 tddy-session-lifecycle deep_module #1343 src 3 tests 0
  28 P124 tddy-daemon-rpc deep_module #1345 src 10 tests 5

```

## Exploration 5 — package sizes (lines.py, master 25277ee5b)

```
production    tests  package
     18986    54291  packages/tddy-session-lifecycle  over the limit
     24803    48094  packages/tddy-daemon-rpc  over the limit
     39687    42292  packages/tddy-code-restructuring  over the limit
     34711    20399  packages/tddy-agent-launch  over the limit
      6170    17516  packages/tddy-daemon  over the limit
     15894     1546  packages/tddy-git-stub  over the limit
     11512    15448  packages/tddy-session-activity  over the limit
         0    13399  packages/tddy-integration-tests  over the limit
     11774    10547  packages/tddy-tool-engine  over the limit
     11503     8273  packages/tddy-host-service  over the limit
       284    10741  packages/tddy-tools-cli  over the limit
      6214     9037  packages/tddy-discovery
      6285     8946  packages/tddy-coder
      8694     7548  packages/tddy-workflow-recipes
      8692     6071  packages/tddy-agent-backend
      6351     7700  packages/tddy-tools
      5987     7560  packages/tddy-telegram-control
      3467     7301  packages/tddy-coding-agent-specs
      5827     7193  packages/tddy-worktree-service
      7184     3563  packages/tddy-session-agents
      4743     6748  packages/tddy-index-daemon
      1033     6681  packages/tddy-e2e
      6276     6637  packages/tddy-supervisor
      5670     3987  packages/tddy-daemon-kernel
         0     5605  packages/tddy-livekit-compat-tests
      5591     4828  packages/tddy-vm
      3247     5551  packages/tddy-service
      5517     4564  packages/tddy-daemon-livekit
      5358     4976  packages/tddy-work-queue
      1500     4914  packages/tddy-daemon-auth
      4801     2996  packages/tddy-tui
      4800     3204  packages/tddy-cli-sessions
      4592     4177  packages/tddy-daemon-sandbox
      4437     2511  packages/tddy-session-files
      4215     4218  packages/tddy-changeset
      4112     2665  packages/tddy-spawn
      4078     2358  packages/tddy-session-split
      2371     3829  packages/tddy-accounts
      3733     1379  packages/tddy-presenter
      3537     3266  packages/tddy-github
      3515     3326  packages/tddy-zed-extensions
      2464     3402  packages/tddy-model-registry
      2546     3338  packages/tddy-terminal-rpc
      3004     3174  packages/tddy-task
      3166     1982  packages/tddy-sandbox-app
      2885     2365  packages/tddy-screen-sharing
      1564     2864  packages/tddy-lsp
      2807     1953  packages/tddy-sandbox-runner
      2696     2344  packages/tddy-host-roster
      1607     2635  packages/tddy-coding-subagent
      1054     2578  packages/tddy-session-worktree
      2421     1914  packages/tddy-sandbox
      1379     2404  packages/tddy-subagent-worktree
      2326     1523  packages/tddy-app-debug
      2229     2262  packages/tddy-remote-shell
      2221      958  packages/tddy-livekit
       194     2047  packages/tddy-coder-cli
      1689     2038  packages/tddy-build
       899     2021  packages/tddy-projects
      2018     1557  packages/tddy-git
      1042     1977  packages/tddy-lsp-executor
      1810     1920  packages/tddy-rpc
      1874     1490  packages/tddy-session-tool-client
      1731     1700  packages/tddy-credentials
      1729     1479  packages/tddy-desktop/src-tauri
      1702     1054  packages/tddy-actions
      1330     1673  packages/tddy-session-driver
      1635      813  packages/tddy-code-analysis
      1596     1287  packages/tddy-usage
      1572     1227  packages/tddy-toolcall
      1217     1536  packages/tddy-vm-testkit
      1534     1227  packages/tddy-session-sync
      1462     1125  packages/tddy-workflow-engine
      1152     1429  packages/tddy-vnc
       989     1409  packages/tddy-automations
      1328      850  packages/tddy-ios-emulator
      1235      845  packages/tddy-github-inbox
      1203      691  packages/tddy-fs
       363     1188  packages/tddy-tauri-rpc
      1186      215  packages/tddy-session-store
       399     1185  packages/tddy-sandbox-darwin
      1102      849  packages/tddy-testing-commons
      1061      649  packages/tddy-metrics
      1023      405  packages/tddy-session-actions
      1008      929  packages/tddy-metrics-store
      1005      570  packages/tddy-telegram
       977      180  packages/tddy-codegen
       973      145  packages/tddy-ssh-key
       608      909  packages/tddy-sandbox-recipes
       652      907  packages/tddy-credential-sync
       817      510  packages/tddy-pty
       797      365  packages/tddy-log
       427      786  packages/tddy-rdp
        31      720  packages/tddy-core
       709      480  packages/tddy-bsp
       584      702  packages/tddy-daemon-extensions
       689      492  packages/tddy-room-testkit
       571      685  packages/tddy-session-catalog
       664      455  packages/tddy-remote-git-repo
       627      281  packages/tddy-graph
       403      583  packages/tddy-acp
       570      399  packages/tddy-sandbox-cgroups
       551      145  packages/tddy-screenshare
       528      105  packages/tddy-livekit-screen-capture
       523      332  packages/tddy-tui-testkit
       488      480  packages/tddy-semantic-index
       481      103  packages/tddy-agent-skills
       101      440  packages/tddy-demo-runner
       416      367  packages/tddy-sandbox-qemu
       412        0  packages/tddy-acp-stub
       200      408  packages/tddy-vm-build
       359       74  packages/tddy-connectrpc
       328       68  packages/tddy-fs-testing
       325      298  packages/tddy-stdio
       235      301  packages/tddy-build-rust
       301      297  packages/tddy-process-capture
       289      136  packages/tddy-workflow
       284      187  packages/tddy-livekit-testkit
       267        0  packages/tddy-demo-vm-service
        95      247  packages/tddy-build-buildroot
       244      190  packages/tddy-workspace-bins
       228      158  packages/tddy-limits
        57      215  packages/tddy-build-docker
        93      195  packages/tddy-build-typescript
        80      190  packages/tddy-build-qemu
       189       26  packages/tddy-room-client
        77      187  packages/tddy-sandbox-testkit
       118      145  packages/tddy-git-exec
       142      138  packages/tddy-git-clone
       123      139  packages/tddy-users-file
       138        0  packages/tddy-sandbox-fixtures
        84        0  packages/tddy-credential-sync:api
        75        0  packages/tddy-demo-tui
        74       42  packages/tddy-session-sync-cli
        72       71  packages/tddy-remote-git-repo-cli
        59        0  packages/tddy-screenshare:api
        34       54  packages/tddy-ios-emulator/whole
        52        0  packages/tddy-zed-extensions/tests/fixtures/wasm-ext
        28       50  packages/tddy-askpass
        37        0  packages/tddy-credentials:api
        36        0  packages/tddy-daemon-livekit:api
        35        3  packages/tddy-demo
        16        0  packages/tddy-rdp/whole
        16        0  packages/tddy-vnc/whole
         3        0  packages/tddy-build-rust/examples/workspace/mathapp
         3        0  packages/tddy-build-rust/examples/workspace/mathcore
         3        0  packages/tddy-build-rust/examples/workspace/mathutil
```


## Exploration 6 — n3 dead-edges: its rows

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P569` | `tddy-work-queue` (deep_module) | `tddy-fs` | 5,358 / 4,976 |
| `T60` | `tddy-core` (deep_module) | `tddy-fs` | 31 / 720 |
| `P200` | `tddy-index-daemon` (deep_module) | `tddy-service` | 4,743 / 6,748 |
| `P100` | `tddy-daemon-auth` (deep_module) | `tddy-core` | 1,500 / 4,914 |
| `P348` | `tddy-telegram` (deep_module) | `tddy-core` | 1,005 / 570 |
| `T19` | `tddy-livekit` (deep_module) | `tddy-core` | 2,221 / 958 |
| `T61` | `tddy-core` (deep_module) | `tddy-task` | 31 / 720 |
| `T2` | `tddy-coder` (deep_module) | `tddy-changeset` | 6,285 / 8,946 |
| `T46` | `tddy-tools` (deep_module) | `tddy-changeset` | 6,351 / 7,700 |
| `P565` | `tddy-tools` (deep_module) | `tddy-sandbox` | 6,351 / 7,700 |
| `T56` | `tddy-agent-backend` (deep_module) | `tddy-sandbox` | 8,692 / 6,071 |
| `T39` | `tddy-supervisor` (deep_module) | `tddy-coding-agent-specs` | 6,276 / 6,637 |
| `T74` | `tddy-usage` (deep_module) | `tddy-coding-agent-specs` | 1,596 / 1,287 |
| `T36` | `tddy-session-worktree` (deep_module) | `tddy-remote-shell` | 1,054 / 2,578 |
| `T59` | `tddy-core` (deep_module) | `tddy-actions` | 31 / 720 |
| `T20` | `tddy-livekit` (deep_module) | `tddy-workflow-recipes` | 2,221 / 958 |
| `P229` | `tddy-sandbox-runner` (deep_module) | `tddy-agent-backend` | 2,807 / 1,953 |
| `T16` | `tddy-github` (deep_module) | `tddy-git` | 3,537 / 3,266 |
| `T17` | `tddy-github` (deep_module) | `tddy-session-worktree` | 3,537 / 3,266 |
| `P73` | `tddy-coder` (deep_module) | `tddy-build-qemu` | 6,285 / 8,946 |
| `T3` | `tddy-core` (deep_module) | `tddy-session-catalog` | 31 / 720 |
| `P71` | `tddy-coder` (deep_module) | `tddy-build-buildroot` | 6,285 / 8,946 |
| `P72` | `tddy-coder` (deep_module) | `tddy-build-docker` | 6,285 / 8,946 |
| `P74` | `tddy-coder` (deep_module) | `tddy-build-rust` | 6,285 / 8,946 |
| `P75` | `tddy-coder` (deep_module) | `tddy-build-typescript` | 6,285 / 8,946 |
