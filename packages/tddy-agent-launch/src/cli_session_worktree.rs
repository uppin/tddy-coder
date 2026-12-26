//! The worktree and semantic index a daemon-hosted CLI harness session (`cursor-cli`,
//! `opencode-cli`) starts in: cut for the session from a registered project, or the client's own
//! checkout named by `repo_path`.

use std::path::{Path, PathBuf};
use std::time::Duration;
use tddy_git_exec_contract::GitProgram;

use tddy_projects::project_storage::ProjectData;
use tddy_rpc::Status;
use tddy_service::proto::session::start_phase::Step as StartStep;
use tddy_session_files::attachment_progress::AttachmentProgressSink;

use crate::work_queue_parent::SpawnWorkQueueParent;
use crate::worktree_source::{
    refuse_a_home_checkout_path, session_worktree_source, WorktreeSource,
};

/// What a start needs to provision its worktree.
pub(crate) struct CliWorktreeStart<'a> {
    /// The session type being started, named in refusals and logs.
    pub session_type: &'static str,
    /// The standing role the start carries (`project-home`, `orchestrator`, or none).
    pub session_role: &'a str,
    /// Names the worktree cut in the error a failure of it reports.
    pub cut_label: &'static str,
    pub session_id: &'a str,
    pub session_dir: &'a Path,
    pub sessions_base: &'a Path,
    pub tddy_data_dir: &'a Path,
    pub os_user: &'a str,
    pub project_id: &'a str,
    /// Client-supplied local checkout; when non-empty it wins over `project_id`.
    pub repo_path: &'a str,
    pub branch_worktree_intent: &'a str,
    pub new_branch_name: &'a str,
    pub selected_integration_base_ref: &'a str,
    pub selected_branch_to_work_on: &'a str,
    pub create_remote_branch: bool,
    /// The intent the session's changeset recorded.
    pub intent: tddy_core::BranchWorktreeIntent,
    pub timeout: Duration,
    /// The ssh `Host` alias the checkout lives on (`StartSessionRequest.ssh_config_host`); empty cuts
    /// a worktree on this host. The remote checkout is cloned from the project's git url.
    pub ssh_alias: &'a str,
    /// The shell that reaches the session's target, when it named one: the checkout is cut on
    /// the target through it, whatever transport reaches it. Takes precedence over `ssh_alias`.
    pub shell: Option<std::sync::Arc<dyn tddy_remote_shell::RemoteShell>>,
}

/// The worktree a CLI harness session runs in, and the project it belongs to.
pub(crate) struct CliWorktree {
    pub path: PathBuf,
    /// `None` for a client-supplied checkout, which belongs to no project.
    pub project: Option<ProjectData>,
}

/// Cut the session's worktree from its registered project and link its branch to the stack node,
/// or adopt the client-supplied `repo_path` directly (never removed on session end).
pub(crate) async fn provision_cli_worktree(
    git: &GitProgram,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    start: &CliWorktreeStart<'_>,
    work_queue_parent: &SpawnWorkQueueParent<'_>,
    progress: &AttachmentProgressSink,
    worktree_cut: Option<&std::sync::Arc<dyn tddy_session_split::worktree_cut::WorktreeCut>>,
) -> Result<CliWorktree, Status> {
    let session_type = start.session_type;
    // A project-home or orchestrator session is placed in its own home worktree — a detached
    // checkout of the project's repository at its trunk, cut for this session alone — never on the
    // project's shared home, which one session's close or delete must not be able to remove under
    // the others (`docs/dev/1-WIP/2026-11-29-session-close-keeps-unowned-worktree.md`).
    if tddy_core::session_metadata::is_orchestrator_role(start.session_role) {
        return cut_session_home_worktree(git, fs, start, progress).await;
    }
    match session_worktree_source(start.repo_path, start.project_id) {
        WorktreeSource::Project(pid) => {
            if pid.is_empty() {
                return Err(Status::invalid_argument(format!(
                    "project_id is required for {session_type} sessions"
                )));
            }
            let (projects_dir, project) =
                tddy_session_split::service_util::find_registered_project(
                    &**fs,
                    start.tddy_data_dir,
                    start.os_user,
                    &pid,
                )?;
            let repo_root = tddy_session_split::service_util::project_repo_root_for_user(
                fs,
                &project,
                start.os_user,
            )
            .await?;
            let chain_base_ref = work_queue_parent
                .chain_base_ref(
                    start.os_user,
                    &pid,
                    start.sessions_base,
                    &repo_root,
                    start.new_branch_name,
                    start.selected_integration_base_ref,
                )
                .await?;
            progress.begin_phase(StartStep::Worktree);
            let path = cut_worktree(
                &CutHost {
                    git,
                    fs,
                    worktree_cut,
                },
                start,
                &repo_root,
                &project.git_url,
                chain_base_ref,
                progress,
            )
            .await?;
            progress.end_phase(StartStep::Worktree);
            // The child's branch now exists, so the planned node it materializes can record it —
            // which is what makes that node's descendants spawnable at all, since they base onto
            // `<remote>/<branch>` (`WorkQueue::base_ref_for_spawn`).
            //
            // Keyed on the branch the session's changeset records rather than on the requested name
            // — it may carry a collision suffix — and a failed link is logged, not raised (D36).
            let spawned_branch = crate::supervised_start_checks::resolved_spawned_branch(
                git,
                fs,
                start.session_dir,
                start.branch_worktree_intent,
                start.new_branch_name,
                start.selected_branch_to_work_on,
                &pid,
                &projects_dir,
                &repo_root,
                start.os_user,
            )
            .await?;
            work_queue_parent
                .link_spawned_branch_without_failing_the_spawn(
                    start.sessions_base,
                    &spawned_branch,
                    start.session_id,
                )
                .await;
            Ok(CliWorktree {
                path,
                project: Some(project),
            })
        }
        WorktreeSource::RepoPath(path) => {
            // Supervised cross-user: the checkout lives under `os_user`'s home, which
            // this process cannot traverse — verify it through their shell instead.
            if let Some(shell) =
                tddy_session_split::service_util::supervised_shell_for_user(fs, start.os_user)
            {
                let exists = tddy_git::as_user_worktree::check_repo_dir_exists(&shell, &path)
                    .await
                    .map_err(Status::internal)?;
                if !exists {
                    return Err(Status::invalid_argument(format!(
                        "repo_path {} is not a directory",
                        path.display()
                    )));
                }
                refuse_a_home_checkout_path(&path)?;
                log::info!(
                    target: "tddy_daemon::cli_session_worktree",
                    "{session_type} {}: using client-supplied repo_path {} directly as worktree (not daemon-managed; not removed on session end)",
                    start.session_id,
                    path.display()
                );
                return Ok(CliWorktree {
                    path: path.clone(),
                    project: None,
                });
            }
            let canonical = fs.canonicalize(&path).map_err(|e| {
                Status::invalid_argument(format!(
                    "repo_path {} is not accessible: {e}",
                    path.display()
                ))
            })?;
            // `metadata_follow`, as before: `is_dir` follows a link.
            if !matches!(fs.metadata_follow(&canonical), Ok(m) if m.kind == tddy_fs_contract::FsKind::Dir)
            {
                return Err(Status::invalid_argument(format!(
                    "repo_path {} is not a directory",
                    canonical.display()
                )));
            }
            refuse_a_home_checkout_path(&canonical)?;
            log::info!(
                target: "tddy_daemon::cli_session_worktree",
                "{session_type} {}: using client-supplied repo_path {} directly as worktree (not daemon-managed; not removed on session end)",
                start.session_id,
                canonical.display()
            );
            Ok(CliWorktree {
                path: canonical,
                project: None,
            })
        }
    }
}

/// A project-home or orchestrator session's own home worktree: a detached checkout of its
/// project's repository at the project's trunk ref, cut for this session alone under
/// `<repo>/.worktrees/<project_id>/homes/<session_id>`, and recorded in the changeset the way
/// every daemon cut records itself — so a close removes it when nothing else works in it
/// (`records_its_own_worktree`), and a delete removes it with the session.
async fn cut_session_home_worktree(
    git: &GitProgram,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    start: &CliWorktreeStart<'_>,
    progress: &AttachmentProgressSink,
) -> Result<CliWorktree, Status> {
    let session_type = start.session_type;
    if start.project_id.trim().is_empty() {
        return Err(Status::invalid_argument(format!(
            "project_id is required for {session_type} sessions"
        )));
    }
    let (projects_dir, project) = tddy_session_split::service_util::find_registered_project(
        &**fs,
        start.tddy_data_dir,
        start.os_user,
        start.project_id,
    )?;
    let repo_root =
        tddy_session_split::service_util::project_repo_root_for_user(fs, &project, start.os_user)
            .await?;
    let trunk = tddy_projects::project_storage::effective_integration_base_ref_for_project(
        git,
        &**fs,
        &projects_dir,
        &project.project_id,
    )
    .map_err(|e| {
        Status::failed_precondition(format!(
            "resolving the main branch ref of project {}: {e}",
            project.project_id
        ))
    })?;
    progress.begin_phase(StartStep::Worktree);
    let supervised_shell =
        tddy_session_split::service_util::supervised_shell_for_user(fs, start.os_user);
    let worktree = if let Some(shell) = &supervised_shell {
        tddy_git::as_user_worktree::ensure_home_worktree_via_shell(
            shell,
            &repo_root,
            &project.project_id,
            start.session_id,
            &trunk,
        )
        .await
        .map_err(|e| Status::failed_precondition(format!("home worktree: {e}")))?
    } else {
        let repo_root = repo_root.clone();
        let project_id = project.project_id.clone();
        let session_id = start.session_id.to_string();
        let trunk = trunk.clone();
        let git = git.clone();
        let fs = fs.clone();
        tokio::task::spawn_blocking(move || {
            tddy_worktree_service::home_worktree::ensure_session_home_worktree(
                &git,
                &*fs,
                &repo_root,
                &tddy_core::worktree_dir(&repo_root),
                &project_id,
                &session_id,
                &trunk,
            )
        })
        .await
        .map_err(|e| Status::internal(format!("the home worktree was not cut: {e}")))?
        .map_err(|error| Status::failed_precondition(format!("home worktree: {error}")))?
    };
    // The cut is recorded the way `setup_worktree_for_session` records one — its worktree and
    // checkout, no branch of its own: the home worktree is detached.
    let mut changeset = tddy_core::read_changeset_on(&**fs, start.session_dir)
        .map_err(|e| Status::internal(format!("reading the start's changeset failed: {e}")))?;
    let recorded = worktree.to_string_lossy().into_owned();
    changeset.worktree = Some(recorded.clone());
    changeset.repo_path = Some(recorded.clone());
    tddy_core::write_changeset_on(&**fs, start.session_dir, &changeset).map_err(|e| {
        Status::internal(format!(
            "recording the home worktree in the changeset failed: {e}"
        ))
    })?;
    // Detached, the worktree is on no branch: the start's progress names the trunk ref it was
    // cut at, and the commit it was cut from.
    let base = match &supervised_shell {
        Some(shell) => cut_base_via_shell(shell, &worktree).await?,
        None => tddy_worktree_service::base_freshness::CutBase::of_worktree(git, &worktree)
            .map_err(|e| Status::internal(format!("reading the cut's base commit failed: {e}")))?,
    };
    progress.worktree_ready(&trunk, &recorded, &base);
    progress.end_phase(StartStep::Worktree);
    Ok(CliWorktree {
        path: worktree,
        project: Some(project),
    })
}

/// What a session's worktree is cut with on this host.
struct CutHost<'a> {
    git: &'a GitProgram,
    fs: &'a std::sync::Arc<dyn tddy_fs_contract::Fs>,
    worktree_cut: Option<&'a std::sync::Arc<dyn tddy_session_split::worktree_cut::WorktreeCut>>,
}

async fn cut_worktree(
    host: &CutHost<'_>,
    start: &CliWorktreeStart<'_>,
    repo_root: &Path,
    git_url: &str,
    chain_base_ref: Option<String>,
    progress: &AttachmentProgressSink,
) -> Result<PathBuf, Status> {
    let &CutHost {
        git,
        fs,
        worktree_cut,
    } = host;
    let worktree_base_ref =
        tddy_core::select_worktree_base_ref(start.selected_integration_base_ref, chain_base_ref);
    let wt = if let Some(shell) = &start.shell {
        let recorded = recorded_by(shell.clone(), progress);
        remote_worktree_through(
            &**fs,
            start,
            git_url,
            &recorded,
            worktree_base_ref,
            progress,
        )
        .await?
    } else if start.ssh_alias.is_empty() {
        let cut = tddy_session_split::worktree_cut::run_worktree_cut(
            git,
            fs,
            worktree_cut,
            start.timeout,
            start.cut_label,
            tddy_session_split::worktree_cut::WorktreeCutRequest {
                repo_root,
                session_dir: start.session_dir,
                base_ref: worktree_base_ref,
                os_user: start.os_user,
            },
        )
        .await?;
        announce_local_cut(git, fs, &cut, progress, start.os_user).await?;
        cut
    } else {
        remote_worktree(&**fs, start, git_url, worktree_base_ref, progress).await?
    };
    tddy_session_split::service_util::push_new_branch_to_origin_if_requested(
        git,
        fs,
        start.create_remote_branch,
        start.intent,
        start.session_dir,
        &wt,
        start.timeout,
        start.os_user,
    )
    .await?;
    Ok(wt)
}

/// `CutBase` of `worktree` read through `shell` (supervised cross-user cuts).
async fn cut_base_via_shell(
    shell: &dyn tddy_remote_shell::RemoteShell,
    worktree: &Path,
) -> Result<tddy_worktree_service::base_freshness::CutBase, Status> {
    use tddy_remote_shell::ExecRequest;
    let (commit, _) =
        tddy_git::as_user_worktree::read_worktree_head_and_branch_via_shell(shell, worktree)
            .await
            .map_err(|e| Status::internal(format!("reading the cut's base commit failed: {e}")))?;
    let quoted = format!("'{}'", worktree.to_string_lossy().replace('\'', "'\\''"));
    let behind = match shell
        .exec(ExecRequest::new(format!(
            "git -C {quoted} rev-list --count 'HEAD..@{{upstream}}'"
        )))
        .await
    {
        Ok(out) if out.status == 0 => String::from_utf8_lossy(&out.stdout)
            .trim()
            .parse::<u32>()
            .unwrap_or(0),
        _ => 0,
    };
    Ok(tddy_worktree_service::base_freshness::CutBase { commit, behind })
}

/// Report the local cut at `worktree` — its branch, and the commit it was cut from — to the start's
/// progress.
async fn announce_local_cut(
    git: &GitProgram,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    worktree: &Path,
    progress: &AttachmentProgressSink,
    os_user: &str,
) -> Result<(), Status> {
    use tddy_worktree_service::base_freshness::{branch_of_worktree, CutBase};
    if let Some(shell) = tddy_session_split::service_util::supervised_shell_for_user(fs, os_user) {
        let base = cut_base_via_shell(&shell, worktree).await?;
        let (_, branch) =
            tddy_git::as_user_worktree::read_worktree_head_and_branch_via_shell(&shell, worktree)
                .await
                .map_err(|e| Status::internal(format!("reading the cut's branch failed: {e}")))?;
        progress.worktree_ready(&branch, &worktree.to_string_lossy(), &base);
        return Ok(());
    }
    let base = CutBase::of_worktree(git, worktree)
        .map_err(|e| Status::internal(format!("reading the cut's base commit failed: {e}")))?;
    let branch = branch_of_worktree(git, worktree)
        .map_err(|e| Status::internal(format!("reading the cut's branch failed: {e}")))?;
    progress.worktree_ready(&branch, &worktree.to_string_lossy(), &base);
    Ok(())
}

/// The session's checkout on the ssh target `start.ssh_alias`, cloned from `git_url`.
async fn remote_worktree(
    fs: &dyn tddy_fs_contract::Fs,
    start: &CliWorktreeStart<'_>,
    git_url: &str,
    base_ref: Option<String>,
    progress: &AttachmentProgressSink,
) -> Result<PathBuf, Status> {
    let shell = recorded_by(
        std::sync::Arc::new(tddy_remote_shell::SshShell::new(start.ssh_alias)),
        progress,
    );
    remote_worktree_through(fs, start, git_url, &shell, base_ref, progress).await
}

/// `shell`, reporting each command it runs to the start's progress, which is how the start's record
/// comes to list them.
///
/// The reports hold the progress stream only weakly: a recorded shell a session keeps past its
/// start (its pointer's removal on exit, its hook follower) neither keeps the start's stream open
/// nor reports anything once the start is over.
pub(crate) fn recorded_by(
    shell: std::sync::Arc<dyn tddy_remote_shell::RemoteShell>,
    progress: &AttachmentProgressSink,
) -> tddy_remote_shell::RecordedShell {
    tddy_remote_shell::RecordedShell::new(
        shell,
        std::sync::Arc::new(ProgressCalls(
            progress
                .tx
                .as_ref()
                .map(tokio::sync::mpsc::UnboundedSender::downgrade),
        )),
    )
}

/// A [`tddy_remote_shell::RemoteCallSink`] that turns a call's report into the start's
/// `remote_call` event, while the start's progress stream is still open.
struct ProgressCalls(
    Option<
        tokio::sync::mpsc::WeakUnboundedSender<
            Result<tddy_service::proto::session::StartSessionEvent, Status>,
        >,
    >,
);

impl tddy_remote_shell::RemoteCallSink for ProgressCalls {
    fn started(&self, call: tddy_remote_shell::RemoteCallStart) {
        use tddy_service::proto::session::start_remote_call_activity::Activity;
        let Some(tx) = self.0.as_ref().and_then(|weak| weak.upgrade()) else {
            return;
        };
        AttachmentProgressSink::streaming(tx).remote_call_activity(
            tddy_service::proto::session::StartRemoteCallActivity {
                call_id: call.id.0,
                activity: Some(Activity::Started(
                    tddy_service::proto::session::StartRemoteCallStarted {
                        host: call.address.to_string(),
                        command: call.command,
                    },
                )),
            },
        );
    }

    fn output(&self, id: tddy_remote_shell::RemoteCallId, line: String) {
        use tddy_service::proto::session::start_remote_call_activity::Activity;
        let Some(tx) = self.0.as_ref().and_then(|weak| weak.upgrade()) else {
            return;
        };
        AttachmentProgressSink::streaming(tx).remote_call_activity(
            tddy_service::proto::session::StartRemoteCallActivity {
                call_id: id.0,
                activity: Some(Activity::StderrLine(line)),
            },
        );
    }

    fn report(&self, call: tddy_remote_shell::RemoteCallReport) {
        use tddy_remote_shell::RemoteCallOutcome as Ended;
        use tddy_service::proto::session::start_remote_call::Outcome;
        let (outcome, exit_code) = match call.outcome {
            Ended::Exited { code } => (Outcome::Exited, code),
            Ended::TimedOut => (Outcome::TimedOut, 0),
            Ended::Unreachable => (Outcome::Unreachable, 0),
            Ended::Attached => (Outcome::Attached, 0),
        };
        let Some(tx) = self.0.as_ref().and_then(|weak| weak.upgrade()) else {
            return;
        };
        AttachmentProgressSink::streaming(tx).remote_call(
            tddy_service::proto::session::StartRemoteCall {
                host: call.address.to_string(),
                command: call.command,
                duration_ms: u64::try_from(call.duration.as_millis()).unwrap_or(u64::MAX),
                outcome: outcome as i32,
                exit_code,
                stderr_tail: call.stderr_tail,
                call_id: call.id.0,
            },
        );
    }
}

/// The session's checkout on its target, cloned from `git_url` through `shell`: under the target
/// user's home, on the branch the start asked for — a new branch from its base, or the existing
/// branch it named — as the local cut honours both. A new branch is cut from `base_ref` when the
/// start or its stack parent named one, and otherwise from the clone's own default integration
/// base, resolved on the target after its fetch (`tddy_core::worktree::DEFAULT_BASE_REFS`) — never
/// from the clone's `HEAD`, which nothing moves after the clone.
pub(crate) async fn remote_worktree_through(
    fs: &dyn tddy_fs_contract::Fs,
    start: &CliWorktreeStart<'_>,
    git_url: &str,
    shell: &dyn tddy_remote_shell::RemoteShell,
    base_ref: Option<String>,
    progress: &AttachmentProgressSink,
) -> Result<PathBuf, Status> {
    // The branch the start resolved, read from its changeset as the local cut reads it: an
    // omitted intent generated a name there, while the request fields this start carries may
    // name none. The requested field answers only when the changeset names none.
    let workflow = tddy_core::read_changeset_on(fs, start.session_dir)
        .ok()
        .and_then(|cs| cs.workflow);
    let resolved_name = |from_changeset: Option<String>, requested: &str| {
        from_changeset
            .map(|name| name.trim().to_string())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| requested.trim().to_string())
    };
    let branch = match start.intent {
        tddy_core::BranchWorktreeIntent::WorkOnSelectedBranch => {
            let name = resolved_name(
                workflow.and_then(|wf| wf.selected_branch_to_work_on),
                start.selected_branch_to_work_on,
            );
            if name.is_empty() {
                return Err(Status::invalid_argument(
                    "selected_branch_to_work_on is required when branch_worktree_intent is work_on_selected_branch",
                ));
            }
            tddy_core::worktree::RemoteBranch::Existing { name }
        }
        tddy_core::BranchWorktreeIntent::NewBranchFromBase => {
            let name = resolved_name(
                workflow.and_then(|wf| wf.new_branch_name),
                start.new_branch_name,
            );
            if name.is_empty() {
                return Err(Status::invalid_argument(
                    "new_branch_name is required when branch_worktree_intent is new_branch_from_base",
                ));
            }
            tddy_core::worktree::RemoteBranch::NewFrom {
                name,
                base_ref: base_ref.filter(|base| !base.trim().is_empty()),
            }
        }
    };
    let request = tddy_core::worktree::RemoteWorktreeRequest {
        git_url: git_url.to_string(),
        session_id: start.session_id.to_string(),
        branch,
    };
    let budget = tddy_core::worktree::remote_worktree_setup_budget(start.timeout);
    let checkout = tokio::time::timeout(budget, tddy_core::setup_remote_worktree(shell, &request))
        .await
        .map_err(|_| {
            Status::deadline_exceeded(format!(
                "remote worktree setup on {} did not finish within {budget:?}",
                shell.address(),
            ))
        })?
        .map_err(|error| {
            // The clone's error names the project's URL, which may carry a credential.
            Status::internal(format!(
                "remote worktree setup failed: {}",
                tddy_remote_shell::scrub_credentials(&error.to_string())
            ))
        })?;
    let base = remote_cut_base(shell, &checkout.worktree).await?;
    record_the_cut_branch(fs, start.session_dir, &checkout.branch)?;
    crate::remote_attachments::copy_attachments_to_target(
        fs,
        shell,
        start.session_dir,
        &checkout.worktree,
    )
    .await?;
    progress.worktree_ready(&checkout.branch, &checkout.worktree, &base);
    Ok(PathBuf::from(checkout.worktree))
}

/// Record the branch a target cut made in the session's changeset, as a local cut records the one it
/// made: the session is listed with it, and the start's record keeps it once the start succeeds.
/// Only the branch: the changeset's `worktree` and `repo_path` name a checkout on this host, and a
/// target's is not one.
fn record_the_cut_branch(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    branch: &str,
) -> Result<(), Status> {
    let mut changeset = tddy_core::read_changeset_on(fs, session_dir)
        .map_err(|e| Status::internal(format!("reading the session's changeset failed: {e}")))?;
    changeset.branch = Some(branch.to_string());
    tddy_core::write_changeset_on(fs, session_dir, &changeset).map_err(|e| {
        Status::internal(format!(
            "recording the branch {branch} in the session's changeset failed: {e}"
        ))
    })
}

/// The commit the remote worktree at `worktree` was cut from and how far behind its upstream it
/// is, read through the target's shell with the invocations the local cut runs.
async fn remote_cut_base(
    shell: &dyn tddy_remote_shell::RemoteShell,
    worktree: &str,
) -> Result<tddy_worktree_service::base_freshness::CutBase, Status> {
    use tddy_worktree_service::base_freshness::{CUT_BASE_BEHIND_ARGS, CUT_BASE_COMMIT_ARGS};
    let quote = |value: &str| format!("'{}'", value.replace('\'', "'\\''"));
    let quoted = quote(worktree);
    let run = |args: &[&str]| {
        let quoted_args: Vec<String> = args.iter().map(|arg| quote(arg)).collect();
        tddy_remote_shell::ExecRequest::new(format!("git -C {quoted} {}", quoted_args.join(" ")))
    };
    let head = shell
        .exec(run(&CUT_BASE_COMMIT_ARGS))
        .await
        .map_err(|e| Status::internal(format!("reading the cut's base commit failed: {e}")))?;
    if head.status != 0 {
        return Err(Status::internal(format!(
            "reading the cut's base commit failed: {}",
            String::from_utf8_lossy(&head.stderr).trim()
        )));
    }
    // A branch with no upstream has no remote tip to be behind: the command fails and it is zero.
    let behind = match shell.exec(run(&CUT_BASE_BEHIND_ARGS)).await {
        Ok(out) if out.status == 0 => {
            let count = String::from_utf8_lossy(&out.stdout).trim().to_string();
            count.parse().map_err(|_| {
                Status::internal(format!(
                    "reading the cut's base commit failed: unreadable behind count: {count}"
                ))
            })?
        }
        _no_upstream => 0,
    };
    Ok(tddy_worktree_service::base_freshness::CutBase {
        commit: String::from_utf8_lossy(&head.stdout).trim().to_string(),
        behind,
    })
}

/// Index the worktree into the session dir before launch (blocking; a missing embedder or a failed
/// index aborts the start — no unindexed fallback), and name the per-session index DB in the env the
/// agent is launched with. Empty when `semantic_index` is off.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn semantic_index_env(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    tddy_data_dir: &Path,
    session_id: &str,
    semantic_index: bool,
    task_registry: &tddy_task::TaskRegistry,
    session_dir: &Path,
    worktree_path: &Path,
    progress: &AttachmentProgressSink,
) -> Result<Vec<(String, String)>, Status> {
    let mut session_env: Vec<(String, String)> = Vec::new();
    if semantic_index {
        progress.begin_phase(StartStep::SemanticIndex);
        tddy_session_split::service_util::index_session_worktree(
            fs,
            tddy_data_dir,
            task_registry,
            session_id,
            worktree_path,
            session_dir,
        )
        .await?;
        progress.end_phase(StartStep::SemanticIndex);
        session_env.push(tddy_semantic_index::semantic_index::semantic_index_env(
            session_dir,
        ));
    }
    Ok(session_env)
}

#[cfg(test)]
mod remote_cut_tests {
    //! `#remote-shell` 10/11: a target session's checkout is cut under the target user's home,
    //! on the branch the start asked for.

    use std::sync::Arc;
    use std::time::Duration;

    use tddy_remote_shell::{ExecOutput, InMemoryShell};

    use super::{cut_worktree, remote_worktree_through, CliWorktreeStart, CutHost};

    const QAPE_HQ: &str = "git@github.com:wix-private/qape-hq.git";
    const SESSION: &str = "01a1b2c3-remote-dev";
    const WORKSPACE_HOME: &str = "/home/coder";

    /// A workspace whose user's home is /home/coder, whose clone of the project holds
    /// `origin/master` once fetched, and whose git commands all succeed.
    /// The home probe is answered as a pty-merging transport delivers it: the shell's
    /// start marker, then the probe's sentinels around the home (they spell exactly what
    /// `remote_checkout_root` prints around `$HOME`). The cut's base probe is answered with
    /// `origin/master` between the sentinels `tddy-git`'s `remote_checkout` prints around it. The cut's
    /// base probes are answered with a commit and two commits behind.
    /// A session directory holding the changeset every start writes before its worktree is cut
    /// (`write_initial_changeset`), which the cut records its branch in.
    fn a_session_dir_with_its_changeset() -> tempfile::TempDir {
        let session_dir = tempfile::tempdir().expect("session dir");
        tddy_core::write_changeset_on(
            &tddy_fs_testing::DiskFs,
            session_dir.path(),
            &tddy_core::Changeset::default(),
        )
        .expect("the start's changeset is written");
        session_dir
    }

    fn a_workspace() -> InMemoryShell {
        let shell = InMemoryShell::new("coder.remote-dev");
        shell.answers_when(|request| {
            request.command.contains("TDDY_REMOTE_BASE_BEGIN").then(|| {
                ExecOutput::succeeded(
                    b"TDDY_REMOTE_BASE_BEGIN:origin/master:TDDY_REMOTE_BASE_END\n".to_vec(),
                )
            })
        });
        shell.answers_when(|request| {
            request
                .command
                .contains("'rev-parse' 'HEAD'")
                .then(|| ExecOutput::succeeded(b"4ba506396\n".to_vec()))
        });
        shell.answers_when(|request| {
            request
                .command
                .contains("'rev-list' '--count'")
                .then(|| ExecOutput::succeeded(b"2\n".to_vec()))
        });
        shell.answers_when(|request| {
            request.command.contains("$HOME").then(|| {
                ExecOutput::succeeded(
                    format!(
                        "tddy-coder-shell: the command is running\r\n\
                         TDDY_REMOTE_HOME_BEGIN:{WORKSPACE_HOME}:TDDY_REMOTE_HOME_END\r\n"
                    )
                    .into_bytes(),
                )
            })
        });
        shell.answers_when(|request| {
            request
                .command
                .contains("git ")
                .then(|| ExecOutput::succeeded(Vec::new()))
        });
        shell
    }

    #[tokio::test]
    async fn a_target_checkout_is_cut_under_the_targets_home_from_the_requested_branch_and_base() {
        // Given a start on a Coder target asking for feature/hooks off origin/main
        let session_dir = a_session_dir_with_its_changeset();
        let sessions_base = tempfile::tempdir().expect("sessions base");
        let tddy_data = tempfile::tempdir().expect("tddy data");
        let workspace = a_workspace();
        let start = CliWorktreeStart {
            session_type: "claude-cli",
            session_role: "",
            cut_label: "cut the session worktree",
            session_id: SESSION,
            session_dir: session_dir.path(),
            sessions_base: sessions_base.path(),
            tddy_data_dir: tddy_data.path(),
            os_user: "testdev",
            project_id: "proj-1",
            repo_path: "",
            branch_worktree_intent: "new_branch_from_base",
            new_branch_name: "feature/hooks",
            selected_integration_base_ref: "origin/main",
            selected_branch_to_work_on: "",
            create_remote_branch: false,
            intent: tddy_core::BranchWorktreeIntent::NewBranchFromBase,
            timeout: Duration::from_secs(5),
            ssh_alias: "",
            shell: Some(Arc::new(workspace.clone())),
        };

        // When the checkout is cut on the target
        let worktree = remote_worktree_through(
            &tddy_fs_testing::DiskFs,
            &start,
            QAPE_HQ,
            &workspace,
            Some("origin/main".to_string()),
            &tddy_session_files::attachment_progress::AttachmentProgressSink::discarding(),
        )
        .await
        .expect("the cut succeeds");

        // Then it is under the workspace user's home, on the requested branch from its base
        let root = format!("{WORKSPACE_HOME}/.tddy/repos/qape-hq");
        assert_eq!(
            worktree.to_string_lossy(),
            format!("{root}/.worktrees/{SESSION}")
        );
        let run = workspace.commands_run().join("\n");
        assert!(
            run.contains("worktree add -b 'feature/hooks'")
                && run.contains("'origin/main'")
                && !run.contains("/home/dev")
                && !run.contains("tddy-"),
            "the requested branch, from its base, under the target's home:\n{run}"
        );
    }

    #[tokio::test]
    async fn a_start_that_named_no_branch_is_cut_on_the_branch_its_changeset_generated() {
        // Given a start that named no branch, whose changeset generated one for its session
        let session_dir = tempfile::tempdir().expect("session dir");
        let sessions_base = tempfile::tempdir().expect("sessions base");
        let tddy_data = tempfile::tempdir().expect("tddy data");
        tddy_core::write_changeset_on(
            &tddy_fs_testing::DiskFs,
            session_dir.path(),
            &tddy_core::Changeset {
                workflow: Some(tddy_core::ChangesetWorkflow {
                    branch_worktree_intent: Some(
                        tddy_core::BranchWorktreeIntent::NewBranchFromBase,
                    ),
                    new_branch_name: Some("claude-cli/01a1b2c3".to_string()),
                    ..tddy_core::ChangesetWorkflow::default()
                }),
                ..tddy_core::Changeset::default()
            },
        )
        .expect("the changeset the start resolved is written");
        let workspace = a_workspace();
        let start = CliWorktreeStart {
            session_type: "claude-cli",
            session_role: "",
            cut_label: "cut the session worktree",
            session_id: SESSION,
            session_dir: session_dir.path(),
            sessions_base: sessions_base.path(),
            tddy_data_dir: tddy_data.path(),
            os_user: "testdev",
            project_id: "proj-1",
            repo_path: "",
            branch_worktree_intent: "",
            new_branch_name: "",
            selected_integration_base_ref: "",
            selected_branch_to_work_on: "",
            create_remote_branch: false,
            intent: tddy_core::BranchWorktreeIntent::NewBranchFromBase,
            timeout: Duration::from_secs(5),
            ssh_alias: "",
            shell: Some(Arc::new(workspace.clone())),
        };

        // When the checkout is cut on the target
        remote_worktree_through(
            &tddy_fs_testing::DiskFs,
            &start,
            QAPE_HQ,
            &workspace,
            Some("origin/master".to_string()),
            &tddy_session_files::attachment_progress::AttachmentProgressSink::discarding(),
        )
        .await
        .expect("the cut succeeds");

        // Then the branch cut is the generated one the changeset names, never an empty name
        let run = workspace.commands_run().join("\n");
        assert!(
            run.contains("worktree add -b 'claude-cli/01a1b2c3'"),
            "the generated branch from the changeset is cut:\n{run}"
        );
        // And the changeset records it, as a local cut records the branch it made: the session is
        // listed with it, and `GetSessionStart` keeps it after the start succeeds (findings:
        // docs/dev/changesets/2026-11-22-coder-target-back-channel.md, problem 3)
        let recorded = tddy_core::read_changeset_on(&tddy_fs_testing::DiskFs, session_dir.path())
            .expect("the changeset reads")
            .branch;
        assert_eq!(recorded.as_deref(), Some("claude-cli/01a1b2c3"));
    }

    /// Findings: docs/dev/changesets/2026-11-22-coder-target-back-channel.md, problem 5
    /// — an agent on a target cannot read the daemon host's session directory, where the start
    /// materialized its attachments.
    #[tokio::test]
    async fn a_target_cut_copies_the_sessions_attachments_into_its_worktree() {
        // Given a start on a target whose session holds an attachment
        let session_dir = tempfile::tempdir().expect("session dir");
        let sessions_base = tempfile::tempdir().expect("sessions base");
        let tddy_data = tempfile::tempdir().expect("tddy data");
        tddy_core::write_changeset_on(
            &tddy_fs_testing::DiskFs,
            session_dir.path(),
            &tddy_core::Changeset {
                workflow: Some(tddy_core::ChangesetWorkflow {
                    branch_worktree_intent: Some(
                        tddy_core::BranchWorktreeIntent::NewBranchFromBase,
                    ),
                    new_branch_name: Some("feature/probe".to_string()),
                    ..tddy_core::ChangesetWorkflow::default()
                }),
                ..tddy_core::Changeset::default()
            },
        )
        .expect("the changeset the start resolved is written");
        let attachments = tddy_workflow::session_attachments_root(session_dir.path());
        std::fs::create_dir_all(&attachments).unwrap();
        std::fs::write(attachments.join("attachment-probe.md"), b"# Probe\n").unwrap();
        let workspace = a_workspace();
        workspace.answers_when(|request| {
            request
                .command
                .contains("info/exclude")
                .then(|| ExecOutput::succeeded(Vec::new()))
        });
        let start = CliWorktreeStart {
            session_type: "claude-cli",
            session_role: "",
            cut_label: "cut the session worktree",
            session_id: SESSION,
            session_dir: session_dir.path(),
            sessions_base: sessions_base.path(),
            tddy_data_dir: tddy_data.path(),
            os_user: "testdev",
            project_id: "proj-1",
            repo_path: "",
            branch_worktree_intent: "",
            new_branch_name: "",
            selected_integration_base_ref: "",
            selected_branch_to_work_on: "",
            create_remote_branch: false,
            intent: tddy_core::BranchWorktreeIntent::NewBranchFromBase,
            timeout: Duration::from_secs(5),
            ssh_alias: "",
            shell: Some(Arc::new(workspace.clone())),
        };

        // When the checkout is cut on the target
        let worktree = remote_worktree_through(
            &tddy_fs_testing::DiskFs,
            &start,
            QAPE_HQ,
            &workspace,
            Some("origin/master".to_string()),
            &tddy_session_files::attachment_progress::AttachmentProgressSink::discarding(),
        )
        .await
        .expect("the cut succeeds");

        // Then the attachment is in the worktree, where the first prompt names it, kept out of git
        let copy = worktree.join(".tddy/attachments/attachment-probe.md");
        assert_eq!(
            workspace.file(&copy.to_string_lossy()),
            Some(b"# Probe\n".to_vec())
        );
        assert!(
            workspace
                .commands_run()
                .iter()
                .any(|command| command.contains("'/.tddy/attachments/'")),
            "the copy is git-excluded"
        );
    }
    #[tokio::test]
    async fn a_target_cut_reports_the_commit_it_was_cut_from_and_how_far_behind_it_was() {
        // Given a start on a target whose cut worktree is at a commit two behind its upstream
        let session_dir = a_session_dir_with_its_changeset();
        let sessions_base = tempfile::tempdir().expect("sessions base");
        let tddy_data = tempfile::tempdir().expect("tddy data");
        let workspace = a_workspace();
        let start = CliWorktreeStart {
            session_type: "claude-cli",
            session_role: "",
            cut_label: "cut the session worktree",
            session_id: SESSION,
            session_dir: session_dir.path(),
            sessions_base: sessions_base.path(),
            tddy_data_dir: tddy_data.path(),
            os_user: "testdev",
            project_id: "proj-1",
            repo_path: "",
            branch_worktree_intent: "new_branch_from_base",
            new_branch_name: "feature/hooks",
            selected_integration_base_ref: "origin/main",
            selected_branch_to_work_on: "",
            create_remote_branch: false,
            intent: tddy_core::BranchWorktreeIntent::NewBranchFromBase,
            timeout: Duration::from_secs(5),
            ssh_alias: "",
            shell: Some(Arc::new(workspace.clone())),
        };
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();

        // When the checkout is cut on the target
        remote_worktree_through(
            &tddy_fs_testing::DiskFs,
            &start,
            QAPE_HQ,
            &workspace,
            Some("origin/main".to_string()),
            &tddy_session_files::attachment_progress::AttachmentProgressSink::streaming(tx),
        )
        .await
        .expect("the cut succeeds");

        // Then the start reported its worktree ready with the base it was cut from
        let mut ready = None;
        while let Ok(event) = rx.try_recv() {
            if let Some(tddy_service::proto::session::start_session_event::Event::WorktreeReady(
                worktree_ready,
            )) = event.expect("no failure").event
            {
                ready = Some((worktree_ready.base_commit, worktree_ready.base_behind));
            }
        }
        assert_eq!(ready, Some(("4ba506396".to_string(), 2)));
    }

    /// The base the target's `git worktree add -b` was given: its last argument, unquoted.
    fn the_base_the_target_cut_from(workspace: &InMemoryShell) -> Option<String> {
        workspace
            .commands_run()
            .iter()
            .find(|command| command.contains("worktree add -b"))
            .and_then(|command| command.rsplit(' ').next().map(str::to_string))
            .map(|base| base.trim_matches('\'').to_string())
    }

    /// A `new_branch_from_base` start on a target that names no base and has no stack parent is
    /// cut from the literal `HEAD` of the target's clone: the clone's local `master`, which the
    /// cut's `git fetch --all` never moves. A long-lived clone (a Coder workspace's
    /// `~/.tddy/repos/qape-hq`) then branches every new session from a stale commit, where a cut
    /// on this host branches from the freshly fetched `origin/master`.
    #[tokio::test]
    async fn a_target_start_naming_no_base_is_cut_from_the_projects_fetched_main_branch() {
        // Given a workspace whose clone holds origin/master, and a start naming no base
        let session_dir = a_session_dir_with_its_changeset();
        let sessions_base = tempfile::tempdir().expect("sessions base");
        let tddy_data = tempfile::tempdir().expect("tddy data");
        let project_checkout = tempfile::tempdir().expect("this host's checkout");
        let workspace = a_workspace();
        let start = CliWorktreeStart {
            session_type: "claude-cli",
            session_role: "",
            cut_label: "cut the session worktree",
            session_id: SESSION,
            session_dir: session_dir.path(),
            sessions_base: sessions_base.path(),
            tddy_data_dir: tddy_data.path(),
            os_user: "testdev",
            project_id: "proj-1",
            repo_path: "",
            branch_worktree_intent: "new_branch_from_base",
            new_branch_name: "test-coder-remote-dev",
            selected_integration_base_ref: "",
            selected_branch_to_work_on: "",
            create_remote_branch: false,
            intent: tddy_core::BranchWorktreeIntent::NewBranchFromBase,
            timeout: Duration::from_secs(30),
            ssh_alias: "",
            shell: Some(Arc::new(workspace.clone())),
        };

        // When the session's worktree is cut, with no stack parent to base it on
        cut_worktree(
            &CutHost {
                git: &tddy_workspace_bins::git_stub::git_program(),
                fs: &tddy_fs_testing::disk_fs(),
                worktree_cut: None,
            },
            &start,
            project_checkout.path(),
            QAPE_HQ,
            None,
            &tddy_session_files::attachment_progress::AttachmentProgressSink::discarding(),
        )
        .await
        .expect("the cut succeeds");

        // Then the target branched from its clone's fetched main branch, not the clone's HEAD
        assert_eq!(
            the_base_the_target_cut_from(&workspace),
            Some("origin/master".to_string())
        );
    }
}

#[cfg(test)]
mod provision_tests {
    //! Where a CLI harness session's worktree comes from: the client's own checkout, used as it
    //! is, or a registered project — and the starts that name neither usably.

    use std::path::Path;
    use std::time::Duration;

    use tddy_session_files::attachment_progress::AttachmentProgressSink;

    use super::{provision_cli_worktree, CliWorktree, CliWorktreeStart};
    use crate::work_queue_parent::SpawnWorkQueueParent;

    /// The directories a start is made in: its session directory, the sessions base and the
    /// daemon's data directory.
    struct ADaemonsDirectories {
        session_dir: tempfile::TempDir,
        sessions_base: tempfile::TempDir,
        tddy_data: tempfile::TempDir,
    }

    fn a_daemons_directories() -> ADaemonsDirectories {
        ADaemonsDirectories {
            session_dir: tempfile::tempdir().expect("session dir"),
            sessions_base: tempfile::tempdir().expect("sessions base"),
            tddy_data: tempfile::tempdir().expect("tddy data"),
        }
    }

    impl ADaemonsDirectories {
        /// A claude-cli start on this host naming `project_id` and the client's `repo_path`.
        fn a_start<'a>(&'a self, project_id: &'a str, repo_path: &'a str) -> CliWorktreeStart<'a> {
            CliWorktreeStart {
                session_type: "claude-cli",
                session_role: "",
                cut_label: "cut the session worktree",
                session_id: "01a1f24f-7302-7521-b951-e380ae501dd5",
                session_dir: self.session_dir.path(),
                sessions_base: self.sessions_base.path(),
                tddy_data_dir: self.tddy_data.path(),
                os_user: "testdev",
                project_id,
                repo_path,
                branch_worktree_intent: "new_branch_from_base",
                new_branch_name: "feature/hooks",
                selected_integration_base_ref: "",
                selected_branch_to_work_on: "",
                create_remote_branch: false,
                intent: tddy_core::BranchWorktreeIntent::NewBranchFromBase,
                timeout: Duration::from_secs(5),
                ssh_alias: "",
                shell: None,
            }
        }
    }

    async fn provisioned(start: &CliWorktreeStart<'_>) -> Result<CliWorktree, tddy_rpc::Status> {
        provision_cli_worktree(
            &tddy_workspace_bins::git_stub::git_program(),
            &tddy_fs_testing::disk_fs(),
            start,
            &SpawnWorkQueueParent::NoParent,
            &AttachmentProgressSink::discarding(),
            None,
        )
        .await
    }

    /// How a refused provision reads: its code and message.
    fn refusal(result: Result<CliWorktree, tddy_rpc::Status>) -> (tddy_rpc::Code, String) {
        match result {
            Ok(worktree) => panic!("provisioned {}", worktree.path.display()),
            Err(status) => (status.code(), status.message().to_string()),
        }
    }

    #[tokio::test]
    async fn a_client_checkout_is_the_worktree_as_it_is_and_belongs_to_no_project() {
        // Given a start naming the client's own checkout
        let directories = a_daemons_directories();
        let checkout = tempfile::tempdir().expect("the client's checkout");
        let checkout_path = checkout.path().to_string_lossy().into_owned();
        let start = directories.a_start("proj-1", &checkout_path);

        // When
        let worktree = provisioned(&start).await.expect("the checkout is used");

        // Then the checkout itself is the worktree, canonical, and no project owns it
        assert_eq!(
            (worktree.path, worktree.project.is_none()),
            (
                std::fs::canonicalize(checkout.path()).expect("the checkout resolves"),
                true
            )
        );
    }

    #[tokio::test]
    async fn a_client_checkout_that_is_a_file_is_refused() {
        // Given a start naming a file as the client's checkout
        let directories = a_daemons_directories();
        let dir = tempfile::tempdir().expect("a directory holding the file");
        let file = dir.path().join("README.md");
        std::fs::write(&file, "not a checkout").expect("the file is written");
        let file_path = file.to_string_lossy().into_owned();
        let start = directories.a_start("proj-1", &file_path);

        // When
        let refused = refusal(provisioned(&start).await);

        // Then
        assert_eq!(
            refused,
            (
                tddy_rpc::Code::InvalidArgument,
                format!(
                    "repo_path {} is not a directory",
                    std::fs::canonicalize(&file)
                        .expect("the file resolves")
                        .display()
                )
            )
        );
    }

    #[tokio::test]
    async fn a_client_checkout_that_does_not_exist_is_refused() {
        // Given a start naming a checkout that is not there
        let directories = a_daemons_directories();
        let missing = Path::new("/nonexistent/tddy/checkout");
        let start = directories.a_start("proj-1", "/nonexistent/tddy/checkout");

        // When
        let (code, message) = refusal(provisioned(&start).await);

        // Then the refusal names the path
        assert_eq!(
            (
                code,
                message.starts_with(&format!(
                    "repo_path {} is not accessible",
                    missing.display()
                ))
            ),
            (tddy_rpc::Code::InvalidArgument, true),
            "{message}"
        );
    }

    #[tokio::test]
    async fn a_start_naming_neither_a_project_nor_a_checkout_is_refused() {
        // Given
        let directories = a_daemons_directories();
        let start = directories.a_start("", "");

        // When
        let refused = refusal(provisioned(&start).await);

        // Then
        assert_eq!(
            refused,
            (
                tddy_rpc::Code::InvalidArgument,
                "project_id is required for claude-cli sessions".to_string()
            )
        );
    }

    #[tokio::test]
    async fn a_repo_path_under_a_projects_home_area_is_refused() {
        // Given — a start naming another session's home checkout as its repo_path
        let directories = a_daemons_directories();
        let home = directories
            .session_dir
            .path()
            .join(".worktrees")
            .join("qape")
            .join("homes")
            .join("orch-01a2b3c4");
        std::fs::create_dir_all(&home).expect("the home checkout exists");
        let named = home.to_string_lossy().into_owned();
        let start = directories.a_start("proj-1", &named);

        // When
        let (code, message) = refusal(provisioned(&start).await);

        // Then the start is refused naming the home's session, never placed there
        assert_eq!(code, tddy_rpc::Code::InvalidArgument, "{message}");
        assert!(
            message.contains("orch-01a2b3c4") && message.contains("home checkout"),
            "the refusal names the session whose home was named: {message}"
        );
    }
}

#[cfg(test)]
mod recorded_start_shell_tests {
    //! `#coder-start` 8/10: a start's recorded shell lists its calls while the start runs, and a
    //! session that keeps it afterwards neither holds the start's stream open nor reports past it.

    use std::sync::Arc;

    use tddy_remote_shell::{ExecOutput, ExecRequest, InMemoryShell, RemoteShell};
    use tddy_service::proto::session::start_session_event::Event;
    use tddy_session_files::attachment_progress::AttachmentProgressSink;

    use super::recorded_by;

    fn a_target() -> Arc<dyn RemoteShell> {
        let shell = InMemoryShell::new("coder.remote-dev");
        shell.answers_when(|_| Some(ExecOutput::succeeded(Vec::new())));
        Arc::new(shell)
    }

    #[tokio::test]
    async fn a_call_made_during_the_start_is_reported_on_its_stream() {
        // Given a start's progress stream and its target's shell, recorded
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let progress = AttachmentProgressSink::streaming(tx);
        let shell = recorded_by(a_target(), &progress);

        // When the start runs a command there
        shell
            .exec(ExecRequest::new("mkdir -p .tddy"))
            .await
            .unwrap();

        // Then the stream first told the call as started, and then carried the call itself,
        // under the id the start was told with
        let started = rx.try_recv().expect("the call is told as started").unwrap();
        let started_id = match &started.event {
            Some(Event::RemoteCallActivity(activity)) if activity.call_id != 0 => activity.call_id,
            other => panic!("expected the call told as started, got {other:?}"),
        };
        let event = rx.try_recv().expect("the call is reported").unwrap();
        assert!(
            matches!(
                &event.event,
                Some(Event::RemoteCall(call))
                    if call.command == "mkdir -p .tddy" && call.call_id == started_id
            ),
            "{event:?}"
        );
    }

    /// A clone on a Coder workspace whose `GIT_ASKPASS` is `coder gitaskpass`: it prints where to
    /// authenticate and then waits on it for good.
    const A_CLONE_WAITING_ON_A_CREDENTIAL: &str =
        "git clone https://github.com/acme/widgets.git /home/coder/.tddy/repos/widgets";
    const THE_EXTERNAL_AUTH_PROMPT: &str =
        "Open the following URL to authenticate with Git: https://coder.example.com/external-auth/github";

    fn a_target_whose_clone_waits_on_a_credential() -> Arc<dyn RemoteShell> {
        let shell = InMemoryShell::new("remote-big");
        shell.complains_then_hangs(
            A_CLONE_WAITING_ON_A_CREDENTIAL,
            format!(
                "Cloning into '/home/coder/.tddy/repos/widgets'...\n{THE_EXTERNAL_AUTH_PROMPT}\n"
            ),
        );
        Arc::new(shell)
    }

    /// A start that cuts its worktree on `target`, and whose cut is the clone.
    async fn a_start_cloning_on(
        target: Arc<dyn RemoteShell>,
        progress: AttachmentProgressSink,
    ) -> Result<(), tddy_rpc::Status> {
        use tddy_service::proto::session::start_phase::Step;
        progress.begin_phase(Step::Worktree);
        let shell = recorded_by(target, &progress);
        let _ = shell
            .exec(ExecRequest::new(A_CLONE_WAITING_ON_A_CREDENTIAL))
            .await;
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn a_hung_clone_streams_its_activity_and_the_dead_start_names_it() {
        // Given a start whose clone waits on a credential nobody gives
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let progress = AttachmentProgressSink::streaming(tx);
        let cancel = tddy_task::CancellationToken::new();
        let target = a_target_whose_clone_waits_on_a_credential();

        // When it runs under a 600 s start deadline
        let ended = crate::start_deadline::StartDeadline::new(std::time::Duration::from_secs(600))
            .with_cancel_grace(std::time::Duration::from_secs(30))
            .run(
                &progress,
                &cancel,
                |sink| a_start_cloning_on(target, sink),
                |()| async {},
            )
            .await;

        // Then the stream told the clone as started, and then the prompt it printed, while it ran
        let activity: Vec<_> = std::iter::from_fn(|| rx.try_recv().ok())
            .filter_map(|item| match item.expect("an event").event {
                Some(Event::RemoteCallActivity(activity)) => Some(activity),
                _ => None,
            })
            .collect();
        use tddy_service::proto::session::start_remote_call_activity::Activity;
        let told: Vec<String> = activity
            .iter()
            .map(|event| match &event.activity {
                Some(Activity::Started(started)) => format!("started {}", started.command),
                Some(Activity::StderrLine(line)) => format!("said {line}"),
                None => "nothing".to_string(),
            })
            .collect();
        assert_eq!(
            told,
            vec![
                format!("started {A_CLONE_WAITING_ON_A_CREDENTIAL}"),
                "said Cloning into '/home/coder/.tddy/repos/widgets'...".to_string(),
                format!("said {THE_EXTERNAL_AUTH_PROMPT}"),
            ]
        );
        assert!(
            activity
                .iter()
                .all(|event| event.call_id == activity[0].call_id && event.call_id != 0),
            "every event names the one call: {activity:?}"
        );
        // And the start failed DEADLINE_EXCEEDED naming the step, the clone and what it last said
        let status = ended.expect_err("the start did not finish");
        assert_eq!(status.code, tddy_rpc::Code::DeadlineExceeded, "{status:?}");
        assert!(status.message.contains("worktree"), "{}", status.message);
        assert!(
            status.message.contains(A_CLONE_WAITING_ON_A_CREDENTIAL),
            "{}",
            status.message
        );
        assert!(
            status.message.contains(THE_EXTERNAL_AUTH_PROMPT),
            "{}",
            status.message
        );
    }

    #[tokio::test]
    async fn a_shell_kept_past_its_start_neither_holds_the_stream_open_nor_reports() {
        // Given a recorded shell whose start's own sender has been dropped
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let shell = recorded_by(a_target(), &AttachmentProgressSink::streaming(tx));

        // When the session still runs a command through it
        shell
            .exec(ExecRequest::new("rm -f hooks.log"))
            .await
            .unwrap();

        // Then the start's stream is closed, with nothing reported after the start
        assert!(rx.recv().await.is_none(), "the stream ended with the start");
    }
}
