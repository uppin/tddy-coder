//! Orchestrator sessions on the start path: who may ask for the role, and where one is placed.
//!
//! An orchestrator is placed exactly as a project's main is — in its **own** home worktree, a
//! detached checkout of the project at its trunk ref, cut by the start's provisioning, managed —
//! by the same placement and the same refusals (`project_home_start_spec`); it differs from main
//! in not being recorded as the project's main and in not being auto-stopped. A resumed home
//! session still recording the project's shared home worktree migrates to its own
//! (`settle_a_resumed_home_sessions_worktree`).
//!
//! Feature doc: docs/ft/daemon/1-WIP/PRD-2026-11-10-orchestrator-sessions.md

use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_core::session_metadata::ORCHESTRATOR_ROLE;
use tddy_daemon_kernel::daemon_identity::local_instance_id_for_config;
use tddy_git_api::api::{home_worktree_path, HomeWorktreeCut};
use tddy_rpc::Status;
use tddy_service_interface::proto::session::StartSessionRequest;
use tddy_session_split::split_ports::TokenBearer;

use crate::harness_profile_request::{admit_a_requested_role, RoleRequester};
use crate::launch_ports::LaunchSessions;
use crate::project_home_start_spec::{
    on_home_worktree, refuse_a_type_main_cannot_run, refuse_what_an_orchestrator_cannot_honour,
};
use crate::svc_ensure_project_home::main_branch_ref_of;

impl LaunchSessions {
    /// Admit the standing role `req` asks for, by who asks: the token's principal says whether it
    /// is a person or a session's agent, and an agent's own role is read from the session its
    /// token was minted for — never from a session the request names, which a caller chooses. An
    /// agent whose token proves no session holds no role.
    pub(crate) fn admit_the_requested_role(&self, req: &StartSessionRequest) -> Result<(), Status> {
        if req.session_role.trim().is_empty() {
            return Ok(());
        }
        let own_role = match self.split_sessions.bearer_of(&req.session_token) {
            TokenBearer::Person => return admit_a_requested_role(RoleRequester::Person, req),
            TokenBearer::Agent { session_id } => session_id
                .and_then(|session_id| self.role_of_session(&req.session_token, &session_id)),
        };
        admit_a_requested_role(
            RoleRequester::Agent {
                own_role: own_role.as_deref(),
            },
            req,
        )
    }

    /// The role `session_id` holds on this daemon; `None` for a session that is not here, is
    /// unreadable, or holds none.
    fn role_of_session(&self, session_token: &str, session_id: &str) -> Option<String> {
        let os_user = self.os_user_of(session_token).ok()?;
        let sessions_base = tddy_daemon_kernel::user_paths::sessions_base_for_user(
            &os_user,
            Some(&self.tddy_data_dir),
        )?;
        tddy_core::session_lifecycle::validate_session_id_segment(session_id).ok()?;
        tddy_core::read_session_metadata_on(
            &*self.fs,
            &unified_session_dir_path(&sessions_base, session_id),
        )
        .ok()?
        .session_role
    }

    /// `req` placed as an orchestrator of its project when it asks for the role, otherwise `req`
    /// unchanged. The spec is refused where an orchestrator could not honour it before anything is
    /// created; the start's provisioning cuts the session's own home worktree — a detached
    /// checkout of the project at its trunk ref — as it cuts any other worktree. A start naming
    /// another daemon is returned unplaced. `req` is the start after its harness profile was
    /// applied, so a profile cannot swap the session type in after the type check.
    pub(crate) fn place_an_orchestrator(
        &self,
        req: StartSessionRequest,
    ) -> Result<StartSessionRequest, Status> {
        if req.session_role.trim() != ORCHESTRATOR_ROLE {
            return Ok(req);
        }
        // A start naming another daemon is that daemon's to place — it cuts the home worktree the
        // session runs on — and is forwarded as it is.
        let target = req.daemon_instance_id.trim();
        if !target.is_empty() && target != local_instance_id_for_config(&self.config) {
            return Ok(req);
        }
        refuse_what_an_orchestrator_cannot_honour(&req)?;
        refuse_a_type_main_cannot_run(Some(&*self.coding_agents), &req)?;
        let os_user = self.os_user_of(&req.session_token)?;
        let (_, project) = tddy_session_split::service_util::find_registered_project(
            &tddy_projects::project_storage::FileProjectStore::new(self.fs.clone()),
            &tddy_daemon_kernel::user_paths::OsUserDirs,
            &self.tddy_data_dir,
            &os_user,
            req.project_id.trim(),
        )?;
        let start = on_home_worktree(req, ORCHESTRATOR_ROLE, &project.project_id);
        self.refuse_a_claude_cli_start_up_front(&start)?;
        Ok(start)
    }

    /// Bring a resumed home session's (an orchestrator's or main's) worktree to its project's
    /// trunk, and give the session its **own** home worktree when it still records the project's
    /// shared one — the state a session placed before sessions had their own home worktrees is
    /// in: a detached checkout of its own is ensured at the trunk, its changeset and record are
    /// rewritten to name it, and it resumes there. A session with no such role is left as it is.
    pub(crate) async fn settle_a_resumed_home_sessions_worktree(
        &self,
        os_user: &str,
        metadata: &mut tddy_core::SessionMetadata,
    ) -> Result<(), Status> {
        if !metadata
            .session_role
            .as_deref()
            .is_some_and(tddy_core::session_metadata::is_orchestrator_role)
        {
            return Ok(());
        }
        let (projects_dir, project) = tddy_session_split::service_util::find_registered_project(
            &tddy_projects::project_storage::FileProjectStore::new(self.fs.clone()),
            &tddy_daemon_kernel::user_paths::OsUserDirs,
            &self.tddy_data_dir,
            os_user,
            &metadata.project_id,
        )?;
        let host_git = self.host_git()?;
        let repo_root = tddy_session_split::service_util::project_repo_root_for_user(
            &self.fs, &*host_git, &project, os_user,
        )
        .await?;
        let worktrees_root = tddy_git_api::api::worktree_dir(&repo_root);
        let placed_on_the_shared_home = metadata.repo_path.as_deref().map(std::path::Path::new)
            == Some(home_worktree_path(&worktrees_root, &project.project_id).as_path());
        if placed_on_the_shared_home {
            let trunk = main_branch_ref_of(
                &self.git_program()?,
                &*host_git,
                &*self.fs,
                &projects_dir,
                &project,
            )?;
            let worktree = host_git
                .ensure_session_home_worktree(
                    &self.git_program()?,
                    &*self.fs,
                    HomeWorktreeCut {
                        main_repo: &repo_root,
                        worktrees_root: &worktrees_root,
                        project_id: &project.project_id,
                        session_id: &metadata.session_id,
                        main_branch_ref: &trunk,
                    },
                )
                .map_err(|error| {
                    Status::failed_precondition(format!("the session's home worktree: {error}"))
                })?;
            let sessions_base = tddy_daemon_kernel::user_paths::sessions_base_for_user(
                os_user,
                Some(&self.tddy_data_dir),
            )
            .ok_or_else(|| Status::internal("could not resolve sessions path"))?;
            // The records are rewritten before the resume reads them: the agent spawns where the
            // records now name, and a close of this session later removes what they name.
            let session_dir = unified_session_dir_path(&sessions_base, &metadata.session_id);
            let mut changeset =
                tddy_core::read_changeset_on(&*self.fs, &session_dir).map_err(|e| {
                    Status::internal(format!("the session's changeset cannot be read: {e}"))
                })?;
            let recorded = worktree.to_string_lossy().into_owned();
            changeset.worktree = Some(recorded.clone());
            changeset.repo_path = Some(recorded.clone());
            tddy_core::write_changeset_on(&*self.fs, &session_dir, &changeset).map_err(|e| {
                Status::internal(format!(
                    "recording the session's own home worktree in its changeset failed: {e}"
                ))
            })?;
            metadata.repo_path = Some(recorded);
            tddy_core::session_metadata::write_session_metadata_on(
                &*self.fs,
                &session_dir,
                metadata,
            )
            .map_err(|e| {
                Status::internal(format!(
                    "recording the session's own home worktree in its record failed: {e}"
                ))
            })?;
            log::info!(
                "Resume: orchestrator {} migrated from the project's shared home worktree to its \
                 own at {}",
                metadata.session_id,
                worktree.display()
            );
        }
        let home = metadata
            .repo_path
            .as_deref()
            .map(std::path::PathBuf::from)
            .ok_or_else(|| {
                Status::failed_precondition("the orchestrator has no worktree to resume in")
            })?;
        crate::svc_ensure_project_home::fast_forward_home(
            &self.git_program()?,
            &*host_git,
            &*self.fs,
            &projects_dir,
            &home,
            &project,
        )
    }

    /// The OS user the token's login maps to.
    fn os_user_of(&self, session_token: &str) -> Result<String, Status> {
        let github_user = (self.user_resolver)(session_token)
            .ok_or_else(|| Status::unauthenticated("invalid or expired session"))?;
        self.config
            .os_user_for_github(&github_user)
            .ok_or_else(|| Status::permission_denied("user not mapped to OS user"))
    }
}
