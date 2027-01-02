//! Where a `workspace` session runs, resolved from its request: the one place the four placements
//! — a worktree cut on this host, one cut on the start's target, a directory adopted as it is, and
//! the home directory — and their refusals are decided.
//!
//! The two adoptive placements record a directory the daemon did not create, so neither close nor
//! delete may ever remove it: their changeset records the directory's path and no worktree of its
//! own (`records_its_own_worktree`). A cut on the target records the target and who reached it, so
//! a delete removes the worktree there the way it does for an agent session on a target.
//!
//! PRD: docs/ft/web/1-WIP/PRD-2026-12-03-new-session-modal.md § Daemon — `workspace` placement.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use tddy_coding_agent_specs::is_no_agent_session_type;
use tddy_daemon_kernel::user_paths::home_dir_for_user;
use tddy_rpc::Status;
use tddy_service_interface::proto::session::StartSessionRequest;
use tddy_session_files_api::api::attachment_progress::AttachmentProgressSink;
use tddy_session_split::workspace_session::{OnTarget, RemoteWorkspaceCut, WorkspacePlacement};

use crate::cli_session_worktree::{remote_worktree_through, CliWorktreeStart};
use crate::opencode_cli_spawn::session_start::shell_for_session_target;
use crate::worktree_source::refuse_a_home_checkout_path;

/// `home_directory` names a place only a `workspace` session runs in: an agent works where its
/// worktree is, so a start of any other session type asking for the home directory is refused
/// naming the field.
pub(crate) fn refuse_home_directory_outside_workspace(
    req: &StartSessionRequest,
) -> Result<(), Status> {
    if !req.home_directory || is_no_agent_session_type(req.session_type.trim()) {
        return Ok(());
    }
    Err(Status::invalid_argument(format!(
        "home_directory is a workspace placement: session type {:?} runs an agent, and an agent does not work in a home directory",
        req.session_type.trim()
    )))
}

/// Resolve `req`'s placement for the `workspace` session `session_id`.
///
/// `subject` is who the start's caller is, as their session token resolved: the account a Coder
/// target's credentials are read from. The target's shell and, for the home directory on a target,
/// the target login's `$HOME` are resolved here — before anything of the session exists, so a
/// target that cannot be reached refuses a malformed request rather than a half-built session.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn resolve(
    req: &StartSessionRequest,
    session_id: &str,
    os_user: &str,
    subject: &str,
    sessions_base: &Path,
    tddy_data_dir: &Path,
    fs: Arc<dyn tddy_fs_contract::Fs>,
    coder_credentials: &dyn tddy_host_service_api::api::coder_workspaces::CoderCredentialSource,
    progress: &AttachmentProgressSink,
    worktree_budget: Duration,
    worktree_cut: Option<Arc<dyn tddy_session_split::worktree_cut::WorktreeCut>>,
    checkouts: Arc<dyn tddy_git_api::api::HostGit>,
) -> Result<WorkspacePlacement, Status> {
    if req.home_directory {
        if !req.repo_path.trim().is_empty() {
            return Err(Status::invalid_argument(
                "home_directory and repo_path name two places for one session; name one",
            ));
        }
        for (field, named) in [
            ("branch_worktree_intent", req.branch_worktree_intent.trim()),
            ("new_branch_name", req.new_branch_name.trim()),
            (
                "selected_integration_base_ref",
                req.selected_integration_base_ref.trim(),
            ),
            (
                "selected_branch_to_work_on",
                req.selected_branch_to_work_on.trim(),
            ),
        ] {
            if !named.is_empty() {
                return Err(Status::invalid_argument(format!(
                    "home_directory runs where the user's home already is; it takes no {field}"
                )));
            }
        }
    }
    if !req.repo_path.trim().is_empty() {
        // An adopted directory is a checkout as it is: no branch of its own is cut for it, so the
        // branch fields a cut would read name nothing here.
        for (field, named) in [
            ("branch_worktree_intent", req.branch_worktree_intent.trim()),
            ("new_branch_name", req.new_branch_name.trim()),
            (
                "selected_integration_base_ref",
                req.selected_integration_base_ref.trim(),
            ),
            (
                "selected_branch_to_work_on",
                req.selected_branch_to_work_on.trim(),
            ),
        ] {
            if !named.is_empty() {
                return Err(Status::invalid_argument(format!(
                    "repo_path is a checkout as it is; it takes no {field}"
                )));
            }
        }
    }
    if !req.repo_path.trim().is_empty() && req.target.is_some() {
        return Err(Status::invalid_argument(
            "repo_path is a directory of this host; a target is another machine — a session cannot name both",
        ));
    }

    let target = crate::remote_agent_launch::session_target_of_proto(req.target.as_ref())
        .map_err(|e| Status::invalid_argument(e.to_string()))?;
    let on_target = match target {
        Some(target) => {
            let shell = shell_for_session_target(&target, subject, coder_credentials)?;
            Some((
                OnTarget {
                    target,
                    owner_subject: subject.to_string(),
                },
                shell,
            ))
        }
        None => None,
    };

    if req.home_directory {
        return match on_target {
            Some((on, shell)) => Ok(WorkspacePlacement::Home {
                path: the_target_users_home(shell.as_ref()).await?,
                on: Some(on),
            }),
            None => {
                let home = home_dir_for_user(os_user).ok_or_else(|| {
                    Status::internal(format!(
                        "could not resolve the home directory of os user {os_user:?}"
                    ))
                })?;
                Ok(WorkspacePlacement::Home {
                    path: canonicalized_directory(&*fs, &home, "home_directory")?,
                    on: None,
                })
            }
        };
    }
    if !req.repo_path.trim().is_empty() {
        let named = PathBuf::from(req.repo_path.trim());
        let canonical = fs.canonicalize(&named).map_err(|e| {
            Status::invalid_argument(format!(
                "repo_path {} is not accessible: {e}",
                named.display()
            ))
        })?;
        if !matches!(fs.metadata_follow(&canonical), Ok(m) if m.kind == tddy_fs_contract::FsKind::Dir)
        {
            return Err(Status::invalid_argument(format!(
                "repo_path {} is not a directory",
                canonical.display()
            )));
        }
        refuse_a_home_checkout_path(&canonical)?;
        return Ok(WorkspacePlacement::Adopt(canonical));
    }
    match on_target {
        Some((on, shell)) => Ok(WorkspacePlacement::CutOnTarget {
            on,
            cut: Arc::new(TheTargetCut::of(
                fs,
                shell,
                session_id,
                os_user,
                sessions_base,
                tddy_data_dir,
                req,
                progress,
                worktree_budget,
                checkouts,
            )),
        }),
        None => match worktree_cut {
            Some(cut) => Ok(WorkspacePlacement::CutLocal {
                cut,
                timeout: worktree_budget,
            }),
            None => Ok(WorkspacePlacement::Cut),
        },
    }
}

/// A directory recorded as it is resolved — the recorded path is what every later read of the
/// session's `repo_path` compares against, so a path through a symlink is recorded the way it
/// actually opens.
fn canonicalized_directory(
    fs: &dyn tddy_fs_contract::Fs,
    path: &Path,
    field: &str,
) -> Result<PathBuf, Status> {
    let canonical = fs.canonicalize(path).map_err(|e| {
        Status::internal(format!("{field} {} did not resolve: {e}", path.display()))
    })?;
    if !matches!(fs.metadata_follow(&canonical), Ok(m) if m.kind == tddy_fs_contract::FsKind::Dir) {
        return Err(Status::internal(format!(
            "{field} {} is not a directory",
            canonical.display()
        )));
    }
    Ok(canonical)
}

/// The target login's `$HOME`, probed through its shell with the sentinels `tddy-git`'s remote
/// checkout prints around the same answer (`remote_checkout_root`): a pty-merging transport may
/// add words of its own around the output, so the value is read from between the sentinels rather
/// than taken as the whole of it.
async fn the_target_users_home(
    shell: &dyn tddy_remote_shell::RemoteShell,
) -> Result<PathBuf, Status> {
    const HOME_BEGIN: &str = "TDDY_REMOTE_HOME_BEGIN:";
    const HOME_END: &str = ":TDDY_REMOTE_HOME_END";
    let probe = format!("printf '%s%s%s\\n' '{HOME_BEGIN}' \"$HOME\" '{HOME_END}'");
    let output = shell
        .exec(tddy_remote_shell::ExecRequest::new(probe))
        .await
        .map_err(|e| {
            Status::internal(format!("probing the target's home directory failed: {e}"))
        })?;
    if output.status != 0 {
        return Err(Status::internal(format!(
            "probing the target's home directory failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let home = text
        .split_once(HOME_BEGIN)
        .and_then(|(_, rest)| rest.split_once(HOME_END))
        .map(|(home, _)| home.trim().trim_end_matches('/').to_string())
        .filter(|home| !home.is_empty());
    home.map(PathBuf::from)
        .ok_or_else(|| Status::internal("the target's home directory did not resolve"))
}

/// The cut `tddy-session-split`'s target arm calls: [`remote_worktree_through`] with the start's
/// own fields, through the shell the placement resolved.
struct TheTargetCut {
    fs: Arc<dyn tddy_fs_contract::Fs>,
    shell: Arc<dyn tddy_remote_shell::RemoteShell>,
    session_dir: PathBuf,
    sessions_base: PathBuf,
    tddy_data_dir: PathBuf,
    os_user: String,
    session_id: String,
    branch_worktree_intent: String,
    new_branch_name: String,
    selected_integration_base_ref: String,
    selected_branch_to_work_on: String,
    /// The intent the request's own shape asks for, for the branch name the cut falls back to when
    /// the changeset cannot be read — the changeset the cut reads is written by the start itself
    /// moments before, so the resolution there is the one that counts.
    intent: tddy_core::BranchWorktreeIntent,
    timeout: Duration,
    progress: AttachmentProgressSink,
    checkouts: Arc<dyn tddy_git_api::api::HostGit>,
}

impl TheTargetCut {
    #[allow(clippy::too_many_arguments)]
    fn of(
        fs: Arc<dyn tddy_fs_contract::Fs>,
        shell: Arc<dyn tddy_remote_shell::RemoteShell>,
        session_id: &str,
        os_user: &str,
        sessions_base: &Path,
        tddy_data_dir: &Path,
        req: &StartSessionRequest,
        progress: &AttachmentProgressSink,
        timeout: Duration,
        checkouts: Arc<dyn tddy_git_api::api::HostGit>,
    ) -> Self {
        Self {
            fs,
            shell,
            session_dir: tddy_core::session_lifecycle::unified_session_dir_path(
                sessions_base,
                session_id,
            ),
            sessions_base: sessions_base.to_path_buf(),
            tddy_data_dir: tddy_data_dir.to_path_buf(),
            os_user: os_user.to_string(),
            session_id: session_id.to_string(),
            branch_worktree_intent: req.branch_worktree_intent.trim().to_string(),
            new_branch_name: req.new_branch_name.trim().to_string(),
            selected_integration_base_ref: req.selected_integration_base_ref.trim().to_string(),
            selected_branch_to_work_on: req.selected_branch_to_work_on.trim().to_string(),
            intent: if req.branch_worktree_intent.trim() == "work_on_selected_branch" {
                tddy_core::BranchWorktreeIntent::WorkOnSelectedBranch
            } else {
                tddy_core::BranchWorktreeIntent::NewBranchFromBase
            },
            timeout,
            progress: progress.clone(),
            checkouts,
        }
    }
}

#[async_trait::async_trait]
impl RemoteWorkspaceCut for TheTargetCut {
    async fn cut(&self, git_url: &str, base_ref: Option<String>) -> Result<PathBuf, Status> {
        let start = CliWorktreeStart {
            session_type: "workspace",
            session_role: "",
            cut_label: "cut the workspace session's worktree",
            session_id: &self.session_id,
            session_dir: &self.session_dir,
            sessions_base: &self.sessions_base,
            tddy_data_dir: &self.tddy_data_dir,
            os_user: &self.os_user,
            project_id: "",
            repo_path: "",
            branch_worktree_intent: &self.branch_worktree_intent,
            new_branch_name: &self.new_branch_name,
            selected_integration_base_ref: &self.selected_integration_base_ref,
            selected_branch_to_work_on: &self.selected_branch_to_work_on,
            create_remote_branch: false,
            intent: self.intent,
            timeout: self.timeout,
            ssh_alias: "",
            shell: Some(Arc::clone(&self.shell)),
        };
        remote_worktree_through(
            &*self.checkouts,
            &*self.fs,
            &start,
            git_url,
            self.shell.as_ref(),
            base_ref,
            &self.progress,
        )
        .await
    }
}
