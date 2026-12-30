//! Doubles for the session ports of `tddy_telegram_control::api`, shared by the suites.
//!
//! The production implementations live in `tddy-daemon`'s wiring over the session reader,
//! enrichment, deletion and branch rule; a suite here may name none of those, so these
//! doubles stand in: the catalog reads session directories through the changeset interface
//! this crate already names, the presenter ports record what they were
//! asked to send, and the registry reads `projects.yaml` the way the file store does.
#![allow(dead_code)]

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use tddy_changeset_api::api::session_metadata::read_session_metadata_on;
use tddy_changeset_api::api::store::read_changeset_on;
use tddy_session_store_api::api::output::SESSIONS_SUBDIR;
use tddy_telegram_control::api::{
    BranchOwner, ListedSession, ListedSessionStatus, PresenterIntent, PresenterObserver,
    ProjectRegistry, SessionCatalog, SessionIdentityPort,
};

/// The catalog over real session directories on a filesystem port: listing reads each
/// session's metadata, deletion removes its directory (with its worktree, as the daemon's
/// deletion does), and a branch's owner is the session whose changeset names it (an active
/// claimant first, then the most recently updated).
pub struct FsSessionCatalog {
    pub fs: Arc<dyn tddy_fs_contract::Fs>,
    pub coding_agents: Arc<tddy_coding_agent_specs::CodingAgentRegistry>,
}

impl FsSessionCatalog {
    pub fn new(fs: Arc<dyn tddy_fs_contract::Fs>) -> Arc<Self> {
        Self::with_coding_agents(
            fs,
            Arc::new(tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached().clone()),
        )
    }

    /// The catalog over the host's coding agents, as the daemon's catalog is built: a deleted
    /// agent session's worktree goes with it unless its spec keeps it.
    pub fn with_coding_agents(
        fs: Arc<dyn tddy_fs_contract::Fs>,
        coding_agents: Arc<tddy_coding_agent_specs::CodingAgentRegistry>,
    ) -> Arc<Self> {
        Arc::new(Self { fs, coding_agents })
    }
}

impl SessionCatalog for FsSessionCatalog {
    fn list_sessions(
        &self,
        sessions_base: &Path,
        live: &[String],
    ) -> anyhow::Result<Vec<ListedSession>> {
        let sessions_root = sessions_base.join(SESSIONS_SUBDIR);
        let entries = match self.fs.read_dir(&sessions_root) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e.into()),
        };
        let mut result = Vec::new();
        for session_dir in entries {
            if !matches!(self.fs.metadata_follow(&session_dir), Ok(m) if m.kind == tddy_fs_contract::FsKind::Dir)
            {
                continue;
            }
            let Ok(metadata) = read_session_metadata_on(&*self.fs, &session_dir) else {
                continue;
            };
            result.push(ListedSession {
                is_active: live.iter().any(|id| id == &metadata.session_id),
                session_id: metadata.session_id,
                created_at: metadata.created_at,
                status: metadata.status,
            });
        }
        Ok(result)
    }

    fn session_status(&self, _session_dir: &Path) -> anyhow::Result<ListedSessionStatus> {
        Ok(ListedSessionStatus {
            workflow_state: "—".to_string(),
            elapsed_display: "—".to_string(),
        })
    }

    fn delete_session(&self, sessions_base: &Path, session_id: &str) -> anyhow::Result<()> {
        let session_dir = sessions_base.join(SESSIONS_SUBDIR).join(session_id.trim());
        if !session_dir.is_dir() {
            anyhow::bail!("session is not present on this daemon");
        }
        // The daemon's deletion removes the session's own worktree with it: the worktree its
        // changeset records, when its type owns one (an agent whose spec does not keep it, or
        // a no-agent session) and it sits under a project's `.worktrees`.
        let worktree_to_remove = read_session_metadata_on(&*self.fs, &session_dir)
            .ok()
            .filter(|metadata| {
                let session_type = metadata.session_type.as_deref().unwrap_or_default();
                tddy_coding_agent_specs::is_no_agent_session_type(session_type)
                    || self
                        .coding_agents
                        .for_session_type(session_type)
                        .is_some_and(|spec| {
                            !spec.has(tddy_coding_agent_specs::Capability::KeepWorktreeOnDelete)
                        })
            })
            .and_then(|metadata| metadata.repo_path)
            .map(std::path::PathBuf::from)
            .filter(|worktree| {
                let records_own = read_changeset_on(&*self.fs, &session_dir)
                    .ok()
                    .and_then(|changeset| changeset.worktree)
                    .is_some_and(|recorded| Path::new(&recorded) == worktree.as_path());
                let managed = worktree
                    .components()
                    .any(|c| c.as_os_str() == std::ffi::OsStr::new(".worktrees"));
                records_own && managed
            });
        if let Some(worktree) = worktree_to_remove {
            let _ = self.fs.remove_dir_all(&worktree);
        }
        self.fs.remove_dir_all(&session_dir)?;
        Ok(())
    }

    fn session_owning_branch(
        &self,
        sessions_base: &Path,
        branch: &str,
        live: &[String],
    ) -> anyhow::Result<Option<BranchOwner>> {
        let sessions = self.list_sessions(sessions_base, live)?;
        let mut best: Option<(bool, String, String)> = None;
        for session in sessions {
            let session_dir = sessions_base
                .join(SESSIONS_SUBDIR)
                .join(&session.session_id);
            let Ok(changeset) = read_changeset_on(&*self.fs, &session_dir) else {
                continue;
            };
            if changeset.branch.as_deref() != Some(branch) {
                continue;
            }
            let updated_at = read_session_metadata_on(&*self.fs, &session_dir)
                .map(|m| m.updated_at)
                .unwrap_or_default();
            let candidate = (session.is_active, updated_at, session.session_id);
            if best
                .as_ref()
                .is_none_or(|current| (candidate.0, &candidate.1) > (current.0, &current.1))
            {
                best = Some(candidate);
            }
        }
        Ok(best.map(|(_, _, session_id)| BranchOwner { session_id }))
    }
}

/// The presenter intent that records every call and answers Ok.
#[derive(Default)]
pub struct RecordingPresenterIntent {
    pub calls: Mutex<Vec<String>>,
}

impl RecordingPresenterIntent {
    fn record(&self, call: String) {
        self.calls
            .lock()
            .expect("presenter calls poisoned")
            .push(call);
    }
}

#[async_trait::async_trait]
impl PresenterIntent for RecordingPresenterIntent {
    async fn submit_feature_text(&self, grpc_port: u16, text: &str) -> anyhow::Result<()> {
        self.record(format!("submit_feature_text:{grpc_port}:{text}"));
        Ok(())
    }

    async fn approve_session_document(&self, grpc_port: u16) -> anyhow::Result<()> {
        self.record(format!("approve:{grpc_port}"));
        Ok(())
    }

    async fn refine_session_document(&self, grpc_port: u16) -> anyhow::Result<()> {
        self.record(format!("refine:{grpc_port}"));
        Ok(())
    }

    async fn view_session_document(&self, grpc_port: u16) -> anyhow::Result<()> {
        self.record(format!("view:{grpc_port}"));
        Ok(())
    }

    async fn dismiss_viewer(&self, grpc_port: u16) -> anyhow::Result<()> {
        self.record(format!("dismiss:{grpc_port}"));
        Ok(())
    }

    async fn reject_session_document(&self, grpc_port: u16) -> anyhow::Result<()> {
        self.record(format!("reject:{grpc_port}"));
        Ok(())
    }

    async fn answer_clarification_select(
        &self,
        grpc_port: u16,
        option_index: u32,
    ) -> anyhow::Result<()> {
        self.record(format!("select:{grpc_port}:{option_index}"));
        Ok(())
    }

    async fn answer_clarification_multi_select(
        &self,
        grpc_port: u16,
        indices: Vec<u32>,
        other: String,
    ) -> anyhow::Result<()> {
        self.record(format!("multi:{grpc_port}:{indices:?}:{other}"));
        Ok(())
    }

    async fn answer_clarification_text(&self, grpc_port: u16, text: &str) -> anyhow::Result<()> {
        self.record(format!("text:{grpc_port}:{text}"));
        Ok(())
    }
}

/// The presenter observer that records every spawn and starts nothing.
pub struct RecordingPresenterObserver<C> {
    pub calls: Mutex<Vec<(String, u16)>>,
    _channel: std::marker::PhantomData<fn() -> C>,
}

impl<C> Default for RecordingPresenterObserver<C> {
    fn default() -> Self {
        Self {
            calls: Mutex::new(Vec::new()),
            _channel: std::marker::PhantomData,
        }
    }
}

impl<C: Send + Sync> PresenterObserver<C> for RecordingPresenterObserver<C> {
    fn spawn_presenter_observer(&self, _channel: C, session_id: &str, grpc_port: u16) {
        self.calls
            .lock()
            .expect("observer calls poisoned")
            .push((session_id.to_string(), grpc_port));
    }
}

/// The registry over a real `projects.yaml` on a filesystem port, with the refs the row
/// stores; a row storing no base ref resolves to the production fallback
/// (`origin/master`), as the fixtures register.
pub struct YamlProjectRegistry {
    pub fs: Arc<dyn tddy_fs_contract::Fs>,
}

#[derive(serde::Deserialize, Default)]
struct ProjectsFile {
    #[serde(default)]
    projects: Vec<tddy_projects_api::api::ProjectData>,
}

impl YamlProjectRegistry {
    pub fn new(fs: Arc<dyn tddy_fs_contract::Fs>) -> Arc<Self> {
        Arc::new(Self { fs })
    }
}

impl ProjectRegistry for YamlProjectRegistry {
    fn read_projects(
        &self,
        projects_dir: &Path,
    ) -> anyhow::Result<Vec<tddy_projects_api::api::ProjectData>> {
        let path = projects_dir.join("projects.yaml");
        if !self.fs.exists(&path) {
            return Ok(Vec::new());
        }
        let contents = self.fs.read_to_string(&path)?;
        let file: ProjectsFile = serde_yaml::from_str(&contents)?;
        Ok(file.projects)
    }

    fn find_project(
        &self,
        projects_dir: &Path,
        project_id: &str,
    ) -> anyhow::Result<Option<tddy_projects_api::api::ProjectData>> {
        Ok(self
            .read_projects(projects_dir)?
            .into_iter()
            .find(|p| p.project_id == project_id))
    }

    fn default_ref(
        &self,
        _git: &tddy_git_exec_contract::GitProgram,
        _plumbing: &dyn tddy_git_api::api::GitPlumbing,
        projects_dir: &Path,
        project_id: &str,
    ) -> anyhow::Result<String> {
        let project = self
            .find_project(projects_dir, project_id)?
            .ok_or_else(|| anyhow::anyhow!("unknown project: {project_id}"))?;
        Ok(project.main_branch_ref.clone().unwrap_or_else(|| {
            tddy_git_api::api::FALLBACK_DEFAULT_INTEGRATION_BASE_REF.to_string()
        }))
    }

    fn remote(
        &self,
        _git: &tddy_git_exec_contract::GitProgram,
        _plumbing: &dyn tddy_git_api::api::GitPlumbing,
        projects_dir: &Path,
        project_id: &str,
        _repo_path: &Path,
    ) -> anyhow::Result<String> {
        let project = self
            .find_project(projects_dir, project_id)?
            .ok_or_else(|| anyhow::anyhow!("unknown project: {project_id}"))?;
        Ok(project
            .remote_name
            .clone()
            .unwrap_or_else(|| "origin".to_string()))
    }
}

/// The workflow-spawn port bundle every fixture shares.
pub type WorkflowPorts = (
    Arc<dyn ProjectRegistry>,
    Arc<dyn SessionIdentityPort>,
    Arc<dyn PresenterIntent>,
    Arc<
        dyn PresenterObserver<tddy_daemon_kernel_api::api::operator_channel::SharedOperatorChannel>,
    >,
);

/// The workflow-spawn port bundle every fixture shares: the doubles above plus the
/// interface's own no-identity.
pub fn test_workflow_ports(fs: Arc<dyn tddy_fs_contract::Fs>) -> WorkflowPorts {
    (
        YamlProjectRegistry::new(Arc::clone(&fs)),
        Arc::new(tddy_telegram_control::api::NoSessionIdentity),
        Arc::new(RecordingPresenterIntent::default()),
        Arc::new(RecordingPresenterObserver::<
            tddy_daemon_kernel_api::api::operator_channel::SharedOperatorChannel,
        >::default()),
    )
}

/// An empty callback map bundle, for fixtures that build a spawn by hand.
pub fn empty_child_grpc() -> Arc<Mutex<HashMap<String, u16>>> {
    Arc::new(Mutex::new(HashMap::new()))
}

/// The held-sessions double: the sessions a fixture marks live, and the ones it was asked
/// to stop. Stands in for the daemon's process managers, which a suite here may not name.
#[derive(Default)]
pub struct HeldSessionsDouble {
    live: Mutex<std::collections::HashSet<String>>,
    pub stopped: Mutex<Vec<String>>,
}

impl HeldSessionsDouble {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Mark `session_id` as held live, as a started terminal would.
    pub fn mark_live(&self, session_id: &str) {
        self.live
            .lock()
            .expect("held sessions poisoned")
            .insert(session_id.to_string());
    }
}

#[async_trait::async_trait]
impl tddy_daemon_kernel_api::api::live_sessions::HeldSessions for HeldSessionsDouble {
    async fn live_sessions(&self) -> tddy_daemon_kernel_api::api::live_sessions::LiveSessions {
        let live = self.live.lock().expect("held sessions poisoned");
        tddy_daemon_kernel_api::api::live_sessions::LiveSessions::of(live.iter().cloned())
    }

    async fn stop_session(&self, session_id: &str) {
        self.stopped
            .lock()
            .expect("held sessions poisoned")
            .push(session_id.to_string());
        self.live
            .lock()
            .expect("held sessions poisoned")
            .remove(session_id);
    }
}
