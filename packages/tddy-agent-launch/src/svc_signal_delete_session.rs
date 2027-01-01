use tddy_cli_sessions::tmux::agent_tmux_session_name;
use tddy_core::read_session_metadata_on;
use tddy_core::session_lifecycle::{unified_session_dir_path, validate_session_id_segment};
use tddy_daemon_kernel::user_paths::projects_path_for_user;
use tddy_rpc::{Response, Status};
use tddy_service_interface::proto::session::{
    DeleteSessionRequest, DeleteSessionResponse, SignalSessionRequest, SignalSessionResponse,
};
use tddy_worktree_service_rules::removal::no_worktree_operations;
use tddy_worktree_service_rules::removed_marker::worktree_removal_recorded_on;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use crate::launch_ports::LaunchSessions;
use crate::stop_target::StopTarget;
use crate::terminate_capture::{freeze_captures_dir, CaptureAnnouncer, CaptureStep};

/// What a stop of a session through [`LaunchSessions::terminate_session_dir`] ended as: the
/// line for the answer, the `terminate_session` task it ran as, and how the agent ended.
pub struct TerminationReport {
    pub message: String,
    pub task_id: String,
    pub outcome: StopOutcome,
    /// The capture taken before the kill (`#hard-stop` 2/5); `None` when none was.
    pub capture_path: Option<PathBuf>,
}
use crate::terminate_task::{
    spawn_termination, termination_capture_path, termination_outcome, StopCause, TerminateAgent,
    TERMINATE_TASK_KIND,
};
use tddy_rpc::Request;
use tddy_service_interface::proto::session::{Signal, StopOutcome};

mod target_records;
use target_records::{
    closed_on_its_target, is_target_tmux_run, target_tmux_run_of, target_worktree_of,
};

impl LaunchSessions {
    pub async fn signal_session_at_session_coordinate(
        &self,
        request: Request<SignalSessionRequest>,
    ) -> Result<Response<SignalSessionResponse>, Status> {
        let req = request.into_inner();
        log::debug!(
            "SignalSession: session_id={}, signal={}",
            req.session_id,
            req.signal
        );

        let github_user = (self.user_resolver)(&req.session_token)
            .ok_or_else(|| Status::unauthenticated("invalid or expired session"))?;
        let os_user = &self
            .config
            .os_user_for_github(&github_user)
            .ok_or_else(|| Status::permission_denied("user not mapped to OS user"))?;
        let sessions_base = tddy_daemon_kernel::user_paths::sessions_base_for_user(
            os_user,
            Some(&self.tddy_data_dir),
        )
        .ok_or_else(|| Status::internal("could not resolve sessions path"))?;
        validate_session_id_segment(&req.session_id)
            .map_err(|e| Status::invalid_argument(e.message()))?;

        let session_dir = unified_session_dir_path(&sessions_base, &req.session_id);
        let report = self
            .terminate_session_dir(
                os_user,
                &session_dir,
                &req.session_id,
                req.signal,
                &req.session_token,
                StopCause::Terminate,
            )
            .await?;
        Ok(Response::new(SignalSessionResponse {
            ok: true,
            message: report.message,
            task_id: report.task_id,
            outcome: report.outcome as i32,
            capture_path: report
                .capture_path
                .map(|path| path.display().to_string())
                .unwrap_or_default(),
        }))
    }

    /// Stops the agent of the session in `session_dir` for `signal` as a `terminate_session`
    /// task with `cause` (#hard-stop 1/5): SIGTERM, the configured grace, then SIGKILL, with the
    /// stop answering once the agent is gone. A SIGKILL from the caller runs a task with zero
    /// grace. A local tmux run resolves to its pane, never to the held tmux client: signalling
    /// the client alone left the agent running in tmux for the next resume to re-attach to.
    ///
    /// How a termination through [`Self::terminate_session_dir`] captures an agent still
    /// running when its grace runs out (`#hard-stop` 2/5): `None` for a SIGKILL the caller
    /// asked for, which has no grace to outlive. The announce goes out on the host's
    /// notification bus when one is installed; a stop without one still captures, and still
    /// names the directory in its answer and logs.
    fn capture_step(
        &self,
        os_user: &str,
        session_dir: &Path,
        session_id: &str,
        signal: i32,
    ) -> Option<CaptureStep> {
        if signal == Signal::Sigkill as i32 {
            return None;
        }
        let announce = self.session_notification_bus.as_ref().map(|bus| {
            let sessions_base = tddy_daemon_kernel::user_paths::sessions_base_for_user(
                os_user,
                Some(&self.tddy_data_dir),
            );
            let label = sessions_base
                .as_ref()
                .map(|base| self.session_records.label_for(base, session_id))
                .unwrap_or_else(|| session_id.to_string());
            CaptureAnnouncer {
                bus: Arc::clone(bus),
                session_id: session_id.to_string(),
                os_user: os_user.to_string(),
                label,
            }
        });
        Some(CaptureStep {
            capturer: Arc::clone(&self.capturer),
            into: freeze_captures_dir(session_dir),
            budget: self.config.session_stop.capture_budget(),
            announce,
        })
    }

    /// SIGINT stays a single signal: it interrupts a turn, and the session outlives it. A tmux
    /// run on a target is ended by killing its tmux session there, as before: this daemon holds
    /// no process of it to watch for an exit.
    pub async fn terminate_session_dir(
        &self,
        os_user: &str,
        session_dir: &Path,
        session_id: &str,
        signal: i32,
        session_token: &str,
        cause: StopCause,
    ) -> Result<TerminationReport, Status> {
        if !ends_the_agent(signal) {
            // SIGINT stays a single signal through [`Self::signal_session_dir`]: it interrupts
            // a turn, and the session — and its task list — outlive it.
            let message = self
                .signal_session_dir(session_dir, session_id, signal)
                .await?;
            return Ok(TerminationReport {
                message,
                task_id: String::new(),
                outcome: StopOutcome::Unspecified,
                capture_path: None,
            });
        }
        if is_target_tmux_run(&*self.fs, session_dir) {
            // The agent runs on its target: ended by killing its tmux session there, as before
            // — this daemon holds no process of it to watch for an exit.
            self.end_tmux_run(os_user, session_id, session_dir, session_token)
                .await?;
            // An agent in tmux outlives its client, so no client's exit stopped its followers:
            // its end does.
            self.remote_hook_followers
                .stop_and_remove_log(&*self.fs, session_id)
                .await;
            return Ok(TerminationReport {
                message: format!("tmux session of {session_id} killed"),
                task_id: String::new(),
                outcome: StopOutcome::Unspecified,
                capture_path: None,
            });
        }
        let target = StopTarget::resolve(
            &*self.fs,
            &self.cli_manager,
            &self.sandbox_manager,
            os_user,
            session_dir,
            session_id,
        )
        .await?;
        let Some(target) = target else {
            return Ok(TerminationReport {
                message: format!("session {session_id} has already ended"),
                task_id: String::new(),
                outcome: StopOutcome::AlreadyGone,
                capture_path: None,
            });
        };
        // Before anything is signalled: the main's exit must read as stopped by the daemon,
        // whatever exit status the signalled process answers with.
        self.cli_manager.mark_main_stopping(session_id).await;
        let grace = if signal == Signal::Sigkill as i32 {
            Duration::ZERO
        } else {
            self.config.session_stop.grace()
        };
        let ends_tmux = matches!(
            target,
            StopTarget::Process {
                role: crate::stop_target::ProcessRole::TmuxPane { .. },
                ..
            }
        );
        let capture = self.capture_step(os_user, session_dir, session_id, signal);
        let handle = spawn_termination(
            &*self.task_registry,
            session_id,
            cause,
            TerminateAgent {
                fs: self.fs.clone(),
                target,
                grace,
                cli: Arc::clone(&self.cli_manager),
                session_id: session_id.to_string(),
                capture,
            },
        )
        .await;
        let outcome = termination_outcome(&handle)
            .await
            .map_err(Status::internal)?;
        if ends_tmux {
            self.remote_hook_followers
                .stop_and_remove_log(&*self.fs, session_id)
                .await;
        }
        let capture_path = termination_capture_path(&handle).await;
        Ok(TerminationReport {
            message: format!(
                "session {session_id} stopped as {TERMINATE_TASK_KIND} task {}: {}",
                handle.id,
                outcome.to_proto().as_str_name()
            ),
            task_id: handle.id.0.clone(),
            outcome: outcome.to_proto(),
            capture_path,
        })
    }

    /// Kill the tmux session a tmux-run session's agent runs in: on its target through the shell
    /// the caller's account reaches it with, or here as `os_user`. A session that records no tmux
    /// session has nothing to kill.
    async fn end_tmux_run(
        &self,
        os_user: &str,
        session_id: &str,
        session_dir: &Path,
        session_token: &str,
    ) -> Result<(), Status> {
        match target_tmux_run_of(&*self.fs, session_dir) {
            Some(target) => {
                self.end_target_tmux_run(&target, session_id, session_token)
                    .await
            }
            None => kill_recorded_tmux_session(&self.fs, os_user, session_id, session_dir).await,
        }
    }

    pub async fn delete_session_at_session_coordinate(
        &self,
        request: Request<DeleteSessionRequest>,
    ) -> Result<Response<DeleteSessionResponse>, Status> {
        let req = request.into_inner();
        let session_id = req.session_id.trim();
        if session_id.is_empty() {
            return Err(Status::invalid_argument("session_id is required"));
        }
        log::debug!("DeleteSession: requested session_id={}", session_id);
        let os_user = self.os_user_of_session_token(&req.session_token)?;
        self.delete_session_as(&os_user, session_id, &req.session_token)
            .await
    }

    /// The OS user a session token's caller is mapped to.
    pub(crate) fn os_user_of_session_token(&self, session_token: &str) -> Result<String, Status> {
        let github_user = (self.user_resolver)(session_token)
            .ok_or_else(|| Status::unauthenticated("invalid or expired session"))?;
        self.config
            .os_user_for_github(&github_user)
            .ok_or_else(|| Status::permission_denied("user not mapped to OS user"))
    }

    /// Ends the session's agent through a `terminate_session` task labelled as a delete, and
    /// waits for it — before [`Self::forget_session_state`] cancels everything the session
    /// holds (`#hard-stop` 1/5). Best-effort: a stop that cannot even start (an unreadable
    /// record, an already-gone agent) is logged, and the delete still tears the session down —
    /// the cancels below end whatever is left.
    async fn stop_session_agent_with_termination(
        &self,
        os_user: &str,
        session_id: &str,
        session_token: &str,
        session_dir: &Path,
    ) {
        match self
            .terminate_session_dir(
                os_user,
                session_dir,
                session_id,
                Signal::Sigterm as i32,
                session_token,
                StopCause::Delete,
            )
            .await
        {
            Ok(report) => log::info!(
                "DeleteSession: session {session_id} stopped as {} task {}: {}",
                TERMINATE_TASK_KIND,
                report.task_id,
                report.message,
            ),
            Err(status) => log::warn!(
                "DeleteSession: session {session_id} could not be stopped as a termination task ({}); the delete still cancels what it holds",
                status.message(),
            ),
        }
    }

    /// The teardown [`Self::delete_session_at_session_coordinate`] runs once the caller is resolved
    /// to `os_user`, so a start that carried no session token (an operator start) can remove what it
    /// created by its OS user.
    ///
    /// `session_token` is the credential the session's start carried. The split codebase half and the
    /// agent clones are deleted on the peers that hold them, and a peer authenticates that delete by
    /// this token: a start that carried none gets its peer-held parts refused, never skipped.
    pub(crate) async fn delete_session_as(
        &self,
        os_user: &str,
        session_id: &str,
        session_token: &str,
    ) -> Result<Response<DeleteSessionResponse>, Status> {
        // A close of the session holds it until it ends: the delete would take the directory the
        // close records its outcome in.
        self.session_closes.refuse_while_closing(session_id)?;
        let sessions_base = self.sessions_base_for_delete(os_user)?;
        // A host that cannot remove the session's worktree refuses here, before a process is ended
        // or a peer is asked anything.
        self.refuse_a_delete_that_cannot_remove_the_worktree(&sessions_base, session_id)?;
        // Every part a peer holds is checked before anything here is torn down: a delete one of
        // them would refuse is refused with the session and its agent still running.
        self.refuse_a_delete_a_peer_would_refuse(&sessions_base, session_id)
            .await?;
        // The agent of a tmux-run session lives in its tmux session, so that is killed before
        // anything else of the session is torn down: a refused kill refuses the delete with the
        // session intact, and a retry kills whatever is left.
        let session_dir = unified_session_dir_path(&sessions_base, session_id);
        // The agent gets its SIGTERM grace before anything the session holds is cancelled: the
        // PTY cancel below sends SIGTERM and SIGKILL back to back, so no agent would get to
        // shut down if it ran first (#hard-stop 1/5).
        self.stop_session_agent_with_termination(os_user, session_id, session_token, &session_dir)
            .await;
        // A close ended every tab and checked each gone — on the target too — before it recorded
        // the removal (its `worktree-removed` marker): a target that can no longer be reached must
        // not keep the record from going, so a closed session's tmux on its target is not asked
        // for again. Here, the kill is cheap and still runs.
        self.end_everything_running(os_user, session_id, session_token, &session_dir)
            .await?;
        // A worktree kept after the delete (`keep_worktree_on_delete`) must not keep pointing a
        // shell-run `tddy-tools` at a session that is gone.
        remove_session_pointer(&self.fs, session_id, &sessions_base, os_user).await;
        let projects_dir_opt = projects_path_for_user(os_user, Some(&self.tddy_data_dir));
        // A split session's worktree lives on another daemon, which must lose it first: deleting
        // this side alone would leave a checkout on a host with no session left to reclaim it. A
        // failure to reach that daemon fails the delete rather than silently dropping its half.
        self.delete_what_peers_hold(session_id, session_token, &sessions_base)
            .await?;
        // Every admission this session minted is void with the session: a mirror that re-admits
        // after the delete must be refused, and `revoke_all_for_session` is the bulk revocation
        // that does it. (Per-daemon revocation on the last detach is in `tear_down_agent_clone`;
        // this is the session-wide sweep that catches admissions whose clones were already gone.)
        self.forget_session_state(session_id).await;
        self.session_rooms.close(session_id.trim());
        // A target session's hook log is followed from here: stop its follower and remove the
        // log on its target before its record and worktree go.
        self.remote_hook_followers
            .stop_and_remove_log(&*self.fs, session_id)
            .await;
        // A target session's worktree is on its target, where the local deletion below cannot
        // reach. It is removed first, while the record naming it is still on disk: a target that
        // refuses the removal refuses the delete with the session's record intact, so a retry can
        // still name what to remove. One already gone — removed by a close, or outside the
        // daemon — counts as removed.
        self.remove_the_target_worktree(session_token, session_dir)
            .await?;
        let projects = tddy_projects::project_storage::FileProjectStore::new(self.fs.clone());
        tddy_session_split::as_user_session_deletion::delete_session_directory_as_user(
            tddy_session_split::as_user_session_deletion::AsUserDeletion {
                git: &self.git_program()?,
                fs: &self.fs,
                worktrees: self.worktrees.as_deref(),
                records: &*self.session_records,
            },
            os_user,
            &sessions_base,
            session_id,
            projects_dir_opt.as_deref().map(|dir| {
                (
                    &projects as &dyn tddy_projects::project_storage::ProjectStore,
                    dir,
                )
            }),
        )
        .await?;
        log::info!("DeleteSession: successfully removed session {}", session_id);
        Ok(Response::new(DeleteSessionResponse { ok: true }))
    }

    /// End what still runs of the session: its tmux-run main — but not on the target of a closed
    /// session — then every other tab and every conversation.
    async fn end_everything_running(
        &self,
        os_user: &str,
        session_id: &str,
        session_token: &str,
        session_dir: &std::path::Path,
    ) -> Result<(), Status> {
        if closed_on_its_target(&*self.fs, session_dir) {
            log::info!(
                "DeleteSession: {session_id} was closed, which ended its tmux session on its \
                 target; the target is not asked again"
            );
        } else {
            self.end_tmux_run(os_user, session_id, session_dir, session_token)
                .await?;
        }
        // Every other tab and every conversation goes the same way, for the same reason: a tab's
        // tmux session, here or on the target, would keep its agent running with no session left
        // to reclaim it.
        self.session_tabs
            .end_tabs_and_conversations(session_id, session_token)
            .await?;
        Ok(())
    }

    /// Delete what other daemons hold for the session: its split codebase half, then every agent
    /// clone.
    async fn delete_what_peers_hold(
        &self,
        session_id: &str,
        session_token: &str,
        sessions_base: &std::path::Path,
    ) -> Result<(), Status> {
        self.split_sessions
            .delete_paired_codebase_session(sessions_base, session_id, session_token)
            .await?;
        // Every clone this session's roster created, on every host that built one — including hosts
        // the operator never looked at. Refused rather than continued if one cannot be reached, for
        // the same reason the paired workspace above is: a delete that succeeded here while a
        // checkout survived elsewhere is exactly the silent leak this is for.
        self.agent_roster
            .tear_down_every_agent_clone(session_id, session_token)
            .await?;
        Ok(())
    }

    /// The refusal of a delete this host could not finish: the session records a worktree of its
    /// own and no worktree operations were given to remove it with.
    fn refuse_a_delete_that_cannot_remove_the_worktree(
        &self,
        sessions_base: &std::path::Path,
        session_id: &str,
    ) -> Result<(), Status> {
        if self.worktrees.is_some() {
            return Ok(());
        }
        let session_dir = unified_session_dir_path(sessions_base, session_id);
        // The worktree a delete would remove: the recorded `repo_path`, when the session's kind owns
        // one and its changeset records it as the worktree cut for it.
        let worktree = read_session_metadata_on(&*self.fs, &session_dir)
            .ok()
            .filter(|metadata| {
                self.session_records.worktree_removal_applies_to(
                    metadata.session_type.as_deref().unwrap_or_default(),
                )
            })
            .and_then(|metadata| metadata.repo_path)
            .filter(|worktree| {
                self.session_records
                    .records_its_own_worktree(&session_dir, Path::new(worktree))
            });
        match worktree {
            Some(worktree) => Err(no_worktree_operations(&format!(
                "the delete of session {session_id}, whose worktree {worktree} would be left behind,"
            ))),
            None => Ok(()),
        }
    }

    /// Remove the session's worktree on its target, while its record still names it.
    async fn remove_the_target_worktree(
        &self,
        session_token: &str,
        session_dir: std::path::PathBuf,
    ) -> Result<(), Status> {
        if let Some((target, worktree)) = target_worktree_of(&*self.fs, &session_dir) {
            // The shell is resolved with the caller's account, as the start resolves it, so a
            // Coder target's worktree is removed on its workspace too.
            let subject = (self.user_resolver)(session_token).unwrap_or_default();
            let shell = crate::opencode_cli_spawn::session_start::shell_for_session_target(
                &target,
                &subject,
                self.coder_credentials.as_ref(),
            )?;
            self.host_worktrees(&format!("the removal of the target worktree {worktree}"))?
                .remove_target_worktree(shell.as_ref(), &worktree)
                .await?;
        }
        Ok(())
    }

    /// Kill the tmux session a target session's agent runs in on its target
    /// ([`crate::remote_agent_launch::end_target_tmux_session`]), through the shell the caller's
    /// account reaches it with — as the start resolved it. A target that cannot be reached, or a tmux
    /// that refuses the kill, refuses the delete with the session intact.
    async fn end_target_tmux_run(
        &self,
        target: &tddy_core::SessionTarget,
        session_id: &str,
        session_token: &str,
    ) -> Result<(), Status> {
        let subject = (self.user_resolver)(session_token).unwrap_or_default();
        let shell = crate::opencode_cli_spawn::session_start::shell_for_session_target(
            target,
            &subject,
            self.coder_credentials.as_ref(),
        )?;
        crate::remote_agent_launch::end_target_tmux_session(shell.as_ref(), session_id)
            .await
            .map_err(|e| {
                Status::unavailable(format!(
                    "could not kill the session's tmux session on its target: {e}"
                ))
            })
    }

    fn sessions_base_for_delete(&self, os_user: &str) -> Result<std::path::PathBuf, Status> {
        let sessions_base = tddy_daemon_kernel::user_paths::sessions_base_for_user(
            os_user,
            Some(&self.tddy_data_dir),
        )
        .ok_or_else(|| Status::internal("could not resolve sessions path"))?;
        log::debug!(
            "DeleteSession: resolved sessions_base={:?} for os_user={}",
            sessions_base,
            os_user
        );
        Ok(sessions_base)
    }

    async fn forget_session_state(&self, session_id: &str) {
        let revoked = self.session_admissions.revoke_all_for_session(session_id);
        if revoked > 0 {
            log::info!("revoked {revoked} admission(s) for session {session_id} on session delete");
        }
        // The other direction: this daemon may be *holding* a clone, whose workspace session is the
        // one being deleted. Forgetting it before the directory goes is what stops a tool call
        // arriving a moment later from being served out of a checkout that no longer exists.
        self.hosted_agent_clones.forget_checkout(session_id);
        // The conversation this daemon was tailing goes with the session: its consumer task exits on
        // the next record rather than holding a subscription for the daemon's life, and a session id
        // reused later starts from nothing observed instead of the deleted session's last call.
        self.session_agent_inference.forget(session_id);
        // Its tool session (if it ran one) stops being answered on its user's host-session socket:
        // a token request naming it is refused from here on, and the daemon stops holding the
        // start's session token for it.
        self.host_session_sockets.registry().unregister(session_id);
        // Every terminal of the session — its main agent and each tab — is stopped with it: the
        // recorded pid is not signalled, since nothing guarantees it still names this session. Its
        // terminal's recording ends with it, before the directory it is written into goes.
        self.cli_manager.stop_session_for_delete(session_id).await;
        if let Some(sandbox) = self.sandbox_manager.get(session_id).await {
            sandbox.stop();
        }
        let _ = self.sandbox_manager.remove(session_id).await;
        // Each jailed shell tab runs a runner of its own: none outlives the session's delete.
        self.tab_jails.stop_session(session_id).await;
        // The workspace jail goes the same way, and *before* the directory does: the jail is a live
        // process holding the worktree open, so a jail left registered would go on running against
        // a checkout that no longer exists — for the rest of this daemon's life, since the registry
        // is the only thing holding it. Dropping the last handle stops it.
        if let Some(jail) = self.workspace_sandboxes.remove(session_id).await {
            jail.stop();
        }
    }

    /// Refuses a delete of `session_id` that one of its peer-held parts would refuse, before
    /// [`Self::delete_session_as`] tears anything down: a codebase half on another daemon
    /// (`SplitSessions::refuse_an_unreachable_paired_codebase`) or
    /// an agent clone (`AgentRoster::refuse_an_unreachable_clone_host`) while
    /// this daemon cannot reach the common room. What only the peer can answer — reachable now,
    /// failing at the delete — still fails after the local teardown began (`#agent-tools 30/32`).
    pub(crate) async fn refuse_a_delete_a_peer_would_refuse(
        &self,
        sessions_base: &Path,
        session_id: &str,
    ) -> Result<(), Status> {
        self.split_sessions
            .refuse_an_unreachable_paired_codebase(sessions_base, session_id)
            .await?;
        self.agent_roster
            .refuse_an_unreachable_clone_host(session_id)
            .await?;
        Ok(())
    }
}

async fn remove_session_pointer(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    session_id: &str,
    sessions_base: &std::path::Path,
    os_user: &str,
) {
    let session_dir = unified_session_dir_path(sessions_base, session_id);
    remove_recorded_session_pointer(fs, &session_dir, os_user).await;
}

/// The pointer host a session's record names: its target when it has one (the agent ran there),
/// else its ssh exec host, else this host — in the session user's own session home when the
/// session ran as another OS user than this daemon's on a supervised host.
fn pointer_host_of(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    metadata: &tddy_core::SessionMetadata,
    os_user: &str,
    session_dir: &Path,
) -> crate::cli_session_pointer::PointerHost {
    match crate::remote_agent_launch::target_config_host(metadata.target.as_ref()) {
        Some(alias) => crate::cli_session_pointer::PointerHost::of(Some(alias)),
        None => match metadata.ssh_config_host.as_deref() {
            Some(alias) => crate::cli_session_pointer::PointerHost::of(Some(alias)),
            None => crate::cli_session_pointer::PointerHost::of_local(
                fs,
                os_user,
                &metadata.session_id,
                session_dir,
            ),
        },
    }
}

/// Remove the session pointer ([`crate::cli_session_pointer`]) of the session in `session_dir` —
/// `<session_dir>/session.json` on this host, its target-absolute session-home file on the target
/// it records (its session `target`, or its `ssh_config_host`, reached through the ssh client
/// `ssh`), the whole session home in the session user's own `~/.tddy` when it ran as another OS
/// user here — if it records one.
pub(crate) async fn remove_recorded_session_pointer(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    session_dir: &Path,
    os_user: &str,
) {
    let Ok(metadata) = read_session_metadata_on(&**fs, session_dir) else {
        return;
    };
    crate::cli_session_pointer::remove_session_pointer(
        &**fs,
        session_dir,
        &metadata.session_id,
        &pointer_host_of(fs, &metadata, os_user, session_dir),
    )
    .await;
}

/// The target of a session whose agent ran in tmux there: its record names both a target and a
/// tmux session. `None` for a session that ran here, or ran on its target without tmux.
/// Whether `signal` (a `Signal` proto value) asks the agent to stop: SIGTERM or SIGKILL. SIGINT
/// interrupts a turn and leaves the session running.
fn ends_the_agent(signal: i32) -> bool {
    use tddy_service_interface::proto::session::Signal;
    matches!(
        Signal::try_from(signal),
        Ok(Signal::Sigterm) | Ok(Signal::Sigkill)
    )
}

/// [`remove_recorded_session_pointer`], reaching an ssh target through the ssh client `ssh`.
#[allow(dead_code)]
pub(crate) async fn remove_recorded_session_pointer_through(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    ssh: &Path,
) {
    let Ok(metadata) = read_session_metadata_on(fs, session_dir) else {
        return;
    };
    crate::cli_session_pointer::remove_session_pointer(
        fs,
        session_dir,
        &metadata.session_id,
        &crate::cli_session_pointer::PointerHost::through(ssh, metadata.ssh_config_host.as_deref()),
    )
    .await;
}

/// Kill the tmux session that a tmux-run session's agent runs in, as the OS user the session runs as,
/// before the session is deleted, and end the agent its pane ran — which a tmux kill alone leaves
/// running when it ignores SIGHUP ([`crate::tmux_agent_end::end_tmux_run_agent`], checked against
/// the agent's start its tab roster recorded). A session that records no tmux session has nothing
/// to kill, and killing a tmux session that is already gone is not an error.
///
/// When `.session.yaml` cannot be read the recorded name is not available, but the name is derived
/// from the session id ([`agent_tmux_session_name`]), so that name is killed: the session may have
/// been tmux-run, and a tmux session left behind would keep its agent running with nothing to
/// reclaim it. A host where tmux cannot be run at all is logged and does not block deleting the
/// broken session, since a session that was never tmux-run cannot have a tmux session to leak.
async fn kill_recorded_tmux_session(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    os_user: &str,
    session_id: &str,
    session_dir: &Path,
) -> Result<(), Status> {
    if !session_dir.is_dir() {
        // Nothing of this session is on this daemon: the directory check in the delete refuses it.
        return Ok(());
    }
    let (name, recorded) = match read_session_metadata_on(&**fs, session_dir) {
        Ok(metadata) => match metadata.tmux_session {
            Some(name) => (name, true),
            None => return Ok(()),
        },
        Err(error) => {
            log::warn!(
                "DeleteSession: no readable .session.yaml in {}, killing the tmux session named by the id: {error}",
                session_dir.display()
            );
            (agent_tmux_session_name(session_id), false)
        }
    };
    let recorded_start = crate::tmux_main_roster::recorded_tmux_main_start(&**fs, session_dir)
        .unwrap_or_else(|error| {
            log::warn!(
                "DeleteSession: the agent start of {session_id} is unreadable, so the start read before the kill is used: {error:#}"
            );
            None
        });
    let killed = crate::tmux_agent_end::end_tmux_run_agent(
        fs,
        os_user,
        &name,
        recorded_start,
        crate::tmux_agent_end::AGENT_END_GRACE,
    )
    .await;
    match killed {
        Ok(()) => Ok(()),
        Err(error) if recorded => Err(Status::internal(format!(
            "could not kill the session's tmux session: {error}"
        ))),
        Err(error) => {
            log::warn!(
                "DeleteSession: could not look for the tmux session of {session_id}, whose metadata is unreadable: {error}"
            );
            Ok(())
        }
    }
}

pub use crate::svc_signal_session::signal_held_session;
