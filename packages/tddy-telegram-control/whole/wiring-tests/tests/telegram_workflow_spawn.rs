//! What a Telegram start asks the session-spawn port for, and what the chat is told of the answer.

#[path = "support/in_memory_sender.rs"]
mod in_memory_sender;
#[path = "support/session_ports.rs"]
mod session_ports;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use in_memory_sender::InMemoryTelegramSender;
use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_daemon_kernel::config::{AllowedAgent, DaemonConfig, LiveKitConfig};
use tddy_projects_api::api::ProjectData;
use tddy_spawn::api::session_spawn::{
    SessionSpawnError, SessionSpawnRequest, SessionSpawner, SpawnResult,
};
use tddy_telegram_control::telegram_session_control::{
    TelegramSessionControlHarness, TelegramWorkflowSpawn,
};

const OPERATOR_CHAT: i64 = 424_242;
const SESSION_ID: &str = "019d6392-3cff-0001-aaaa-0000000000a1";
const THE_ONLY_PROJECT: usize = 0;
const THE_ONLY_AGENT: usize = 0;

/// What one request to the port asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Asked {
    project_id: Option<String>,
    agent: Option<String>,
    recipe: Option<String>,
    new_session_id: Option<String>,
}

/// Records each request, and answers it with a started session or with `refusal`.
struct ARecordingSpawner {
    refusal: Option<&'static str>,
    asked: Mutex<Vec<Asked>>,
}

#[async_trait]
impl SessionSpawner for ARecordingSpawner {
    async fn spawn_session(
        &self,
        request: SessionSpawnRequest<'_>,
    ) -> Result<SpawnResult, SessionSpawnError> {
        let options = request.options;
        self.asked.lock().unwrap().push(Asked {
            project_id: options.project_id.map(str::to_string),
            agent: options.agent.map(str::to_string),
            recipe: options.recipe.map(str::to_string),
            new_session_id: options.new_session_id.map(str::to_string),
        });
        match self.refusal {
            Some(refusal) => Err(SessionSpawnError::Failed(anyhow::anyhow!(refusal))),
            None => Ok(SpawnResult {
                session_id: SESSION_ID.to_string(),
                livekit_room: "tddy-lobby".to_string(),
                livekit_server_identity: format!("daemon-{SESSION_ID}"),
                livekit_url: "ws://127.0.0.1:7880".to_string(),
                pid: 4242,
                grpc_port: 50077,
            }),
        }
    }
}

/// A daemon with LiveKit, one registered project and a `bugfix` session waiting for its agent.
struct ADaemonWithOneProject {
    _root: tempfile::TempDir,
    sessions_base: PathBuf,
    projects_dir: PathBuf,
    spawner: Arc<ARecordingSpawner>,
}

impl ADaemonWithOneProject {
    fn whose_spawner_answers(refusal: Option<&'static str>) -> Self {
        let root = tempfile::tempdir().unwrap();
        let sessions_base = root.path().join("sessions");
        // Where a spawn looks the project up: `<data dir>/projects`. The pickers' override does
        // not reach that lookup.
        let projects_dir = sessions_base.join("projects");
        let repo = root.path().join("repo");
        let session_dir = unified_session_dir_path(&sessions_base, SESSION_ID);
        for dir in [&session_dir, &projects_dir, &repo] {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::write(session_dir.join("changeset.yaml"), "recipe: bugfix\n").unwrap();
        write_projects(&projects_dir, &[a_project_at(&repo)]);
        Self {
            _root: root,
            sessions_base,
            projects_dir,
            spawner: Arc::new(ARecordingSpawner {
                refusal,
                asked: Mutex::new(Vec::new()),
            }),
        }
    }

    fn harness(
        &self,
    ) -> (
        TelegramSessionControlHarness<InMemoryTelegramSender>,
        Arc<InMemoryTelegramSender>,
    ) {
        let sender = Arc::new(InMemoryTelegramSender::new());
        let config = DaemonConfig {
            allowed_agents: vec![AllowedAgent {
                id: "claude".to_string(),
                label: Some("Claude".to_string()),
            }],
            livekit: Some(LiveKitConfig {
                url: Some("ws://127.0.0.1:7880".into()),
                api_key: Some("test-key".into()),
                api_secret: Some("test-secret".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let workflow_spawn = Arc::new(TelegramWorkflowSpawn {
            daemon_instance_id: "test-daemon".to_string(),
            config: Arc::new(config),
            session_spawner: self.spawner.clone(),
            os_user: "n/a".to_string(),
            git: tddy_workspace_bins::git_stub::git_program(),
            plumbing: std::sync::Arc::new(tddy_git::GitCli),
            session_worktrees: std::sync::Arc::new(tddy_session_worktree::GitSessionWorktrees {
                git: tddy_workspace_bins::git_stub::git_program(),
                plumbing: std::sync::Arc::new(tddy_git::GitCli),
                fs: tddy_fs_testing::disk_fs(),
            }),
            tddy_data_dir: self.sessions_base.clone(),
            user_dirs: Arc::new(tddy_daemon_kernel::user_paths::OsUserDirs),
            projects_dir_override: Some(self.projects_dir.clone()),
            telegram_hooks: None,
            child_grpc_by_session: Arc::new(Mutex::new(HashMap::new())),
            elicitation_select_options: Arc::new(Mutex::new(HashMap::new())),
            elicitation_multi_select_meta: Arc::new(Mutex::new(HashMap::new())),
            pending_elicitation_other: Arc::new(Mutex::new(HashMap::new())),
            projects: session_ports::YamlProjectRegistry::new(tddy_fs_testing::disk_fs()),
            identity: Arc::new(tddy_telegram_control::api::NoSessionIdentity),
            presenter_intent: Arc::new(session_ports::RecordingPresenterIntent::default()),
            presenter_observer: Arc::new(session_ports::RecordingPresenterObserver::<
                tddy_daemon_kernel::operator_channel::SharedOperatorChannel,
            >::default()),
            fs: tddy_fs_testing::disk_fs(),
        });
        let harness = TelegramSessionControlHarness::with_workflow_spawn(
            vec![OPERATOR_CHAT],
            self.sessions_base.clone(),
            sender.clone(),
            Some(workflow_spawn),
            None,
            tddy_fs_testing::disk_fs(),
        );
        (harness, sender)
    }
}

/// Write `projects.yaml` registering `projects`, in the registry's own file shape.
fn write_projects(projects_dir: &Path, projects: &[ProjectData]) {
    #[derive(serde::Serialize)]
    struct ProjectsFile<'a> {
        projects: &'a [ProjectData],
    }
    let contents = serde_yaml::to_string(&ProjectsFile { projects }).unwrap();
    std::fs::write(projects_dir.join("projects.yaml"), contents).unwrap();
}

fn a_project_at(repo: &Path) -> ProjectData {
    ProjectData {
        project_id: "proj-a".to_string(),
        name: "Project A".to_string(),
        git_url: "https://example.invalid/a.git".to_string(),
        main_repo_path: repo.to_string_lossy().to_string(),
        main_branch_ref: None,
        remote_name: None,
        host_repo_paths: HashMap::new(),
        accounts: Vec::new(),
        local_gh: false,
        home_session_id: None,
        orchestrator_defaults: None,
        lifecycle: Default::default(),
    }
}

async fn the_operator_picks_the_agent(
    harness: &TelegramSessionControlHarness<InMemoryTelegramSender>,
) -> Result<(), String> {
    harness
        .handle_telegram_agent_callback(OPERATOR_CHAT, THE_ONLY_AGENT, THE_ONLY_PROJECT, SESSION_ID)
        .await
        .map_err(|e| format!("{e:#}"))
}

#[tokio::test]
async fn an_agent_pick_asks_the_spawner_for_what_the_operator_chose() {
    // Given
    let daemon = ADaemonWithOneProject::whose_spawner_answers(None);
    let (harness, _) = daemon.harness();

    // When
    the_operator_picks_the_agent(&harness).await.unwrap();

    // Then
    assert_eq!(
        *daemon.spawner.asked.lock().unwrap(),
        vec![Asked {
            project_id: Some("proj-a".to_string()),
            agent: Some("claude".to_string()),
            recipe: Some("bugfix".to_string()),
            new_session_id: Some(SESSION_ID.to_string()),
        }]
    );
}

#[tokio::test]
async fn the_chat_is_told_the_session_and_port_that_come_back() {
    // Given
    let daemon = ADaemonWithOneProject::whose_spawner_answers(None);
    let (harness, sender) = daemon.harness();

    // When
    the_operator_picks_the_agent(&harness).await.unwrap();

    // Then
    assert_eq!(
        sender.recorded(),
        vec![(
            OPERATOR_CHAT,
            "Workflow started (session 019d6392…). gRPC 50077 LiveKit room `tddy-lobby`."
                .to_string()
        )]
    );
}

#[tokio::test]
async fn a_refused_spawn_reaches_the_operator_word_for_word_and_announces_nothing() {
    // Given
    let daemon = ADaemonWithOneProject::whose_spawner_answers(Some("request denied"));
    let (harness, sender) = daemon.harness();

    // When
    let outcome = the_operator_picks_the_agent(&harness).await;

    // Then
    assert_eq!(outcome, Err("request denied".to_string()));
    assert_eq!(sender.recorded(), Vec::<(i64, String)>::new());
}
