use crate::clone_backend::{clone_progress_event, CloneBackend};
use crate::clone_planner::ClonePlanner;
use crate::clone_stopper::CloneStopper;
use crate::launch_ports::LaunchSessions;
use std::collections::BTreeMap;
use std::path::Path;
use std::path::PathBuf;
use tddy_daemon_kernel::user_paths::repos_base_for_user;
use tddy_projects::project_storage::{self, ProjectLifecycle};
use tddy_rpc::Status;
use tddy_service_interface::proto::session::start_phase::Step as StartStep;
use tddy_session_files_api::api::attachment_progress::AttachmentProgressSink;
use tddy_spawn::spawn_worker;

/// What a running start reports into and is cancelled through.
#[derive(Clone, Copy)]
pub(crate) struct StartHandles<'a> {
    pub(crate) progress: &'a AttachmentProgressSink,
    pub(crate) cancel: &'a tokio_util::sync::CancellationToken,
}

/// What provisioning a project's working copy on the blocking pool needs: the clone backend, and
/// where the project comes from.
pub(super) struct ProjectClone {
    git: tddy_git_exec_contract::GitResolver,
    repos_base_dir: Option<PathBuf>,
    spawn_client: Option<std::sync::Arc<spawn_worker::SpawnClient>>,
    os_user_owned: String,
    projects_dir_owned: PathBuf,
    project_id_owned: String,
    peer_entries: Vec<tddy_service_interface::proto::project::ProjectEntry>,
    spawn_backend: tddy_spawn::supervisor_client::SpawnBackendChoice,
    runtime: tokio::runtime::Handle,
    planner: ClonePlanner,
    project_cloner: Option<std::sync::Arc<dyn crate::project_cloner::ProjectCloner>>,
    facilitating_remote_url: Option<String>,
    progress: AttachmentProgressSink,
    cancel: tokio_util::sync::CancellationToken,
}

pub(super) fn spawn_project_clone(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    launch: ProjectClone,
) -> tokio::task::JoinHandle<Result<project_storage::ProjectData, Status>> {
    let ProjectClone {
        git,
        repos_base_dir,
        spawn_client,
        os_user_owned,
        projects_dir_owned,
        project_id_owned,
        peer_entries,
        spawn_backend,
        runtime,
        planner,
        project_cloner,
        facilitating_remote_url,
        progress,
        cancel,
    } = launch;
    let fs = fs.clone();
    let handle = tokio::task::spawn_blocking(move || {
        let backend = CloneBackend {
            git,
            choice: spawn_backend,
            spawn_client,
            os_user: os_user_owned,
            runtime,
        };
        let cloner = |git_url: &str, dest: &Path| {
            let step = CloneStep {
                backend: &backend,
                project_cloner: project_cloner.as_ref(),
                planner: &planner,
                progress: &progress,
                cancel: &cancel,
            };
            clone_as_a_start_step(&fs, &step, git_url, dest)
        };
        let provisioned = if let Some(remote_url) = facilitating_remote_url {
            tddy_projects::project_provision::ensure_project_available_from_facilitator(
                &*fs,
                &projects_dir_owned,
                &project_id_owned,
                repos_base_dir.as_deref(),
                &remote_url,
                cloner,
            )
        } else {
            // The peers' rows carry their tombstones: a project deleted there is not provisioned
            // here, whichever peer's row is newest.
            let peer_lookup = |id: &str| {
                let rows: Vec<_> = peer_entries.iter().filter(|p| p.project_id == id).collect();
                let lifecycles: Vec<_> = rows
                    .iter()
                    .map(|p| {
                        ProjectLifecycle::from_wire(&p.deleted_at, &p.deleted_by, &p.restored_at)
                    })
                    .collect();
                if ProjectLifecycle::newest(lifecycles.iter()).is_deleted() {
                    return None;
                }
                rows.first().map(|p| (p.name.clone(), p.git_url.clone()))
            };
            tddy_projects::project_provision::ensure_project_available_locally(
                &*fs,
                &projects_dir_owned,
                &project_id_owned,
                repos_base_dir.as_deref(),
                cloner,
                peer_lookup,
            )
        };
        // A clone refused before it started says why, with the status that fits.
        provisioned.map_err(|status| planner.take_failure().unwrap_or(status))
    });
    handle
}

/// What a start's `STEP_CLONE` clones with, reports to, and is stopped by.
struct CloneStep<'a> {
    backend: &'a CloneBackend,
    project_cloner: Option<&'a std::sync::Arc<dyn crate::project_cloner::ProjectCloner>>,
    planner: &'a ClonePlanner,
    progress: &'a AttachmentProgressSink,
    cancel: &'a tokio_util::sync::CancellationToken,
}

/// Clone `git_url` into `dest` as the start's `STEP_CLONE`, feeding git's progress into `progress`.
/// The clone is a step of its own, and only a clone that runs reports it: a project that is already
/// present never reaches the cloner that calls this.
fn clone_as_a_start_step(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    step: &CloneStep<'_>,
    git_url: &str,
    dest: &Path,
) -> Result<(), String> {
    let &CloneStep {
        backend,
        project_cloner,
        planner,
        progress,
        cancel,
    } = step;
    progress.begin_phase(StartStep::Clone);
    if let Some(custom) = project_cloner {
        let env = planned_env(planner, git_url)?;
        custom.clone_repo(git_url, dest, &env, cancel, &mut |line| {
            progress.clone_progress(clone_progress_event(line))
        })?;
        progress.end_phase(StartStep::Clone);
        return Ok(());
    }
    // The key is settled before anything of the clone runs (`#key-unlock` 1/7): a locked key is
    // asked for here, its passphrase never reaching this clone's ssh, and a refusal stops the start
    // with the status that fits. The URL is only known inside this closure, which runs on the
    // blocking pool — the same place the backend blocks on the supervisor's client.
    if let Err(status) = backend
        .runtime
        .block_on(planner.settle_the_key(fs, git_url))
    {
        return Err(status.message);
    }
    // Cancelling the start stops git through the handle the backend hands back once it runs.
    let env = planned_env(planner, git_url)?;
    let stopper = CloneStopper::watching(cancel, &backend.runtime);
    backend.clone_repo(
        &**fs,
        git_url,
        dest,
        &env,
        |handle| stopper.started(handle),
        |line| progress.clone_progress(clone_progress_event(line)),
    )?;
    progress.end_phase(StartStep::Clone);
    Ok(())
}

/// The environment the settled clone runs in: batch mode, through the OS user's agent.
fn planned_env(planner: &ClonePlanner, git_url: &str) -> Result<BTreeMap<String, String>, String> {
    planner.plan(git_url).map(|planned| planned.env().clone())
}

impl LaunchSessions {
    /// Ensure the project's working copy exists on this (local) host before a session starts,
    /// auto-cloning it when missing: from the local registry's `git_url` if the project is already
    /// registered here, otherwise from a peer daemon that hosts it (reusing the logical
    /// `project_id`). The blocking clone runs off the async runtime; a project unknown locally and
    /// on every peer surfaces as `NotFound`.
    ///
    /// When `agent_clone` is set, this daemon is the **owning** side of an agent clone and the
    /// project is provisioned from the facilitating daemon's `remote_git.RemoteGitService` rather
    /// than from a peer-discovered forge URL — `git clone {facilitating_instance_id}:{project_id}`
    /// with `GIT_SSH_COMMAND=tddy-remote-git-repo --daemon-url {facilitating_daemon_url}
    /// --session-token {session_token}`. That closes the two cases the peer fan-out fails for a
    /// remote owning daemon: a peer with no common room of its own, and a project whose `git_url`
    /// names a forge the peer cannot reach (PRD AC37).
    pub(crate) async fn ensure_project_available_for_start(
        &self,
        os_user: &str,
        projects_dir: &Path,
        project_id: &str,
        session_token: &str,
        agent_clone: Option<&tddy_service_interface::proto::session::AgentClonePlacement>,
        start: StartHandles<'_>,
    ) -> Result<project_storage::ProjectData, Status> {
        // Resolved lazily: only a peer-provisioned clone needs a base path. A locally-registered
        // project (the common case) never consults it, so a `None` here must not fail the start —
        // it only surfaces as an error if `ensure_project_available_locally` actually needs it.
        let StartHandles { progress, cancel } = start;
        let repos_base_dir = repos_base_for_user(os_user, self.config.repos_base_path_or_default());
        let spawn_client = self.spawn_client.clone();
        let os_user_owned = os_user.to_string();
        let projects_dir_owned = projects_dir.to_path_buf();
        let project_id_owned = project_id.to_string();

        // An agent clone provisions from its facilitating daemon directly, so it never fans out
        // `ListProjects` across the common room — the fan-out is the path that fails for a peer
        // with no room of its own, and it is the one AC37 replaces.
        let facilitating = match agent_clone {
            Some(placement) => {
                let facilitating_instance_id = placement.facilitating_daemon_instance_id.trim();
                let facilitating_daemon_url = placement.facilitating_daemon_url.trim();
                if facilitating_instance_id.is_empty() || facilitating_daemon_url.is_empty() {
                    return Err(Status::invalid_argument(format!(
                        "agent_clone placement is incomplete: facilitating_daemon_instance_id and \
                         facilitating_daemon_url are both required to provision a clone on a daemon \
                         that has never seen the project (got instance_id={facilitating_instance_id:?}, \
                         url={facilitating_daemon_url:?})"
                    )));
                }
                Some((
                    facilitating_instance_id.to_string(),
                    facilitating_daemon_url.to_string(),
                ))
            }
            None => None,
        };

        // Peer discovery is an async RPC fan-out; resolve it here rather than inside the blocking
        // clone task. It is only needed when the project is not registered on this host — a
        // locally-registered project clones from its stored `git_url` with no peer lookup — so the
        // fan-out is skipped entirely in that case. An agent clone skips the fan-out unconditionally
        // (it provisions from its facilitator, above).
        let registered_locally =
            project_storage::find_project_on(&*self.fs, projects_dir, project_id)
                .map_err(|e| Status::internal(format!("read project registry: {e}")))?
                .is_some();
        let peer_entries = if registered_locally || facilitating.is_some() {
            Vec::new()
        } else {
            self.peer_routing
                .eligible_daemon_source()
                .peer_project_entries(session_token)
                .await
        };

        let spawn_backend = self.spawn_backend.clone();
        // `ensure_project_available_locally` clones synchronously while the supervisor's client is
        // async. Handing the closure a runtime handle keeps that seam here: the closure already runs
        // on a blocking thread, which is precisely where awaiting a future by blocking belongs.
        let runtime = tokio::runtime::Handle::current();

        // The transport-shim env var a facilitator-provisioned clone sets on the `git clone` child.
        // `tddy-remote-git-repo` takes its daemon URL and session token as `--long` flags on the
        // `GIT_SSH_COMMAND` string, so a single env var carries both — the supervisor's
        // The spawn's environment passes whole except loader variables, so `GIT_SSH_COMMAND`
        // needs no listing to admit it.
        let ssh_command = facilitating.as_ref().map(|(_, daemon_url)| {
            format!(
                "{} --daemon-url {daemon_url} --session-token {session_token}",
                tddy_projects::project_provision::resolve_remote_git_repo_path()
            )
        });
        let facilitating_remote_url = facilitating
            .as_ref()
            .map(|(instance_id, _)| format!("{instance_id}:{project_id_owned}"));

        let handle = spawn_project_clone(
            &self.fs,
            ProjectClone {
                git: std::sync::Arc::clone(&self.git),
                planner: ClonePlanner::for_launch(
                    &self.fs,
                    self,
                    ssh_command,
                    &os_user_owned,
                    session_token,
                ),
                project_cloner: self.project_cloner.clone(),
                repos_base_dir,
                spawn_client,
                os_user_owned,
                projects_dir_owned,
                project_id_owned,
                peer_entries,
                spawn_backend,
                runtime,
                facilitating_remote_url,
                progress: progress.clone(),
                cancel: cancel.clone(),
            },
        );

        // No deadline: a clone is as slow as its repository and its network, and it reports its
        // progress while it runs. Only the operator's stop (or the client hanging up) ends it early.
        let cloned = handle.await;
        // A clone that ended because the start was cancelled reports that, not the failure its
        // stopped git process left behind.
        crate::start_task::refuse_a_cancelled_start(cancel)?;
        match cloned {
            Ok(res) => res.inspect_err(|status| {
                log::warn!(
                    "ensure_project_available_for_start: clone of project {project_id} failed: {status}"
                )
            }),
            Err(join_err) => Err(Status::internal(join_err.to_string())),
        }
    }
}
