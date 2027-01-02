//! Acceptance tests for the `app_debug_tools:` settings section (`#app-debug` n1).
//!
//! The section exists only when one of this daemon's own projects matches the Settings URL list:
//! without one, the server refuses to turn the tools on and reads a stored `enabled: true` as off.
//! Only the operator may change it — never a token carrying the agent principal. Every refusal is
//! written to the daemon-owned audit trail.
//!
//! PRD: docs/ft/coder/app-debug-tools.md (§ The Settings section, § Gate).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use tddy_app_debug::api::admission::{Caller, Principal};
use tddy_app_debug::api::audit_outcome::AuditOutcome;
use tddy_app_debug::{
    AppDebug, AppDebugParts, AuditLog, AuditRecord, CallerResolver, RegistryProjectSource,
    SessionsDirSource,
};
use tddy_daemon::config::{AppDebugToolsConfig, DaemonConfig, LiveUsers, UserMapping};
use tddy_daemon::daemon_config_service::{CommonRoomSupervisor, DaemonConfigServiceImpl};
use tddy_rpc::{Code, Request};
use tddy_service::proto::daemon_config::{
    AppDebugToolsSettings, DaemonConfigService as DaemonConfigServiceTrait, DaemonSettings,
    GetConfigRequest, GetConfigResponse, ListenSettings, UpdateConfigRequest,
};
use tokio::sync::Mutex;

const OPERATOR_TOKEN: &str = "operator-token";
const AGENT_TOKEN: &str = "agent-token";
const OPERATOR_LOGIN: &str = "operator";
const OS_USER: &str = "testdev";

const TDDY_CODER_SSH_REMOTE: &str = "git@github.com:uppin/tddy-coder.git";
const UNRELATED_REMOTE: &str = "https://github.com/someone/unrelated.git";
const A_FORK: &str = "github.com/a-fork/tddy-coder";

// ---------------------------------------------------------------------------
// World
// ---------------------------------------------------------------------------

/// The operator's token is a user token; the agent's carries the agent principal. Both
/// authenticate today — the daemon's own resolver ignores the principal — so only the section's
/// own check can tell them apart.
struct OperatorAndAgent;

#[async_trait]
impl CallerResolver for OperatorAndAgent {
    async fn resolve(&self, session_token: &str) -> Option<Caller> {
        let principal = match session_token {
            OPERATOR_TOKEN => Principal::User,
            AGENT_TOKEN => Principal::Agent {
                session_id: "an-agents-session".to_string(),
            },
            _ => return None,
        };
        Some(Caller {
            login: OPERATOR_LOGIN.to_string(),
            os_user: OS_USER.to_string(),
            principal,
        })
    }
}

#[derive(Default)]
struct NoCommonRoom;

impl CommonRoomSupervisor for NoCommonRoom {
    fn reconfigure(&self, _livekit: Option<tddy_daemon::config::LiveKitConfig>) {}
}

/// A daemon whose config file, project registry and audit trail are real files on disk.
struct ADaemon {
    config_yaml: String,
    projects: Vec<(String, String, bool)>,
}

fn a_daemon() -> ADaemon {
    ADaemon {
        config_yaml: "listen:\n  web_port: 8899\n  web_host: 127.0.0.1\n".to_string(),
        projects: Vec::new(),
    }
}

impl ADaemon {
    /// The daemon hosts a live project on `git_url`.
    fn with_a_project_on(mut self, git_url: &str) -> Self {
        let id = format!("project-{}", self.projects.len() + 1);
        self.projects.push((id, git_url.to_string(), false));
        self
    }

    /// The daemon's config file carries this `app_debug_tools:` section.
    fn with_stored_section(mut self, section: &str) -> Self {
        self.config_yaml.push_str(section);
        self
    }

    fn start(self) -> RunningDaemon {
        let dir = tempfile::tempdir().expect("no temp dir");
        let data_dir = dir.path().join("data");
        write_projects(&data_dir.join("projects"), &self.projects);
        let config_path = dir.path().join("daemon.yaml");
        std::fs::write(&config_path, &self.config_yaml).expect("the config file was not written");
        std::fs::write(dir.path().join("users.yaml"), "[]\n").expect("users.yaml was not written");
        let mut config = DaemonConfig::load_on(&tddy_fs::DiskFs, &config_path)
            .expect("the config fixture did not load");
        let users = LiveUsers::new(vec![UserMapping {
            github_user: OPERATOR_LOGIN.to_string(),
            os_user: OS_USER.to_string(),
        }]);
        config.users = users.clone();
        let audit_dir = dir.path().join("audit");
        let tools = Arc::new(AppDebug::new(AppDebugParts {
            settings: config.app_debug_tools.clone().unwrap_or_default(),
            projects: Arc::new(RegistryProjectSource::new(
                Arc::new(tddy_projects::project_storage::FileProjectStore::new(
                    tddy_fs_testing::disk_fs(),
                )),
                Some(data_dir.clone()),
                users,
                Arc::new(tddy_daemon_kernel::user_paths::OsUserDirs),
            )),
            sessions: Arc::new(SessionsDirSource::new(
                std::sync::Arc::new(tddy_fs::DiskFs),
                Some(data_dir),
                Arc::new(tddy_daemon_kernel::user_paths::OsUserDirs),
            )),
            callers: Arc::new(OperatorAndAgent),
            audit: AuditLog::at(audit_dir.clone()),
        }));
        let service = DaemonConfigServiceImpl::new(
            Some(config_path.clone()),
            Arc::new(Mutex::new(config)),
            Arc::new(NoCommonRoom),
            Arc::new(|token| token == OPERATOR_TOKEN || token == AGENT_TOKEN),
        )
        .with_app_debug(Arc::clone(&tools));
        RunningDaemon {
            service,
            tools,
            config_path,
            _dir: dir,
        }
    }
}

fn write_projects(projects_dir: &Path, projects: &[(String, String, bool)]) {
    std::fs::create_dir_all(projects_dir).expect("projects dir was not created");
    let mut yaml = String::from("projects:\n");
    for (id, git_url, deleted) in projects {
        yaml.push_str(&format!(
            "  - project_id: {id}\n    name: {id}\n    git_url: \"{git_url}\"\n    main_repo_path: /tmp/{id}\n"
        ));
        if *deleted {
            yaml.push_str("    deleted_at: \"2026-12-01T00:00:00Z\"\n");
        }
    }
    std::fs::write(projects_dir.join("projects.yaml"), yaml)
        .expect("projects.yaml was not written");
}

struct RunningDaemon {
    service: DaemonConfigServiceImpl,
    tools: Arc<AppDebug>,
    config_path: PathBuf,
    _dir: tempfile::TempDir,
}

impl RunningDaemon {
    async fn get_config(&self) -> GetConfigResponse {
        self.service
            .get_config(Request::direct(GetConfigRequest {
                session_token: OPERATOR_TOKEN.to_string(),
            }))
            .await
            .expect("GetConfig must answer the operator")
            .into_inner()
    }

    async fn update_section(
        &self,
        token: &str,
        enabled: bool,
        project_urls: &[&str],
    ) -> Result<(), tddy_rpc::Status> {
        self.service
            .update_config(Request::direct(UpdateConfigRequest {
                session_token: token.to_string(),
                settings: Some(DaemonSettings {
                    livekit: None,
                    listen: Some(ListenSettings {
                        web_port: Some(8899),
                        web_host: Some("127.0.0.1".to_string()),
                    }),
                    app_debug_tools: Some(AppDebugToolsSettings {
                        enabled,
                        project_urls: project_urls.iter().map(|u| (*u).to_string()).collect(),
                    }),
                }),
            }))
            .await
            .map(|_| ())
    }

    fn config_file(&self) -> String {
        std::fs::read_to_string(&self.config_path).expect("the config file is readable")
    }

    fn stored_section(&self) -> Option<AppDebugToolsConfig> {
        DaemonConfig::load_on(&tddy_fs::DiskFs, &self.config_path)
            .expect("the written config loads")
            .app_debug_tools
    }

    fn latest_audit(&self) -> AuditRecord {
        self.tools
            .audit()
            .latest(1)
            .expect("the audit trail is readable")
            .into_iter()
            .next()
            .expect("an audit record was written")
    }
}

fn the_canonical_list() -> Vec<String> {
    vec![
        "github.com/uppin/tddy-coder".to_string(),
        "github.com/wix-private/tddy-coder".to_string(),
    ]
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[tokio::test]
async fn the_debug_tools_cannot_be_enabled_when_no_project_matches_the_url_list() {
    // Given a daemon whose only project is not a tddy-coder project
    let daemon = a_daemon().with_a_project_on(UNRELATED_REMOTE).start();
    let file_before = daemon.config_file();

    // When the operator turns the tools on
    let refused = daemon
        .update_section(OPERATOR_TOKEN, true, &["github.com/uppin/tddy-coder"])
        .await
        .expect_err("turning the tools on without an eligible project must be refused");

    // Then the update is refused, the file is byte-for-byte unchanged, and the refusal is audited
    assert_eq!(refused.code, Code::FailedPrecondition);
    assert!(
        refused.message.contains("no project"),
        "the refusal must say no project matches, was: {}",
        refused.message
    );
    assert_eq!(daemon.config_file(), file_before);
    let audited = daemon.latest_audit();
    assert_eq!(
        (
            audited.phase,
            audited.login.as_str(),
            audited.principal.as_str()
        ),
        (AuditOutcome::Refused, OPERATOR_LOGIN, "user")
    );
    assert_eq!(audited.reason, refused.message);
}

#[tokio::test]
async fn a_stored_enabled_flag_reads_back_effectively_off_without_an_eligible_project() {
    // Given a config file that switched the tools on, on a daemon with no tddy-coder project
    let daemon = a_daemon()
        .with_a_project_on(UNRELATED_REMOTE)
        .with_stored_section(
            "app_debug_tools:\n  enabled: true\n  project_urls:\n    - github.com/uppin/tddy-coder\n",
        )
        .start();

    // When the operator reads the settings
    let config = daemon.get_config().await;

    // Then the stored switch is reported as stored, but the tools are effectively off
    let section = config
        .settings
        .and_then(|settings| settings.app_debug_tools)
        .expect("the stored section is reported");
    let status = config
        .app_debug_tools
        .expect("the section's status is reported");
    assert_eq!(
        (section.enabled, status.eligible, status.effective),
        (true, false, false)
    );
    assert!(status.eligible_projects.is_empty());
}

#[tokio::test]
async fn the_url_list_is_seeded_with_the_canonical_remotes_and_kept_when_the_toggle_goes_off() {
    // Given a daemon hosting tddy-coder, with no `app_debug_tools:` section in its config
    let daemon = a_daemon().with_a_project_on(TDDY_CODER_SSH_REMOTE).start();

    // When the operator reads the settings
    let config = daemon.get_config().await;

    // Then the list is the canonical remotes and the daemon is eligible through its project
    let section = config
        .settings
        .and_then(|settings| settings.app_debug_tools)
        .expect("the seeded section is reported");
    let status = config
        .app_debug_tools
        .expect("the section's status is reported");
    assert_eq!(section.project_urls, the_canonical_list());
    assert_eq!((section.enabled, status.eligible), (false, true));
    assert_eq!(
        status
            .eligible_projects
            .iter()
            .map(|project| project.project_id.as_str())
            .collect::<Vec<_>>(),
        vec!["project-1"]
    );

    // When the operator turns the tools on with a fork added to the list, then off again
    let mut edited = the_canonical_list();
    edited.push(A_FORK.to_string());
    let edited_urls: Vec<&str> = edited.iter().map(String::as_str).collect();
    daemon
        .update_section(OPERATOR_TOKEN, true, &edited_urls)
        .await
        .expect("the operator turns the tools on");
    daemon
        .update_section(OPERATOR_TOKEN, false, &edited_urls)
        .await
        .expect("the operator turns the tools off");

    // Then the file keeps the edited list with the switch off
    let stored = daemon
        .stored_section()
        .expect("the section is written to the file");
    assert_eq!(
        stored,
        AppDebugToolsConfig {
            enabled: false,
            project_urls: edited,
        }
    );
}

#[tokio::test]
async fn an_agent_token_cannot_change_the_debug_tools_section() {
    // Given a daemon hosting tddy-coder
    let daemon = a_daemon().with_a_project_on(TDDY_CODER_SSH_REMOTE).start();
    let file_before = daemon.config_file();

    // When an agent tries to turn the tools on with its own token
    let refused = daemon
        .update_section(AGENT_TOKEN, true, &["github.com/uppin/tddy-coder"])
        .await
        .expect_err("an agent must not change the section");

    // Then it is refused, nothing is written, and the refusal is audited as the agent's
    assert_eq!(refused.code, Code::PermissionDenied);
    assert_eq!(daemon.config_file(), file_before);
    let audited = daemon.latest_audit();
    assert_eq!(
        (audited.phase, audited.principal.as_str()),
        (AuditOutcome::Refused, "agent")
    );
    assert_eq!(audited.reason, refused.message);
}
