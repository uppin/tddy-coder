//! `EnsureProjectHomeSession`: set up, replace, resume, or return a project's main — its
//! project-home session (`#project-home` 4/7).
//!
//! The project records its main as `home_session_id`. Ensures are serialized, and each reads the
//! project's record only once it holds its turn, so two set-ups cannot both find no main. With a
//! `start` spec:
//! - the spec is checked first ([`crate::project_home_start_spec`]): a type that cannot be held
//!   read-only, a placement other than the home worktree on this host, or a requested role is
//!   refused, and nothing starts or stops;
//! - the start itself is then checked the way the start path checks it (model, recipe, provider
//!   route — [`LaunchSessions::refuse_a_claude_cli_start_up_front`]), so a refused replace leaves
//!   the running main running and recorded;
//! - a recorded main this daemon still serves is stopped (its record and role stay, so it stays
//!   read-only), and the home worktree is fast-forwarded;
//! - main starts from the spec on the home worktree with the `project-home` role, and its id is
//!   recorded ([`EnsureOutcome::Replaced`] when a main existed, else [`EnsureOutcome::Started`]).
//!   A start that fails past those checks (the agent fails to spawn) leaves the old main stopped
//!   but still recorded, so an ensure without a spec resumes it. A started main whose id cannot be
//!   recorded is stopped again and the error returned, so no unrecorded main is left running.
//!
//! Without one, for the recorded main:
//! - none recorded, or one whose session no longer exists (the record is then cleared) → not found;
//! - a stopped one → fast-forward the home worktree, then resume it, same conversation
//!   ([`EnsureOutcome::Resumed`]);
//! - a running one → return it unchanged ([`EnsureOutcome::Running`]).
//!
//! It builds a `StartSessionRequest` and calls the existing start and resume paths; it adds no
//! branch to `start_session_core` (`docs/code-issues/complexity-svc-start-session-core-*`).
//!
//! Feature doc: docs/ft/daemon/project-concept.md § Project-home session.

use std::path::{Path, PathBuf};
use tddy_git_exec_contract::GitProgram;
use tddy_host_service_api::api::peer_forwarding::PeerForwarding;

use tddy_core::read_session_metadata_on;
use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_core::session_metadata::PROJECT_HOME_ROLE;
use tddy_git_api::api::GitPlumbing;
use tddy_projects::project_storage::{self, ProjectData};
use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::session::start_phase::Step as StartStep;
use tddy_service_interface::proto::session::ResumeMode;
use tddy_service_interface::proto::session::{
    EnsureProjectHomeSessionRequest, EnsureProjectHomeSessionResponse, ListSessionsRequest,
    ResumeSessionRequest, SessionEntry, StartSessionRequest,
};
use tddy_session_activity_api::api::session_records::SessionEntry as RecordedSession;
use tddy_session_files_api::api::attachment_progress::AttachmentProgressSink;

use crate::launch_ports::LaunchSessions;
use crate::project_home_start_spec::{
    on_home_worktree, refuse_a_type_main_cannot_run, refuse_what_main_cannot_honour,
};
use crate::session_coordinate_handlers::SESSION_SERVICE;

/// The RPC this module answers: its peer-routing method name and its log prefix.
const ENSURE_RPC: &str = "EnsureProjectHomeSession";

/// Serializes ensures, so two clicks cannot both find no main and start two.
static ENSURE_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Whose sessions an ensure looks through, and for which project.
struct HomeScope {
    os_user: String,
    sessions_base: PathBuf,
    projects_dir: PathBuf,
    project: ProjectData,
}

/// What `EnsureProjectHomeSession` did, reported on the wire as `outcome`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnsureOutcome {
    Started,
    Replaced,
    Resumed,
    Running,
}

impl EnsureOutcome {
    /// The wire spelling of this outcome.
    pub fn as_wire(self) -> &'static str {
        match self {
            Self::Started => "started",
            Self::Replaced => "replaced",
            Self::Resumed => "resumed",
            Self::Running => "running",
        }
    }
}

impl LaunchSessions {
    pub async fn ensure_project_home_session_at_session_coordinate(
        &self,
        request: Request<EnsureProjectHomeSessionRequest>,
    ) -> Result<Response<EnsureProjectHomeSessionResponse>, Status> {
        let req = request.into_inner();
        // The home session is one per project per host: a request naming another daemon is that
        // daemon's to answer, the way `GetWorktreeSnapshot` is routed.
        if let Some(answered) = self
            .peer_routing
            .rpc_served_by_peer(SESSION_SERVICE, ENSURE_RPC, &req.daemon_instance_id, &req)
            .await?
        {
            return Ok(Response::new(answered));
        }
        self.ensure_project_home_served_locally(req, &AttachmentProgressSink::discarding())
            .await
    }

    /// [`Self::ensure_project_home_session_at_session_coordinate`], streaming its progress
    /// (`#live-truth` 2/5): the ensure runs as a task reporting to `progress_tx` as the
    /// start-shaped events the progress sink emits, and the task's own result is the unary
    /// ensure's outcome, for the serving layer to end the stream with. Answered by the daemon
    /// the request names — a streamed ensure is not relayed through a peer, which would carry
    /// the result but none of the progress it exists to report.
    pub async fn spawn_ensure_project_home_reporting_to(
        &self,
        req: EnsureProjectHomeSessionRequest,
        progress_tx: tokio::sync::mpsc::UnboundedSender<
            Result<tddy_service_interface::proto::session::StartSessionEvent, tddy_rpc::Status>,
        >,
    ) -> Result<
        tokio::task::JoinHandle<Result<Response<EnsureProjectHomeSessionResponse>, Status>>,
        Status,
    > {
        if let tddy_daemon_kernel::peer_forwarding::PeerRoute::Forward { peer_instance_id } = self
            .peer_routing
            .classify_daemon_route(&req.daemon_instance_id)?
        {
            return Err(Status::unimplemented(format!(
                "{ENSURE_RPC} streams its progress from the daemon holding the session; ask {peer_instance_id} directly"
            )));
        }
        let service = self.clone();
        Ok(tokio::spawn(async move {
            let sink = AttachmentProgressSink::streaming(progress_tx);
            let ensured = service.ensure_project_home_served_locally(req, &sink).await;
            drop(sink);
            ensured
        }))
    }

    /// The ensure itself, once the request's route has been decided: it is this daemon's to
    /// answer, and its progress goes to `progress`.
    async fn ensure_project_home_served_locally(
        &self,
        req: EnsureProjectHomeSessionRequest,
        progress: &AttachmentProgressSink,
    ) -> Result<Response<EnsureProjectHomeSessionResponse>, Status> {
        // Held before the project is read: what an ensure decides from `home_session_id` must not
        // go stale while a concurrent ensure starts or replaces main.
        let _one_ensure_at_a_time = ENSURE_LOCK.lock().await;
        let scope = self.caller_home_scope(&req)?;
        let (session_id, outcome) = match req.start {
            Some(spec) => {
                self.set_up_main(&req.session_token, &scope, spec, progress)
                    .await?
            }
            None => {
                self.reach_recorded_main(&req.session_token, &scope, progress)
                    .await?
            }
        };
        let session = self.listed_session(&req.session_token, &session_id).await?;
        Ok(Response::new(EnsureProjectHomeSessionResponse {
            session: Some(session),
            outcome: outcome.as_wire().to_string(),
        }))
    }

    /// The caller's OS user and sessions base, and the registered project the request names.
    fn caller_home_scope(
        &self,
        req: &EnsureProjectHomeSessionRequest,
    ) -> Result<HomeScope, Status> {
        let github_user = (self.user_resolver)(&req.session_token)
            .ok_or_else(|| Status::unauthenticated("invalid or expired session"))?;
        let os_user = self
            .config
            .os_user_for_github(&github_user)
            .ok_or_else(|| Status::permission_denied("user not mapped to OS user"))?;
        let sessions_base = tddy_daemon_kernel::user_paths::sessions_base_for_user(
            &os_user,
            Some(&self.tddy_data_dir),
        )
        .ok_or_else(|| Status::internal("could not resolve sessions path"))?;
        let (projects_dir, project) = tddy_session_split::service_util::find_registered_project(
            &tddy_projects::project_storage::FileProjectStore::new(self.fs.clone()),
            &tddy_daemon_kernel::user_paths::OsUserDirs,
            &self.tddy_data_dir,
            &os_user,
            req.project_id.trim(),
        )?;
        Ok(HomeScope {
            os_user,
            sessions_base,
            projects_dir,
            project,
        })
    }

    /// The running / resumed decision for the main the project records; not found when it records
    /// none.
    async fn reach_recorded_main(
        &self,
        session_token: &str,
        scope: &HomeScope,
        progress: &AttachmentProgressSink,
    ) -> Result<(String, EnsureOutcome), Status> {
        let Some(main) = self.recorded_main(scope).await? else {
            return Err(Status::not_found(format!(
                "project {} has no main session: set one up",
                scope.project.project_id
            )));
        };
        if self.is_running(&main) {
            return Ok((main.session_id, EnsureOutcome::Running));
        }
        self.resume_stopped_home(session_token, scope, &main, progress)
            .await?;
        Ok((main.session_id, EnsureOutcome::Resumed))
    }

    /// Start main from `spec` on the home worktree and record it, stopping a recorded main this
    /// daemon serves first. The spec and the start it makes are checked before anything is stopped
    /// or started.
    async fn set_up_main(
        &self,
        session_token: &str,
        scope: &HomeScope,
        spec: StartSessionRequest,
        progress: &AttachmentProgressSink,
    ) -> Result<(String, EnsureOutcome), Status> {
        let project = &scope.project;
        refuse_what_main_cannot_honour(&spec)?;
        let spec = self.apply_harness_profile(StartSessionRequest {
            session_token: session_token.to_string(),
            ..spec
        })?;
        refuse_a_type_main_cannot_run(Some(&*self.coding_agents), &spec)?;
        let start = on_home_worktree(spec, PROJECT_HOME_ROLE, &project.project_id);
        self.refuse_a_claude_cli_start_up_front(&start)?;

        let previous = self.recorded_main(scope).await?;
        if let Some(previous) = &previous {
            self.stop_previous_main(project, previous).await?;
        }
        let started = self.start_and_record_main(scope, start, progress).await?;
        let outcome = match previous {
            Some(_) => EnsureOutcome::Replaced,
            None => EnsureOutcome::Started,
        };
        Ok((started, outcome))
    }

    /// Make way for a new main: stop `previous` if this daemon serves it. Its record and role
    /// stay, so it stays read-only — and its own home worktree stays with it, to resume in.
    async fn stop_previous_main(
        &self,
        project: &ProjectData,
        previous: &RecordedSession,
    ) -> Result<(), Status> {
        // TODO: a previous main that outlived a daemon restart is held by nothing, so nothing here
        // can stop it until it is re-attached (docs/dev/todo/2026-10-23-project-home-running-heuristic.md).
        if previous.is_active {
            self.cli_manager.stop_session(&previous.session_id).await;
            log::info!(
                "{ENSURE_RPC}: stopped main {} of project {} to replace it",
                previous.session_id,
                project.project_id
            );
        }
        Ok(())
    }

    /// Start `start` and record it as the project's main. A main whose id cannot be recorded is
    /// stopped again, so no project-home session runs that the project does not name.
    async fn start_and_record_main(
        &self,
        scope: &HomeScope,
        start: StartSessionRequest,
        progress: &AttachmentProgressSink,
    ) -> Result<String, Status> {
        let project_id = &scope.project.project_id;
        let started = self
            .start_session_with_role(start, progress, &tokio_util::sync::CancellationToken::new())
            .await?
            .into_inner()
            .session_id;
        if let Err(status) = record_main(&*self.fs, &scope.projects_dir, project_id, Some(&started))
        {
            log::error!(
                "{ENSURE_RPC}: stopping main {started} of project {project_id}: {}",
                status.message
            );
            self.cli_manager.stop_session(&started).await;
            return Err(status);
        }
        log::info!(
            "{ENSURE_RPC}: started main {started} for project {project_id} as {}",
            scope.os_user
        );
        Ok(started)
    }

    /// The session the project records as its main, if it still exists. A recorded session whose
    /// directory is gone (deleted) is cleared from the project, so the next ensure asks for setup.
    async fn recorded_main(&self, scope: &HomeScope) -> Result<Option<RecordedSession>, Status> {
        let project = &scope.project;
        let Some(session_id) = project
            .home_session_id
            .as_deref()
            .map(str::trim)
            .filter(|id| !id.is_empty())
        else {
            return Ok(None);
        };
        if !unified_session_dir_path(&scope.sessions_base, session_id).is_dir() {
            log::info!(
                "{ENSURE_RPC}: main {session_id} of project {} no longer exists; clearing it",
                project.project_id
            );
            record_main(&*self.fs, &scope.projects_dir, &project.project_id, None)?;
            return Ok(None);
        }
        let live = self.live_sessions().await;
        let sessions = self
            .session_records
            .sessions_in(&scope.sessions_base, &live)
            .map_err(|e| Status::internal(format!("listing sessions: {e}")))?;
        sessions
            .into_iter()
            .find(|s| s.session_id == session_id)
            .map(Some)
            .ok_or_else(|| {
                Status::internal(format!(
                    "main {session_id} of project {} has no readable session record",
                    project.project_id
                ))
            })
    }

    /// Running: this daemon holds a live agent for it (the listing's `is_active`, read off the
    /// live set). A recorded pid is never consulted.
    fn is_running(&self, main: &RecordedSession) -> bool {
        main.is_active
    }

    /// Fast-forward a stopped main's home worktree to the project's main branch ref, then resume
    /// it in the same conversation. The fast-forward is the ensure's own step of the progress
    /// (`#live-truth` 2/5); the resume reports its own after it.
    async fn resume_stopped_home(
        &self,
        session_token: &str,
        scope: &HomeScope,
        stopped: &RecordedSession,
        progress: &AttachmentProgressSink,
    ) -> Result<(), Status> {
        let session_dir = unified_session_dir_path(&scope.sessions_base, &stopped.session_id);
        let metadata = read_session_metadata_on(&*self.fs, &session_dir)
            .map_err(|e| Status::internal(format!("home session metadata: {e}")))?;
        let home = metadata.repo_path.map(PathBuf::from).ok_or_else(|| {
            Status::failed_precondition("the home session has no worktree to resume in")
        })?;
        progress.begin_phase(StartStep::Worktree);
        fast_forward_home(
            &self.git_program()?,
            &*self.host_git()?,
            &*self.fs,
            &scope.projects_dir,
            &home,
            &scope.project,
        )?;
        progress.end_phase(StartStep::Worktree);
        self.resume_session_reporting_to(
            ResumeSessionRequest {
                session_token: session_token.to_string(),
                session_id: stopped.session_id.clone(),
                legacy_connect: false,
            },
            progress,
            ResumeMode::Resume,
        )
        .await
        .map(|_| ())
    }

    async fn listed_session(
        &self,
        session_token: &str,
        session_id: &str,
    ) -> Result<SessionEntry, Status> {
        self.list_sessions_at_session_coordinate(Request::direct(ListSessionsRequest {
            session_token: session_token.to_string(),
            include_peers: false,
            include_starts: false,
        }))
        .await?
        .into_inner()
        .sessions
        .into_iter()
        .find(|entry| entry.session_id == session_id)
        .ok_or_else(|| Status::internal("the home session is not listed after it was ensured"))
    }
}

/// The project's main branch ref, which a home worktree is detached at.
///
/// The stored ref wins. A project whose row stores none — the row `CreateProject` writes — resolves
/// its default live from the repository (`origin/master`, then `origin/main`, then the remote's
/// `HEAD`), exactly as every other consumer of the project's integration base does
/// ([`tddy_projects::project_storage::effective_integration_base_ref_for_project`]). The resolution
/// is never written back: the default branch stays a runtime-resolvable property.
pub(crate) fn main_branch_ref_of(
    git: &GitProgram,
    host_git: &dyn GitPlumbing,
    fs: &dyn tddy_fs_contract::Fs,
    projects_dir: &Path,
    project: &ProjectData,
) -> Result<String, Status> {
    tddy_projects::project_storage::effective_integration_base_ref_for_project(
        git,
        host_git,
        fs,
        projects_dir,
        &project.project_id,
    )
    .map_err(|e| {
        Status::failed_precondition(format!(
            "resolving the main branch ref of project {}: {e}",
            project.project_id
        ))
    })
}

/// Fast-forward `home` to `project`'s main branch ref.
pub(crate) fn fast_forward_home(
    git: &GitProgram,
    host_git: &dyn GitPlumbing,
    fs: &dyn tddy_fs_contract::Fs,
    projects_dir: &Path,
    home: &Path,
    project: &ProjectData,
) -> Result<(), Status> {
    host_git
        .fast_forward_home_worktree(
            git,
            home,
            &main_branch_ref_of(git, host_git, fs, projects_dir, project)?,
        )
        .map_err(home_worktree_failure)
}

/// A home worktree that could not be made or moved: the project is not in a state main can run in.
fn home_worktree_failure(error: impl std::fmt::Display) -> Status {
    Status::failed_precondition(format!("home worktree: {error}"))
}

/// Record (`Some`) or clear (`None`) `project_id`'s main in the projects store.
fn record_main(
    fs: &dyn tddy_fs_contract::Fs,
    projects_dir: &Path,
    project_id: &str,
    session_id: Option<&str>,
) -> Result<(), Status> {
    project_storage::set_project_home_session(fs, projects_dir, project_id, session_id)
        .map_err(|e| Status::internal(format!("recording project {project_id}'s main: {e}")))
}
