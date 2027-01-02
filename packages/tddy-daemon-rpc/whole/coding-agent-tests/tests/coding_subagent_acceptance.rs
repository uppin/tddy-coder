//! Acceptance tests: a coding agent as a session subagent, through the daemon's RPCs — listed by
//! `ListSubagents`, attached by `AttachSessionAgent`, launched for `OpenAgentConversation`, prompted
//! by `PromptAgentConversation`, ended by `CancelAgentConversation`.
//!
//! The daemon's `CodingAgentLauncher` is replaced by one that records every launch and starts
//! `tddy-acp-stub`, so what the daemon asked for — the OS user, the worktree, the MCP servers — is
//! observable without root and without a real coding agent.
//!
//! Feature: docs/ft/daemon/session-agent-roster.md § Coding agents

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::StreamExt;
use serial_test::serial;
use tddy_coding_subagent_api::api::{CodingAgentLaunch, CodingAgentLauncher};
use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_core::SessionMetadata;
use tddy_core::{AcpAgentCommand, McpServerSpec};
use tddy_daemon_kernel_config::DaemonConfig;
mod coding_agent_host;
use tddy_daemon_rpc::test_util::TestDaemon;
use tddy_discovery::subagent::{SpecializedModelLoops, SubagentError};
use tddy_rpc::Request;
use tddy_service_interface::proto::catalog::{CatalogService, ListSubagentsRequest, SubagentInfo};
use tddy_service_interface::proto::session_agents_svc::{
    AgentConversationChunk, AttachSessionAgentRequest, CancelAgentConversationRequest,
    CancelAgentConversationResponse, OpenAgentConversationRequest, PromptAgentConversationRequest,
    SessionAgentService as _,
};
use tddy_service_interface::proto::types::AgentKind;
use tddy_session_lifecycle::coding_agent_launcher::DaemonCodingAgentLauncher;
use tddy_session_lifecycle::test_util::{test_host, TEST_TOKEN};

const TURN_DEADLINE: Duration = Duration::from_secs(10);

/// `tddy-acp-stub` in the target directory cargo builds into for this test's profile.
fn stub_agent_path() -> PathBuf {
    let stub = tddy_workspace_bins::workspace_bin("tddy-acp-stub");
    assert!(
        stub.exists(),
        "tddy-acp-stub not built. Run the test with ./test, which builds it"
    );
    stub
}

// ---------------------------------------------------------------------------
// The recording launcher
// ---------------------------------------------------------------------------

/// Records every launch and answers it with `tddy-acp-stub`, scripted and recording into `dir`.
///
/// The MCP servers come from the daemon's own launcher (`DaemonCodingAgentLauncher`), whose tool
/// server is pointed at a fixed `tddy-tools` — so what reaches `session/new` is what production
/// hands a managed agent, not a spec this test made up.
struct RecordingLauncher {
    dir: PathBuf,
    launches: Mutex<Vec<CodingAgentLaunch>>,
    served: Mutex<Vec<McpServerSpec>>,
    daemons_own: DaemonCodingAgentLauncher,
}

/// The `tddy-tools` the daemon's launcher resolves a managed agent's MCP server to.
const TDDY_TOOLS_PATH: &str = "/opt/tddy/bin/tddy-tools";

impl RecordingLauncher {
    fn into(dir: &Path, answers: Vec<serde_json::Value>) -> Arc<Self> {
        std::fs::write(
            dir.join("scenario.json"),
            serde_json::json!({ "responses": answers }).to_string(),
        )
        .expect("write scenario");
        let daemons_own = DaemonCodingAgentLauncher::new(
            tddy_fs_testing::disk_fs(),
            Arc::new(|_| Ok(None)),
            Arc::new(|launch| {
                Ok((
                    PathBuf::from(TDDY_TOOLS_PATH),
                    vec![(
                        "TDDY_REMOTE_SESSION_ID".to_string(),
                        launch.session_id.clone(),
                    )],
                ))
            }),
            tddy_session_lifecycle::test_util::builtin_coding_agents(&tddy_fs_testing::disk_fs()),
        );
        Arc::new(Self {
            dir: dir.to_path_buf(),
            launches: Mutex::new(Vec::new()),
            served: Mutex::new(Vec::new()),
            daemons_own,
        })
    }

    fn launches(&self) -> Vec<CodingAgentLaunch> {
        self.launches.lock().expect("launches").clone()
    }

    fn served(&self) -> Vec<McpServerSpec> {
        self.served.lock().expect("served").clone()
    }

    fn recorded(&self, event: &str) -> Vec<serde_json::Value> {
        let text = std::fs::read_to_string(self.dir.join("record.jsonl")).unwrap_or_default();
        // Only the lines the stub has finished writing: the last one may still be half-written.
        let complete = text.rfind('\n').map_or("", |end| &text[..=end]);
        complete
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("JSON line"))
            .filter(|line| line["event"] == event)
            .collect()
    }
}

#[async_trait::async_trait]
impl CodingAgentLauncher for RecordingLauncher {
    /// What a launcher holding the built-in specs answers: a managed launch's `acp_meta`
    /// withdrawal of its agent's declared `acp.withdraw_native`.
    async fn session_meta_for(
        &self,
        launch: &CodingAgentLaunch,
    ) -> Result<
        Option<serde_json::Map<String, serde_json::Value>>,
        tddy_discovery::subagent::SubagentError,
    > {
        let registry = tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached();
        let Some(spec) = registry.get(&launch.def.harness).filter(|_| launch.managed) else {
            return Ok(None);
        };
        let withdrawn = spec
            .acp()
            .map(|acp| acp.withdraw_native.clone())
            .unwrap_or_default();
        match tddy_coding_agent_specs::slots::acp::acp_withdrawal(spec, &withdrawn)
            .map_err(|e| tddy_discovery::subagent::SubagentError::from(e.to_string()))?
        {
            Some(tddy_coding_agent_specs::slots::acp::AcpWithdrawal::Meta(meta)) => Ok(Some(meta)),
            _ => Ok(None),
        }
    }

    async fn command_for(
        &self,
        launch: &CodingAgentLaunch,
    ) -> Result<AcpAgentCommand, SubagentError> {
        self.launches.lock().expect("launches").push(launch.clone());
        Ok(AcpAgentCommand {
            program: stub_agent_path(),
            args: Vec::new(),
            env: vec![
                (
                    "TDDY_ACP_SCENARIO".to_string(),
                    self.dir.join("scenario.json").display().to_string(),
                ),
                (
                    "TDDY_ACP_STUB_RECORD".to_string(),
                    self.dir.join("record.jsonl").display().to_string(),
                ),
            ],
            cwd: Some(launch.worktree.clone()),
        })
    }

    async fn mcp_servers_for(
        &self,
        launch: &CodingAgentLaunch,
    ) -> Result<Vec<McpServerSpec>, SubagentError> {
        let servers = self.daemons_own.mcp_servers_for(launch).await?;
        self.served.lock().expect("served").extend(servers.clone());
        Ok(servers)
    }
}

// ---------------------------------------------------------------------------
// The session
// ---------------------------------------------------------------------------

/// A daemon serving one session, a harness profile in its `agents/` directory, and the launcher.
struct CodingAgentSession {
    service: TestDaemon,
    session_id: String,
    worktree: PathBuf,
    launcher: Arc<RecordingLauncher>,
    /// Owns the daemon's home, the session and the worktree; dropped with the session.
    _sessions: tempfile::TempDir,
}

struct ASession {
    managed: bool,
    profiles: Vec<(&'static str, &'static str)>,
    model_agents: Vec<&'static str>,
    answers: Vec<serde_json::Value>,
    with_launcher: bool,
}

fn a_session() -> ASession {
    ASession {
        managed: false,
        profiles: vec![("codex-fast", "codex-acp")],
        model_agents: Vec::new(),
        answers: vec![serde_json::json!({ "chunks": ["done"] })],
        with_launcher: true,
    }
}

impl ASession {
    fn managed(mut self) -> Self {
        self.managed = true;
        self
    }

    fn offering(mut self, name: &'static str, harness: &'static str) -> Self {
        self.profiles = vec![(name, harness)];
        self
    }

    fn whose_agent_answers(mut self, answer: serde_json::Value) -> Self {
        self.answers = vec![answer];
        self
    }

    /// And answers its next turn with `answer`. The stub has no answer for a turn it was not scripted.
    fn then_answers(mut self, answer: serde_json::Value) -> Self {
        self.answers.push(answer);
        self
    }

    /// Also offering an OpenAI-loop model agent called `name`.
    fn and_a_model_agent(mut self, name: &'static str) -> Self {
        self.model_agents.push(name);
        self
    }

    /// On a daemon that installed no coding-agent launcher.
    fn on_a_daemon_without_a_launcher(mut self) -> Self {
        self.with_launcher = false;
        self
    }

    fn build(self) -> CodingAgentSession {
        let sessions = tempfile::tempdir().expect("sessions tempdir");
        let agents_dir = sessions.path().join("agents");
        std::fs::create_dir_all(&agents_dir).expect("agents dir");
        for (name, harness) in &self.profiles {
            std::fs::write(
                agents_dir.join(format!("{name}.yaml")),
                format!("name: {name}\nlabel: \"{name}\"\nharness: {harness}\nmodel: stub-model\n"),
            )
            .expect("write profile");
        }
        for name in &self.model_agents {
            std::fs::write(
                agents_dir.join(format!("{name}-model.yaml")),
                format!(
                    "name: {name}\nmodel: qwen2.5-coder:7b\nbase_url: http://localhost:11434\n"
                ),
            )
            .expect("write model agent");
        }
        let worktree = sessions.path().join("worktree");
        std::fs::create_dir_all(&worktree).expect("worktree");
        let session_id = "1780828020298-coding".to_string();
        let session_dir = unified_session_dir_path(sessions.path(), &session_id);
        std::fs::create_dir_all(&session_dir).expect("session dir");
        tddy_core::write_session_metadata_on(
            &tddy_fs_testing::DiskFs,
            &session_dir,
            &a_session_metadata(&session_id, &worktree, self.managed),
        )
        .expect("write session metadata");
        let launcher_dir = sessions.path().join("launcher");
        std::fs::create_dir_all(&launcher_dir).expect("launcher dir");
        let launcher = RecordingLauncher::into(&launcher_dir, self.answers);
        // The host `test_service` builds, with the model loops a model agent's conversation needs.
        let mut host = test_host(
            tddy_fs_testing::disk_fs(),
            sessions.path().to_path_buf(),
            tddy_session_lifecycle_testing::a_host_assembly(),
        )
        .with_model_loops(Arc::new(SpecializedModelLoops));
        if self.with_launcher {
            host = host.with_coding_agent_launcher(
                launcher.clone(),
                coding_agent_host::host_coding_agent_sessions(),
                coding_agent_host::host_headless_files(),
            );
        }
        let service =
            TestDaemon::from_host(host.with_session_tools(tddy_tool_engine::session_tools()));
        service.as_arc().install_sandbox_rpc_bridge();
        CodingAgentSession {
            service,
            session_id,
            worktree,
            launcher,
            _sessions: sessions,
        }
    }
}

impl CodingAgentSession {
    async fn listed(&self, name: &str) -> SubagentInfo {
        self.service
            .list_subagents(Request::direct(ListSubagentsRequest {}))
            .await
            .expect("ListSubagents succeeds")
            .into_inner()
            .subagents
            .into_iter()
            .find(|row| row.name == name)
            .unwrap_or_else(|| panic!("a '{name}' row"))
    }

    async fn attach(
        &self,
        agent_id: &str,
    ) -> Result<
        tddy_service_interface::proto::session_agents_svc::SessionAgentRoster,
        tddy_rpc::Status,
    > {
        self.service
            .session_agents_service()
            .attach_session_agent(Request::direct(AttachSessionAgentRequest {
                session_token: TEST_TOKEN.to_string(),
                session_id: self.session_id.clone(),
                daemon_instance_id: String::new(),
                agent_id: agent_id.to_string(),
                placement: 0,
            }))
            .await
            .map(|r| r.into_inner())
    }

    async fn attached(&self, name: &str) -> String {
        let agent_id = self.listed(name).await.agent_id;
        self.attach(&agent_id).await.expect("attach succeeds");
        agent_id
    }

    async fn open(&self, agent_id: &str) -> String {
        self.try_open(agent_id, "")
            .await
            .expect("opening a coding-agent conversation succeeds")
    }

    /// Open a conversation with `agent_id`, replacing its system prompt unless that is empty.
    async fn try_open(
        &self,
        agent_id: &str,
        system_prompt: &str,
    ) -> Result<String, tddy_rpc::Status> {
        self.service
            .session_agents_service()
            .open_agent_conversation(Request::direct(OpenAgentConversationRequest {
                session_token: TEST_TOKEN.to_string(),
                session_id: self.session_id.clone(),
                daemon_instance_id: String::new(),
                agent_id: agent_id.to_string(),
                conversation_id: String::new(),
                system_prompt: system_prompt.to_string(),
            }))
            .await
            .map(|response| response.into_inner().conversation_id)
    }

    async fn listed_rows(&self) -> Vec<SubagentInfo> {
        self.service
            .list_subagents(Request::direct(ListSubagentsRequest {}))
            .await
            .expect("ListSubagents succeeds")
            .into_inner()
            .subagents
    }

    /// The concatenated content and the final stop reason of one prompt turn.
    async fn prompt(&self, conversation_id: &str, prompt: &str) -> (String, String) {
        let mut stream = self
            .service
            .session_agents_service()
            .prompt_agent_conversation(Request::direct(PromptAgentConversationRequest {
                session_token: TEST_TOKEN.to_string(),
                session_id: self.session_id.clone(),
                daemon_instance_id: String::new(),
                conversation_id: conversation_id.to_string(),
                prompt: prompt.to_string(),
                max_turns: None,
                yield_conditions_json: String::new(),
            }))
            .await
            .expect("prompting succeeds")
            .into_inner();
        let (mut text, mut stop_reason) = (String::new(), String::new());
        while let Some(chunk) = tokio::time::timeout(TURN_DEADLINE, stream.next())
            .await
            .expect("a chunk in time")
        {
            let chunk = chunk.expect("a chunk, not an error");
            text.push_str(&chunk.content_chunk);
            if chunk.last {
                stop_reason = chunk.stop_reason;
                break;
            }
        }
        (text, stop_reason)
    }

    /// Start one prompt turn and hand back its stream, unread.
    async fn begin_prompt(
        &self,
        conversation_id: &str,
        prompt: &str,
    ) -> impl futures_util::Stream<Item = Result<AgentConversationChunk, tddy_rpc::Status>> + Unpin
    {
        self.service
            .session_agents_service()
            .prompt_agent_conversation(Request::direct(PromptAgentConversationRequest {
                session_token: TEST_TOKEN.to_string(),
                session_id: self.session_id.clone(),
                daemon_instance_id: String::new(),
                conversation_id: conversation_id.to_string(),
                prompt: prompt.to_string(),
                max_turns: None,
                yield_conditions_json: String::new(),
            }))
            .await
            .expect("prompting succeeds")
            .into_inner()
    }

    /// Cancel only the running turn of `conversation_id`, asking the daemon to keep the conversation.
    async fn cancel_the_turn(&self, conversation_id: &str) -> CancelAgentConversationResponse {
        self.service
            .session_agents_service()
            .cancel_agent_conversation(Request::direct(CancelAgentConversationRequest {
                session_token: TEST_TOKEN.to_string(),
                session_id: self.session_id.clone(),
                daemon_instance_id: String::new(),
                conversation_id: conversation_id.to_string(),
                keep_conversation: true,
            }))
            .await
            .expect("a turn cancel succeeds")
            .into_inner()
    }

    /// The agent process's pid, as `tddy-acp-stub` recorded it at start-up.
    fn agent_pid(&self) -> u32 {
        self.launcher.recorded("started")[0]["pid"]
            .as_u64()
            .expect("the agent recorded its pid") as u32
    }

    async fn cancel(&self, conversation_id: &str) {
        self.service
            .session_agents_service()
            .cancel_agent_conversation(Request::direct(CancelAgentConversationRequest {
                session_token: TEST_TOKEN.to_string(),
                session_id: self.session_id.clone(),
                daemon_instance_id: String::new(),
                conversation_id: conversation_id.to_string(),
                keep_conversation: false,
            }))
            .await
            .expect("cancel succeeds");
    }
}

fn a_session_metadata(session_id: &str, worktree: &Path, managed: bool) -> SessionMetadata {
    let mut metadata: SessionMetadata = serde_json::from_value(serde_json::json!({
        "session_id": session_id,
        "project_id": "project-with-a-coding-agent",
        "created_at": "2026-10-24T10:00:00Z",
        "updated_at": "2026-10-24T10:00:00Z",
        "status": "active",
        "session_type": "claude-cli",
        "sandbox": true,
    }))
    .expect("session metadata");
    metadata.repo_path = Some(worktree.display().to_string());
    metadata.managed_codebase = managed;
    metadata
}

fn process_is_running(pid: u32) -> bool {
    std::process::Command::new("kill")
        .arg("-0")
        .arg(pid.to_string())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

// ---------------------------------------------------------------------------
// Listing
// ---------------------------------------------------------------------------

#[tokio::test]
#[serial]
async fn an_acp_harness_profile_is_listed_as_a_coding_agent_with_its_harness() {
    // Given
    let session = a_session().offering("codex-fast", "codex-acp").build();

    // When
    let row = session.listed("codex-fast").await;

    // Then
    assert_eq!(row.kind, AgentKind::CodingAgent as i32);
    assert_eq!(row.harness, "codex-acp");
    assert_eq!(row.model, "stub-model");
    assert!(row.agent_id.starts_with("codex-fast@"), "{}", row.agent_id);
}

#[tokio::test]
#[serial]
async fn an_acp_allowed_agent_is_listed_as_a_coding_agent_with_its_default_model() {
    // Given
    let config_dir = tempfile::tempdir().expect("config dir");
    let config_path = config_dir.path().join("daemon.yaml");
    std::fs::write(
        &config_path,
        "allowed_agents:\n  - id: claude-acp\n    label: \"Claude (ACP)\"\n  - id: cursor\n",
    )
    .expect("write config");
    std::fs::write(
        std::path::Path::new(&(config_path))
            .parent()
            .expect("a config directory")
            .join("users.yaml"),
        "- github_user: \"u\"\n  os_user: \"u\"\n",
    )
    .unwrap();
    let config =
        DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &config_path).expect("load config");
    let tddy_home = tempfile::tempdir().expect("tddy home");
    let home = tddy_home.path().to_path_buf();
    let service = TestDaemon::from_host(
        tddy_session_lifecycle::connection_service::DaemonSessionHost::new(
            tddy_fs_testing::disk_fs(),
            config.clone(),
            Arc::new(move |_| Some(home.clone())),
            tddy_home.path().to_path_buf(),
            Arc::new(|_| Some("u".to_string())),
            None,
            tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
            tddy_session_lifecycle::peer_routing::PeerRouting::local_only(&config),
            Arc::new(tddy_daemon_kernel_api::api::operator_channel::NoOperatorChannel),
            Arc::new(
                tddy_session_lifecycle::claude_cli_session::CliSessionManager::new(
                    tddy_fs_testing::disk_fs(),
                ),
            ),
            tddy_agent_launch::host_coding_agents::no_coding_agents(std::sync::Arc::new(
                tddy_actions_testing::a_tool_host(tddy_fs_testing::disk_fs()).build(),
            )),
            tddy_session_lifecycle_testing::a_host_assembly(),
        )
        .with_session_tools(tddy_tool_engine::session_tools())
        .with_harness_profiles(std::sync::Arc::new(
            tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
        ))
        .with_coding_agents(tddy_session_lifecycle::test_util::builtin_coding_agents(
            &tddy_fs_testing::disk_fs(),
        )),
    );

    // When
    let rows = service
        .list_subagents(Request::direct(ListSubagentsRequest {}))
        .await
        .expect("ListSubagents succeeds")
        .into_inner()
        .subagents;

    // Then
    let coding: Vec<&SubagentInfo> = rows
        .iter()
        .filter(|row| row.kind == AgentKind::CodingAgent as i32)
        .collect();
    assert_eq!(coding.len(), 1, "only the ACP id: {rows:?}");
    assert_eq!(coding[0].name, "claude-acp");
    assert_eq!(coding[0].label, "Claude (ACP)");
    assert_eq!(
        coding[0].model,
        tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()
            .get("claude-acp")
            .expect("the claude-acp spec loads")
            .agent
            .models
            .default
    );
}

#[tokio::test]
#[serial]
async fn a_pty_only_harness_profile_is_not_listed() {
    // Given
    let session = a_session().offering("tui-claude", "claude-cli").build();

    // When
    let rows = session.listed_rows().await;

    // Then
    assert!(
        rows.iter().all(|row| row.name != "tui-claude"),
        "a PTY-only harness is not offered: {rows:?}"
    );
}

#[tokio::test]
#[serial]
async fn a_coding_agent_named_like_a_model_agent_is_not_advertised() {
    // Given
    let session = a_session()
        .offering("reviewer", "claude-acp")
        .and_a_model_agent("reviewer")
        .build();

    // When
    let rows = session.listed_rows().await;

    // Then
    let kinds: Vec<i32> = rows
        .iter()
        .filter(|row| row.name == "reviewer")
        .map(|row| row.kind)
        .collect();
    assert_eq!(kinds, [AgentKind::Model as i32], "{rows:?}");
}

// ---------------------------------------------------------------------------
// Attaching
// ---------------------------------------------------------------------------

#[tokio::test]
#[serial]
async fn attaching_a_coding_agent_streams_a_coding_agent_entry() {
    // Given
    let session = a_session().offering("codex-fast", "codex-acp").build();
    let agent_id = session.listed("codex-fast").await.agent_id;

    // When
    let roster = session.attach(&agent_id).await.expect("attach succeeds");

    // Then
    let entry = roster
        .agents
        .iter()
        .find(|entry| entry.agent_id == agent_id)
        .expect("the entry");
    assert_eq!(entry.kind, AgentKind::CodingAgent as i32);
    assert_eq!(entry.harness, "codex-acp");
}

#[tokio::test]
#[serial]
async fn a_managed_session_refuses_a_harness_that_cannot_withdraw_its_native_tools() {
    // Given
    let session = a_session()
        .managed()
        .offering("codex-fast", "codex-acp")
        .build();
    let agent_id = session.listed("codex-fast").await.agent_id;

    // When
    let refusal = session
        .attach(&agent_id)
        .await
        .expect_err("codex-acp cannot be confined");

    // Then
    assert_eq!(refusal.code(), tddy_rpc::Code::FailedPrecondition);
    assert!(
        refusal.message().contains("codex-acp"),
        "names the harness: {}",
        refusal.message()
    );
}

// ---------------------------------------------------------------------------
// Conversations
// ---------------------------------------------------------------------------

#[tokio::test]
#[serial]
async fn opening_a_coding_agent_conversation_launches_it_as_the_session_user_on_the_session_worktree(
) {
    // Given
    let session = a_session().offering("codex-fast", "codex-acp").build();
    let agent_id = session.attached("codex-fast").await;

    // When
    session.open(&agent_id).await;

    // Then
    let launches = session.launcher.launches();
    assert_eq!(launches.len(), 1, "one launch: {launches:?}");
    assert_eq!(launches[0].session_os_user, "testdev");
    assert_eq!(launches[0].worktree, session.worktree);
    assert_eq!(launches[0].def.harness, "codex-acp");
    assert!(!launches[0].managed);
}

/// A managed session with a `claude-acp` coding agent, attached and opened.
async fn a_managed_claude_conversation() -> CodingAgentSession {
    let session = a_session()
        .managed()
        .offering("claude-coder", "claude-acp")
        .build();
    let agent_id = session.attached("claude-coder").await;
    session.open(&agent_id).await;
    session
}

#[tokio::test]
#[serial]
async fn a_managed_session_launches_the_coding_agent_as_managed() {
    // When
    let session = a_managed_claude_conversation().await;

    // Then
    assert!(session.launcher.launches()[0].managed);
}

#[tokio::test]
#[serial]
async fn a_managed_coding_agent_is_handed_the_launchers_tddy_tools_mcp_server() {
    // When
    let session = a_managed_claude_conversation().await;

    // Then
    let served: Vec<(String, PathBuf, Vec<String>)> = session
        .launcher
        .served()
        .into_iter()
        .map(|server| (server.name, server.command, server.args))
        .collect();
    assert_eq!(
        served,
        [(
            "tddy-tools".to_string(),
            PathBuf::from(TDDY_TOOLS_PATH),
            vec!["--mcp".to_string()]
        )]
    );
}

#[tokio::test]
#[serial]
async fn the_launchers_mcp_servers_reach_session_new() {
    // When
    let session = a_managed_claude_conversation().await;

    // Then
    let recorded = session.launcher.recorded("new_session");
    assert_eq!(
        recorded[0]["mcp_servers"],
        serde_json::json!(["tddy-tools"])
    );
}

#[tokio::test]
#[serial]
async fn a_managed_claude_agent_has_its_native_tools_withdrawn_at_session_new() {
    // When
    let session = a_managed_claude_conversation().await;

    // Then
    let recorded = session.launcher.recorded("new_session");
    let withdrawn = recorded[0]["meta"]["claudeCode"]["options"]["disallowedTools"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(
        withdrawn.iter().any(|tool| tool == "Bash"),
        "Bash is withdrawn: {}",
        recorded[0]
    );
}

#[tokio::test]
#[serial]
async fn opening_a_coding_agent_with_a_system_prompt_is_refused() {
    // Given
    let session = a_session().build();
    let agent_id = session.attached("codex-fast").await;

    // When
    let refusal = session
        .try_open(&agent_id, "You are a careful reviewer.")
        .await
        .expect_err("a coding agent keeps its own system prompt");

    // Then
    assert_eq!(refusal.code(), tddy_rpc::Code::InvalidArgument);
    assert!(
        session.launcher.launches().is_empty(),
        "nothing was launched"
    );
}

#[tokio::test]
#[serial]
async fn a_daemon_without_a_launcher_refuses_to_open_a_coding_agent() {
    // Given
    let session = a_session().on_a_daemon_without_a_launcher().build();
    let agent_id = session.attached("codex-fast").await;

    // When
    let refusal = session
        .try_open(&agent_id, "")
        .await
        .expect_err("no launcher, no coding agent");

    // Then
    assert_eq!(refusal.code(), tddy_rpc::Code::FailedPrecondition);
    assert!(
        refusal.message().contains("no coding-agent launcher"),
        "{}",
        refusal.message()
    );
}

#[tokio::test]
#[serial]
async fn a_coding_agent_turn_answers_through_prompt_agent_conversation() {
    // Given
    let session = a_session()
        .whose_agent_answers(serde_json::json!({ "chunks": ["fixed ", "it"] }))
        .build();
    let agent_id = session.attached("codex-fast").await;
    let conversation_id = session.open(&agent_id).await;

    // When
    let (text, stop_reason) = session.prompt(&conversation_id, "Fix the bug").await;

    // Then
    assert_eq!(text, "fixed it");
    assert_eq!(
        stop_reason, "EndTurn",
        "the wire spelling `agent_stop_reason` writes"
    );
}

#[tokio::test]
#[serial]
async fn ending_a_coding_agent_conversation_stops_its_process() {
    // Given
    let session = a_session().build();
    let agent_id = session.attached("codex-fast").await;
    let conversation_id = session.open(&agent_id).await;
    let pid = session.launcher.recorded("started")[0]["pid"]
        .as_u64()
        .expect("the agent recorded its pid") as u32;

    // When
    session.cancel(&conversation_id).await;

    // Then
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while process_is_running(pid) && std::time::Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(!process_is_running(pid), "the agent process {pid} is gone");
}

// ---------------------------------------------------------------------------
// Cancelling a turn
// ---------------------------------------------------------------------------

/// Read `stream` to its final frame: the text it carried and the stop reason it ended with.
async fn read_to_the_end<S>(stream: &mut S) -> (String, String)
where
    S: futures_util::Stream<Item = Result<AgentConversationChunk, tddy_rpc::Status>> + Unpin,
{
    let (mut text, mut stop_reason) = (String::new(), String::new());
    while let Some(chunk) = tokio::time::timeout(TURN_DEADLINE, stream.next())
        .await
        .expect("a chunk in time")
    {
        let chunk = chunk.expect("a chunk, not an error");
        text.push_str(&chunk.content_chunk);
        if chunk.last {
            stop_reason = chunk.stop_reason;
            break;
        }
    }
    (text, stop_reason)
}

/// The file a held turn's agent writes into the worktree as its turn starts, before it holds the turn.
const TURN_STARTED_MARKER: &str = "turn-started";

/// An agent whose turn writes [`TURN_STARTED_MARKER`], then runs until it is cancelled.
fn a_turn_held_until_cancelled() -> serde_json::Value {
    serde_json::json!({
        "chunks": ["working"],
        "write_files": [{ "path": TURN_STARTED_MARKER, "content": "1" }],
        "hold_until_cancel": true,
    })
}

impl CodingAgentSession {
    /// Wait until the agent has started its turn: it has written [`TURN_STARTED_MARKER`].
    async fn the_turn_has_started(&self) {
        let marker = self.worktree.join(TURN_STARTED_MARKER);
        tokio::time::timeout(TURN_DEADLINE, async {
            while !marker.exists() {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("the agent started its turn in time");
    }
}

#[tokio::test]
#[serial]
async fn cancelling_a_coding_agents_turn_keeps_its_conversation_and_its_process() {
    // Given a coding agent whose turn runs until it is cancelled
    let session = a_session()
        .whose_agent_answers(a_turn_held_until_cancelled())
        .build();
    let agent_id = session.attached("codex-fast").await;
    let conversation_id = session.open(&agent_id).await;
    let pid = session.agent_pid();
    let mut turn = session.begin_prompt(&conversation_id, "Fix the bug").await;
    session.the_turn_has_started().await;

    // When the main agent cancels the turn, keeping the conversation
    let response = session.cancel_the_turn(&conversation_id).await;

    // Then the daemon kept it, the turn ended cancelled, and the agent is still running
    assert!(
        response.conversation_kept,
        "a coding agent's conversation is kept: {response:?}"
    );
    let (_, stop_reason) = read_to_the_end(&mut turn).await;
    assert_eq!(stop_reason, "Cancelled");
    assert_eq!(
        session.launcher.recorded("cancel").len(),
        1,
        "the agent was sent session/cancel"
    );
    assert!(
        process_is_running(pid),
        "the agent process {pid} still runs"
    );
}

#[tokio::test]
#[serial]
async fn a_coding_agent_conversation_answers_its_next_prompt_after_its_turn_was_cancelled() {
    // Given a coding agent whose first turn is cancelled
    let session = a_session()
        .whose_agent_answers(a_turn_held_until_cancelled())
        .then_answers(serde_json::json!({ "chunks": ["fixed"] }))
        .build();
    let agent_id = session.attached("codex-fast").await;
    let conversation_id = session.open(&agent_id).await;
    let turn = session.begin_prompt(&conversation_id, "Fix the bug").await;
    session.the_turn_has_started().await;
    session.cancel_the_turn(&conversation_id).await;
    drop(turn);

    // When the conversation is prompted again
    let (text, stop_reason) = session.prompt(&conversation_id, "Try again").await;

    // Then the same conversation answers, in the same agent process
    assert_eq!((text.as_str(), stop_reason.as_str()), ("fixed", "EndTurn"));
    assert_eq!(
        session.launcher.recorded("started").len(),
        1,
        "no second agent was started"
    );
}

#[tokio::test]
#[serial]
async fn cancelling_a_turn_paused_on_a_permission_request_answers_it_cancelled_and_keeps_the_conversation(
) {
    // Given a coding agent turn paused on a permission request it yielded to the main agent
    let session = a_session()
        .whose_agent_answers(serde_json::json!({
            "chunks": ["tests pass"],
            "permission_requests": [{ "title": "Run cargo test" }],
        }))
        .then_answers(serde_json::json!({ "chunks": ["carried on"] }))
        .build();
    let agent_id = session.attached("codex-fast").await;
    let conversation_id = session.open(&agent_id).await;
    let (_, stop_reason) = session.prompt(&conversation_id, "Run the tests").await;
    assert_eq!(stop_reason, "PermissionRequested");

    // When the main agent cancels the turn, keeping the conversation
    let response = session.cancel_the_turn(&conversation_id).await;

    // Then the request was answered cancelled, and the conversation is still open
    assert!(response.conversation_kept, "{response:?}");
    // The stub records the outcome as it receives it, so its line may land just after the response.
    tddy_testing_commons::wait::eventually(
        "the agent to see its request cancelled",
        Duration::from_secs(10),
        || {
            let outcomes = session.launcher.recorded("permission_outcome");
            match outcomes.last().map(|outcome| outcome["outcome"].clone()) {
                Some(outcome) if outcome == serde_json::json!("cancelled") => Ok(()),
                _ => Err(format!("recorded outcomes: {outcomes:?}")),
            }
        },
    )
    .await;
    let (_, next) = session.prompt(&conversation_id, "Carry on").await;
    assert_eq!(next, "EndTurn", "the conversation answers again");
}

#[tokio::test]
#[serial]
async fn cancelling_the_turn_of_a_model_agent_closes_its_conversation_as_before() {
    // Given a conversation with a model-loop agent, which has no turn of its own to cancel
    let session = a_session().and_a_model_agent("explorer").build();
    let agent_id = session.attached("explorer").await;
    let conversation_id = session.open(&agent_id).await;

    // When the main agent asks to cancel only the turn
    let response = session.cancel_the_turn(&conversation_id).await;

    // Then the daemon closed it, and says so
    assert!(!response.conversation_kept, "{response:?}");
}
