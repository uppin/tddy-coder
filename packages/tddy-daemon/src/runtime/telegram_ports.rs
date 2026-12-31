//! The daemon's implementations of `tddy-telegram-control`'s session ports.
//!
//! The control plane names no session implementation: its catalog, presenter, registry and
//! identity operations are the ports in its own interface, and the wiring that builds it
//! (`telegram_wiring`) injects these — each a thin delegation to the module that owns the
//! operation, with the filesystem, the coding-agent registry and the git resolution the
//! wiring resolved once.

use std::path::Path;
use std::sync::Arc;

use tddy_daemon_kernel::live_sessions::LiveSessions;
use tddy_daemon_kernel::operator_channel::SharedOperatorChannel;
use tddy_git_exec_contract::GitProgram;
use tddy_projects_api::api::ProjectData;
use tddy_telegram_control::api::{
    BranchOwner, ListedSession, ListedSessionStatus, PresenterIntent, PresenterObserver,
    ProjectRegistry, SessionCatalog, SessionIdentityPort,
};

/// The session catalog over the daemon's session reader, list enrichment, deletion path
/// and branch-ownership rule.
pub(super) struct DaemonSessionCatalog {
    fs: Arc<dyn tddy_fs_contract::Fs>,
    coding_agents: Arc<tddy_coding_agent_specs::CodingAgentRegistry>,
}

impl DaemonSessionCatalog {
    pub(super) fn new(
        fs: Arc<dyn tddy_fs_contract::Fs>,
        coding_agents: Arc<tddy_coding_agent_specs::CodingAgentRegistry>,
    ) -> Self {
        Self { fs, coding_agents }
    }
}

impl SessionCatalog for DaemonSessionCatalog {
    fn list_sessions(
        &self,
        sessions_base: &Path,
        live: &[String],
    ) -> anyhow::Result<Vec<ListedSession>> {
        let live = LiveSessions::of(live.iter().cloned());
        Ok(
            tddy_session_activity::session_reader::list_sessions_in_dir_on(
                &*self.fs,
                sessions_base,
                &live,
            )?
            .into_iter()
            .map(|s| ListedSession {
                session_id: s.session_id,
                created_at: s.created_at,
                status: s.status,
                is_active: s.is_active,
            })
            .collect(),
        )
    }

    fn session_status(&self, session_dir: &Path) -> anyhow::Result<ListedSessionStatus> {
        let display =
            tddy_session_activity::session_list_enrichment::session_list_status_from_session_dir(
                &self.fs,
                Some(&*self.coding_agents),
                session_dir,
            )?;
        Ok(ListedSessionStatus {
            workflow_state: display.workflow_state,
            elapsed_display: display.elapsed_display,
        })
    }

    fn delete_session(&self, sessions_base: &Path, session_id: &str) -> anyhow::Result<()> {
        let git = (tddy_session_lifecycle::connection_service::git_resolver())()?;
        tddy_session_activity::session_deletion::delete_session_directory_on(
            &git,
            &*self.fs,
            sessions_base,
            session_id,
            None,
            Some(&*self.coding_agents),
            Some(&tddy_worktree_service::host_worktrees::GitHostWorktrees),
        )
        .map_err(|s| anyhow::anyhow!("{}", s.message))
    }

    fn session_owning_branch(
        &self,
        sessions_base: &Path,
        branch: &str,
        live: &[String],
    ) -> anyhow::Result<Option<BranchOwner>> {
        let live = LiveSessions::of(live.iter().cloned());
        let listing = tddy_session_activity::session_reader::DaemonSessionListing::new(
            Arc::clone(&self.fs),
            live,
        );
        Ok(
            tddy_worktree_service_rules::branch_owner::find_session_owning_branch(
                &listing,
                sessions_base,
                branch,
            )?
            .map(|claim| BranchOwner {
                session_id: claim.session_id,
            }),
        )
    }
}

/// The presenter intent over the session activity's localhost presenter client.
pub(super) struct DaemonPresenterIntent;

#[async_trait::async_trait]
impl PresenterIntent for DaemonPresenterIntent {
    async fn submit_feature_text(&self, grpc_port: u16, text: &str) -> anyhow::Result<()> {
        tddy_session_activity::presenter_intent_client::submit_feature_text_localhost(
            grpc_port, text,
        )
        .await
    }

    async fn approve_session_document(&self, grpc_port: u16) -> anyhow::Result<()> {
        tddy_session_activity::presenter_intent_client::approve_session_document_localhost(
            grpc_port,
        )
        .await
    }

    async fn refine_session_document(&self, grpc_port: u16) -> anyhow::Result<()> {
        tddy_session_activity::presenter_intent_client::refine_session_document_localhost(grpc_port)
            .await
    }

    async fn view_session_document(&self, grpc_port: u16) -> anyhow::Result<()> {
        tddy_session_activity::presenter_intent_client::view_session_document_localhost(grpc_port)
            .await
    }

    async fn dismiss_viewer(&self, grpc_port: u16) -> anyhow::Result<()> {
        tddy_session_activity::presenter_intent_client::dismiss_viewer_localhost(grpc_port).await
    }

    async fn reject_session_document(&self, grpc_port: u16) -> anyhow::Result<()> {
        tddy_session_activity::presenter_intent_client::reject_session_document_localhost(grpc_port)
            .await
    }

    async fn answer_clarification_select(
        &self,
        grpc_port: u16,
        option_index: u32,
    ) -> anyhow::Result<()> {
        tddy_session_activity::presenter_intent_client::answer_clarification_select_localhost(
            grpc_port,
            option_index,
        )
        .await
    }

    async fn answer_clarification_multi_select(
        &self,
        grpc_port: u16,
        indices: Vec<u32>,
        other: String,
    ) -> anyhow::Result<()> {
        tddy_session_activity::presenter_intent_client::answer_clarification_multi_select_localhost(
            grpc_port, indices, other,
        )
        .await
    }

    async fn answer_clarification_text(&self, grpc_port: u16, text: &str) -> anyhow::Result<()> {
        tddy_session_activity::presenter_intent_client::answer_clarification_text_localhost(
            grpc_port, text,
        )
        .await
    }
}

/// The presenter observer over the session activity's observer task, publishing onto the
/// operator channel alone (no notification bus), as the Telegram spawn path always has.
pub(super) struct DaemonPresenterObserver;

impl PresenterObserver<SharedOperatorChannel> for DaemonPresenterObserver {
    fn spawn_presenter_observer(
        &self,
        channel: SharedOperatorChannel,
        session_id: &str,
        grpc_port: u16,
    ) {
        tddy_session_activity::presenter_observer_task::spawn_presenter_observer_task(
            channel, None, session_id, grpc_port,
        );
    }
}

/// The session identity over the agent launch's session account access: a Local gh
/// project's Telegram start commits as the host's `gh` login.
pub(super) struct DaemonSessionIdentity {
    fs: Arc<dyn tddy_fs_contract::Fs>,
}

impl DaemonSessionIdentity {
    pub(super) fn new(fs: Arc<dyn tddy_fs_contract::Fs>) -> Self {
        Self { fs }
    }
}

impl SessionIdentityPort for DaemonSessionIdentity {
    fn local_gh_git_environment(
        &self,
        project: &ProjectData,
        os_user: &str,
    ) -> Vec<(String, String)> {
        use tddy_agent_launch::session_acting_identity::{ProjectGithub, SessionAccountAccess};

        SessionAccountAccess::none(&self.fs)
            // A Telegram start runs `gh` as this daemon forks it, not through a supervisor.
            .with_github_cli(tddy_host_service::GithubCli::on_spawn_child_path(
                Arc::clone(&self.fs),
                Arc::new(tddy_spawn::brokered_user_runner::BackendUserRunner::new(
                    tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
                    Arc::clone(&self.fs),
                )),
            ))
            .project_session_identity(
                // Names the start in the log lines the resolution writes; a Telegram start
                // has no session id yet.
                &format!("telegram start of project {}", project.project_id),
                Some(ProjectGithub::LocalGh {
                    os_user,
                    git_url: &project.git_url,
                }),
            )
            .git_environment
    }
}

/// The project registry over the registry's file store and its git-ref rules.
pub(super) struct DaemonProjectRegistry {
    fs: Arc<dyn tddy_fs_contract::Fs>,
}

impl DaemonProjectRegistry {
    pub(super) fn new(fs: Arc<dyn tddy_fs_contract::Fs>) -> Self {
        Self { fs }
    }
}

impl ProjectRegistry for DaemonProjectRegistry {
    fn read_projects(&self, projects_dir: &Path) -> anyhow::Result<Vec<ProjectData>> {
        tddy_projects::project_storage::read_projects_on(&*self.fs, projects_dir)
    }

    fn find_project(
        &self,
        projects_dir: &Path,
        project_id: &str,
    ) -> anyhow::Result<Option<ProjectData>> {
        tddy_projects::project_storage::find_project_on(&*self.fs, projects_dir, project_id)
    }

    fn default_ref(
        &self,
        git: &GitProgram,
        plumbing: &dyn tddy_git_api::api::GitPlumbing,
        projects_dir: &Path,
        project_id: &str,
    ) -> anyhow::Result<String> {
        tddy_projects::project_storage::effective_integration_base_ref_for_project(
            git,
            plumbing,
            &*self.fs,
            projects_dir,
            project_id,
        )
    }

    fn remote(
        &self,
        git: &GitProgram,
        plumbing: &dyn tddy_git_api::api::GitPlumbing,
        projects_dir: &Path,
        project_id: &str,
        repo_path: &Path,
    ) -> anyhow::Result<String> {
        tddy_projects::project_storage::effective_remote_name_for_project(
            git,
            plumbing,
            &*self.fs,
            projects_dir,
            project_id,
            repo_path,
        )
    }
}
