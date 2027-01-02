//! `worktree.WorktreeService` — the nine RPCs a browser asks about a project's checkouts.
//!
//! Nothing here routes to a peer, and that is a property of the subject rather than an omission: a
//! worktree is a directory on the daemon that holds it, and no request in this proto carries a
//! `daemon_instance_id` to route by. What every method does instead is resolve the caller to an OS
//! user, the project to *this* host's main repo, and — for anything that touches a path — gate on
//! git's own `worktree list`, so filesystem access can never escape a real checkout.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use tddy_git_exec_contract::GitProgram;
use tddy_session_worktree_api::api::session_worktrees::SessionWorktrees;

use tddy_daemon_kernel_api::api::{SessionUserResolver, UserDirs};
use tddy_daemon_kernel_config::DaemonConfig;
use tddy_projects_api::api::ProjectStore;
use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::worktree::{
    CalculateWorktreeSizeRequest, CalculateWorktreeSizeResponse, CleanWorktreeRequest,
    CleanWorktreeResponse, ListWorktreeDirectoryRequest, ListWorktreeDirectoryResponse,
    ListWorktreesForProjectRequest, ListWorktreesForProjectResponse, ReadWorktreeFileRequest,
    ReadWorktreeFileResponse, RemoveWorktreeRequest, RemoveWorktreeResponse,
    RestoreSessionWorktreeRequest, RestoreSessionWorktreeResponse, SessionPullRequestView,
    SessionWorktreeRequest, StreamWorktreeStatsRequest, WorktreeDirEntry, WorktreeFileChunk,
    WorktreeRow, WorktreeService, WorktreeStatsEvent, WorktreeSyncState,
};
use tddy_task_idle::IdleTimeoutTracker;

use tddy_worktree_service_api::api::git_key_gate::GitKeyGate;
use tddy_worktree_service_api::api::session_pull_requests::SessionPullRequests;
use tddy_worktree_service_api::api::target_shells::TargetShells;
use tddy_worktree_service_api::api::worktree_changes::ChangedWorktree;
use tddy_worktree_service_rules::sizes::{WorktreeDiffRow, WorktreeSizeStatus};

use crate::service_helpers::{
    blocking_within, forget_a_recorded_removal, map_clean_worktree_error,
    map_remove_worktree_error, proto_worktree_size_status, worktree_row_from_diff,
};
use crate::stream::{worktree_file_frames, MpscResultStream, MpscWorktreeStatsStream};
use crate::worktree_sync::{pull_fast_forward, push_branch, read_sync_state};
use crate::worktrees::{self, WorktreeSizeCalculator, WorktreeStatsCache};

/// What must stop watching a checkout before it is taken away: the daemon's session rooms, through
/// the shared [`SessionRooms`] port.
///
/// A port rather than a direct call, because the thing that watches is a **session room**, which
/// belongs to an integration this crate does not name. The ordering it exists to preserve is the
/// whole point: a room measures its directory on an interval, so one still open on a path that has
/// just been removed shells out to git in a directory that no longer exists, and warns at the poll
/// rate for the life of the daemon. `RemoveWorktree` knows a path and never a session id, so the
/// ask is by path.
pub use tddy_daemon_extensions::SessionRooms as WorktreeRoomCloser;

/// A daemon with no session rooms — every fixture, and any embedder that hosts no rooms.
///
/// Named rather than an `Option<…>` on the service so the "nothing to close" case is a decision
/// somebody wrote down, not a `None` that could equally mean "wiring forgotten".
pub use tddy_daemon_extensions::NoSessionRooms;

/// The session inspector's Worktree-sync and PR-tab handlers (`#workqueue` 4/14).
mod inspector;

/// Everything `worktree.WorktreeService` answers from.
///
/// `Clone` is shallow and shared: the stats cache and the size calculator sit behind `Arc`s, so a
/// clone talks to the same ones. The streaming handler needs that — it hands its forwarding loop to
/// a `tokio::spawn`ed task which must own a `'static` service.
#[derive(Clone)]
pub struct WorktreeServiceImpl {
    /// The git every worktree read and write here runs.
    git: GitProgram,
    /// Where a session's worktree is set up again, injected by the wiring.
    session_worktrees: Arc<dyn SessionWorktrees>,
    config: DaemonConfig,
    tddy_data_dir: PathBuf,
    user_resolver: SessionUserResolver,
    /// The filesystem the readers, listings and measurements go through — `DiskFs` in
    /// production, injected at the composition root below so tests can substitute `MemFs`.
    fs: Arc<dyn tddy_fs_contract::Fs>,
    /// This host's project registry.
    projects: Arc<dyn ProjectStore>,
    /// The eager per-project stats walk behind `ListWorktreesForProject`.
    worktree_stats_cache: Arc<WorktreeStatsCache>,
    /// The lazy, semaphore-bounded per-worktree disk-size calculator behind `StreamWorktreeStats`
    /// and `CalculateWorktreeSize`. Shares the stats cache root, so a fresh calculator serves
    /// persisted sizes without re-walking.
    worktree_size_calculator: Arc<WorktreeSizeCalculator>,
    /// Closed before a checkout is removed — see [`WorktreeRoomCloser`].
    session_rooms: Arc<dyn WorktreeRoomCloser>,
    /// Bumped on the streaming and sizing RPCs, so relay mode's idle timer sees worktree traffic.
    idle_tracker: Option<Arc<IdleTimeoutTracker>>,
    /// The shells of target sessions' targets — see [`crate::target_worktrees`].
    target_shells: Arc<dyn TargetShells>,
    /// Target rows measured outside a stream — see [`crate::target_worktree_stats`].
    target_row_bus: Arc<crate::target_worktree_stats::TargetRowBus>,
    /// Where a session's PRs are read, bound once the host that owns the inbox exists — see
    /// [`Self::attach_pull_requests`].
    pull_requests: Arc<OnceLock<Arc<dyn SessionPullRequests>>>,
    /// Settles a remote's SSH key before Pull and Push run git (`#key-unlock` 5/7).
    git_key_gate: Option<Arc<dyn GitKeyGate>>,
    /// Told of each checkout removed, cleaned or restored (`#queue-truth` 10/12).
    worktree_changes:
        Option<Arc<dyn tddy_worktree_service_api::api::worktree_changes::WorktreeChanges>>,
    /// The per-user path layout (`#flat-ports` p10): the kernel's real resolver, built and
    /// injected by the wiring crate.
    user_dirs: Arc<dyn UserDirs>,
    /// The daemon's own routing id, resolved once by the wiring that built this service
    /// (`tddy_daemon_kernel::daemon_identity::local_instance_id_for_config`) — host-local paths
    /// key on it.
    daemon_instance_id: String,
}

mod git_key_gate;
mod host;
pub use host::WorktreeHostPorts;

/// The project's main repository on host `local_id`, read from `os_user`'s projects directory under
/// `tddy_data_dir`, or the refusal that says why not.
///
/// Every worktree RPC starts with this, in this order, and so does the project-home worktree tools
/// on the daemon: an unknown project is `NotFound` before any directory is read, and a registered
/// project whose checkout is missing on disk is `InvalidArgument`.
pub fn project_main_repo_on_host(
    projects: &dyn ProjectStore,
    user_dirs: &dyn UserDirs,
    tddy_data_dir: &std::path::Path,
    os_user: &str,
    local_id: &str,
    project_id: &str,
) -> Result<PathBuf, Status> {
    if project_id.is_empty() {
        return Err(Status::invalid_argument("project_id is required"));
    }
    let projects_dir = user_dirs
        .projects_path_for_user(os_user, Some(tddy_data_dir))
        .ok_or_else(|| Status::internal("could not resolve projects path"))?;
    projects
        .find_project(&projects_dir, project_id)
        .map_err(|e| Status::internal(e.to_string()))?
        .ok_or_else(|| Status::not_found("project not found"))?;

    let main_repo_str = projects
        .main_repo_path_for_host(&projects_dir, project_id, local_id)
        .map_err(|e| Status::internal(e.to_string()))?
        .ok_or_else(|| Status::not_found("project not found"))?;

    let main_repo = PathBuf::from(&main_repo_str);
    if !main_repo.exists() {
        return Err(Status::invalid_argument(
            "project main repo path does not exist",
        ));
    }
    Ok(main_repo)
}

#[async_trait::async_trait]
impl WorktreeService for WorktreeServiceImpl {
    type StreamWorktreeStatsStream = MpscWorktreeStatsStream;
    type StreamReadWorktreeFileStream = MpscResultStream<WorktreeFileChunk>;

    /// Every worktree of a project, with its branch/diff summary and whatever is known of its size.
    ///
    /// `refresh` re-walks the eager stats cache; the lazy calculator's view is overlaid on top of
    /// it, because a size it has computed is newer than the cache's and a size it is still
    /// computing must report `Calculating` rather than the last number anyone saw.
    async fn list_worktrees_for_project(
        &self,
        request: Request<ListWorktreesForProjectRequest>,
    ) -> Result<Response<ListWorktreesForProjectResponse>, Status> {
        let req = request.into_inner();
        let os_user = self.authorize(&req.session_token)?;
        let project_id = req.project_id.trim();
        let main_repo = self.resolve_main_repo(&os_user, project_id)?;

        let cache = Arc::clone(&self.worktree_stats_cache);
        let pid = project_id.to_string();
        let repo = main_repo.clone();
        let refresh = req.refresh;

        let git = self.git.clone();
        let snapshots = blocking_within(
            self.request_timeout(),
            "ListWorktreesForProject: cache read/refresh",
            move || {
                if refresh {
                    cache.refresh_stats_for_project(&git, &pid, &repo);
                }
                Ok(cache.list_cached_stats(&pid))
            },
        )
        .await?;

        let worktrees: Vec<WorktreeRow> = snapshots
            .into_iter()
            .map(|s| {
                // Overlay the lazy calculator's view of this worktree's size: report its status and
                // (when Cached) prefer its byte count/timestamp over the stats cache's eager walk.
                let size = self.worktree_size_calculator.state(project_id, &s.path);
                let disk_bytes = match size.status {
                    WorktreeSizeStatus::Cached => size.disk_bytes.unwrap_or(s.disk_bytes),
                    _ => s.disk_bytes,
                };
                WorktreeRow {
                    path: s.path.to_string_lossy().to_string(),
                    branch_label: s.branch_label,
                    disk_bytes,
                    changed_files: s.changed_files,
                    lines_added: s.lines_added,
                    lines_removed: s.lines_removed,
                    updated_at_unix_ms: s.updated_at_unix_ms,
                    stale: s.stale,
                    size_status: proto_worktree_size_status(size.status) as i32,
                    size_calculated_at_unix_ms: size.calculated_at_unix_ms.unwrap_or(0),
                    filesystem_free_bytes: size.filesystem_free_bytes.unwrap_or(0),
                    filesystem_total_bytes: size.filesystem_total_bytes.unwrap_or(0),
                }
            })
            .collect();

        Ok(Response::new(ListWorktreesForProjectResponse { worktrees }))
    }

    async fn remove_worktree(
        &self,
        request: Request<RemoveWorktreeRequest>,
    ) -> Result<Response<RemoveWorktreeResponse>, Status> {
        let req = request.into_inner();
        let os_user = self.authorize(&req.session_token)?;
        let project_id = req.project_id.trim();
        let worktree_path_raw = req.worktree_path.trim();
        if worktree_path_raw.is_empty() {
            return Err(Status::invalid_argument("worktree_path is required"));
        }
        if let Some(session) = self.target_session_of(&os_user, project_id, worktree_path_raw) {
            let shell = self.shell_of_target(&req.session_token, &session).await?;
            self.session_rooms
                .close_for_worktree(&PathBuf::from(&session.worktree));
            crate::target_worktrees::remove_target_worktree(shell.as_ref(), &session.worktree)
                .await?;
            self.worktree_stats_cache.invalidate_project(project_id);
            return Ok(Response::new(RemoveWorktreeResponse {
                ok: true,
                message: String::new(),
            }));
        }
        let main_repo = self.resolve_main_repo(&os_user, project_id)?;
        let worktree_path = PathBuf::from(worktree_path_raw);

        // Before the checkout goes, not after: a session room measures its directory on an
        // interval, so one still hosted for this path would shell out to git in a directory that no
        // longer exists — warning at the poll rate for the life of the daemon. This RPC removes a
        // checkout by path and never learns a session id, so the registry is asked by path.
        self.session_rooms.close_for_worktree(&worktree_path);

        let repo_blocking = main_repo.clone();
        let wt_blocking = worktree_path.clone();
        let git = self.git.clone();
        let removed = blocking_within(self.request_timeout(), "RemoveWorktree", move || {
            Ok(worktrees::remove_worktree_under_repo(
                &git,
                &repo_blocking,
                &wt_blocking,
            ))
        })
        .await?;

        match removed {
            Ok(()) => {
                self.worktree_stats_cache.invalidate_project(project_id);
                self.announce_change(&os_user, project_id, ChangedWorktree::Path(worktree_path));
                Ok(Response::new(RemoveWorktreeResponse {
                    ok: true,
                    message: String::new(),
                }))
            }
            Err(e) => Err(map_remove_worktree_error(e)),
        }
    }

    async fn clean_worktree(
        &self,
        request: Request<CleanWorktreeRequest>,
    ) -> Result<Response<CleanWorktreeResponse>, Status> {
        let req = request.into_inner();
        let os_user = self.authorize(&req.session_token)?;
        let project_id = req.project_id.trim();
        let worktree_path_raw = req.worktree_path.trim();
        if worktree_path_raw.is_empty() {
            return Err(Status::invalid_argument("worktree_path is required"));
        }
        if let Some(session) = self.target_session_of(&os_user, project_id, worktree_path_raw) {
            let shell = self.shell_of_target(&req.session_token, &session).await?;
            crate::target_worktrees::clean_target_worktree(shell.as_ref(), &session.worktree)
                .await?;
            self.worktree_stats_cache.invalidate_project(project_id);
            return Ok(Response::new(CleanWorktreeResponse {
                ok: true,
                message: String::new(),
            }));
        }
        let main_repo = self.resolve_main_repo(&os_user, project_id)?;
        let worktree_path = PathBuf::from(worktree_path_raw);

        let repo_blocking = main_repo.clone();
        let wt_blocking = worktree_path.clone();
        let git = self.git.clone();
        let cleaned = blocking_within(self.request_timeout(), "CleanWorktree", move || {
            Ok(worktrees::clean_worktree_under_repo(
                &git,
                &repo_blocking,
                &wt_blocking,
            ))
        })
        .await?;

        match cleaned {
            Ok(()) => {
                self.worktree_stats_cache.invalidate_project(project_id);
                self.announce_change(&os_user, project_id, ChangedWorktree::Path(worktree_path));
                Ok(Response::new(CleanWorktreeResponse {
                    ok: true,
                    message: String::new(),
                }))
            }
            Err(e) => Err(map_clean_worktree_error(e)),
        }
    }

    /// Cut the session's worktree again from the integration base its changeset recorded.
    ///
    /// The base is re-read rather than re-derived: the session was created against a particular
    /// commit, and restoring it against whatever the branch points at now would silently hand the
    /// agent a different tree from the one it was working in.
    async fn restore_session_worktree(
        &self,
        request: Request<RestoreSessionWorktreeRequest>,
    ) -> Result<Response<RestoreSessionWorktreeResponse>, Status> {
        let req = request.into_inner();
        let os_user = self.authorize(&req.session_token)?;
        let project_id = req.project_id.trim();
        let session_id = req.session_id.trim();
        if session_id.is_empty() {
            return Err(Status::invalid_argument("session_id is required"));
        }
        tddy_changeset_api::api::session_lifecycle::validate_session_id_segment(session_id)
            .map_err(|e| Status::invalid_argument(e.message()))?;

        let session_dir = self.session_dir_for(&os_user, session_id)?;
        if let Some(session) =
            crate::target_worktrees::target_session_in(self.fs.as_ref(), &session_dir)
        {
            let shell = self.shell_of_target(&req.session_token, &session).await?;
            let worktree_path = crate::target_worktrees::restore_target_worktree(
                self.fs.as_ref(),
                shell.as_ref(),
                &session,
            )
            .await?;
            forget_a_recorded_removal(self.fs.as_ref(), &session_dir)?;
            self.worktree_stats_cache.invalidate_project(project_id);
            return Ok(Response::new(RestoreSessionWorktreeResponse {
                ok: true,
                message: String::new(),
                worktree_path,
            }));
        }
        let main_repo = self.resolve_main_repo(&os_user, project_id)?;

        let repo_blocking = main_repo.clone();
        let session_dir_blocking = session_dir.clone();
        let worktrees_blocking = Arc::clone(&self.session_worktrees);
        let restored = blocking_within(
            self.request_timeout(),
            "RestoreSessionWorktree",
            move || {
                Ok(worktrees_blocking
                    .persisted_integration_base(&session_dir_blocking, &repo_blocking)
                    .and_then(|base_ref| {
                        worktrees_blocking.set_up_with_integration_base(
                            &repo_blocking,
                            &session_dir_blocking,
                            &base_ref,
                        )
                    }))
            },
        )
        .await?;

        match restored {
            Ok(path) => {
                forget_a_recorded_removal(self.fs.as_ref(), &session_dir)?;
                self.worktree_stats_cache.invalidate_project(project_id);
                self.announce_change(
                    &os_user,
                    project_id,
                    ChangedWorktree::Session(session_id.to_string()),
                );
                Ok(Response::new(RestoreSessionWorktreeResponse {
                    ok: true,
                    message: String::new(),
                    worktree_path: path.to_string_lossy().into_owned(),
                }))
            }
            Err(e) => Err(Status::internal(e)),
        }
    }

    async fn list_worktree_directory(
        &self,
        request: Request<ListWorktreeDirectoryRequest>,
    ) -> Result<Response<ListWorktreeDirectoryResponse>, Status> {
        let req = request.into_inner();
        let worktree_root =
            self.resolve_listed_worktree(&req.session_token, &req.project_id, &req.worktree_path)?;

        let rel_path = req.rel_path.clone();
        let fs = Arc::clone(&self.fs);
        let git = self.git.clone();
        let entries = blocking_within(self.request_timeout(), "ListWorktreeDirectory", move || {
            Ok(crate::worktree_files::list_worktree_directory_entries_on(
                &git,
                &*fs,
                &worktree_root,
                &rel_path,
            ))
        })
        .await??;

        let entries = entries
            .into_iter()
            .map(|e| WorktreeDirEntry {
                name: e.name,
                is_dir: e.is_dir,
                size_bytes: e.size_bytes,
            })
            .collect();
        Ok(Response::new(ListWorktreeDirectoryResponse { entries }))
    }

    async fn read_worktree_file(
        &self,
        request: Request<ReadWorktreeFileRequest>,
    ) -> Result<Response<ReadWorktreeFileResponse>, Status> {
        let req = request.into_inner();
        let worktree_root =
            self.resolve_listed_worktree(&req.session_token, &req.project_id, &req.worktree_path)?;

        let rel_path = req.rel_path.clone();
        let fs = Arc::clone(&self.fs);
        let git = self.git.clone();
        let content = blocking_within(self.request_timeout(), "ReadWorktreeFile", move || {
            Ok(crate::worktree_files::read_worktree_file_utf8_on(
                &git,
                &*fs,
                &worktree_root,
                &rel_path,
            ))
        })
        .await??;

        Ok(Response::new(ReadWorktreeFileResponse {
            content_utf8: content.content_utf8,
            truncated: content.truncated,
            byte_size: content.byte_size,
        }))
    }

    /// The byte-exact streaming read — AC15-AC20 of `docs/ft/daemon/session-worktree-sync.md`.
    ///
    /// Same request message, same addressing and the same `resolve_listed_worktree` gate as the
    /// unary `read_worktree_file`; what differs is what comes back. No UTF-8 decoding exists on this
    /// path to fail, and the 1 MiB truncation the unary read applies is gone — the bound is
    /// `max_attachment_bytes` and an over-cap file is **refused before the first frame** rather than
    /// shortened, because a caller cannot tell a truncated file from a whole one once the frames
    /// have started.
    async fn stream_read_worktree_file(
        &self,
        request: Request<ReadWorktreeFileRequest>,
    ) -> Result<Response<Self::StreamReadWorktreeFileStream>, Status> {
        let req = request.into_inner();
        let worktree_root =
            self.resolve_listed_worktree(&req.session_token, &req.project_id, &req.worktree_path)?;

        let rel_path = req.rel_path.clone();
        let max_bytes = self.config.max_attachment_bytes;
        let fs = Arc::clone(&self.fs);
        // The size refusal and the read are filesystem and git work, so they run off the async
        // runtime exactly as the unary read's do. Both can fail the call outright, which is why they
        // happen here rather than inside the stream: a refusal that arrived as a stream item would
        // have to be told apart from a mid-stream read error.
        let git = self.git.clone();
        let bytes = blocking_within(
            self.request_timeout(),
            "StreamReadWorktreeFile",
            move || {
                Ok(crate::worktree_files::read_worktree_file_bytes_on(
                    &git,
                    &*fs,
                    &worktree_root,
                    &rel_path,
                    max_bytes,
                ))
            },
        )
        .await??;

        let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<Result<WorktreeFileChunk, Status>>();
        for frame in worktree_file_frames(&bytes) {
            // The whole file is already in memory and the channel is unbounded, so this cannot
            // block; a send only fails once the client has gone, and then there is nothing left to
            // send it to.
            if tx.send(Ok(frame)).is_err() {
                break;
            }
        }
        Ok(Response::new(MpscResultStream::from(rx)))
    }

    /// Stream per-worktree disk-size status for a project.
    ///
    /// Emits one snapshot event carrying every worktree's current size state, then lazily enqueues
    /// size calculations (all worktrees when `recalculate_all`, otherwise only those never sized)
    /// and forwards each `Calculating` → `Cached` transition as a single-row `updated` event. The
    /// forwarding task ends when the client drops the stream.
    async fn stream_worktree_stats(
        &self,
        request: Request<StreamWorktreeStatsRequest>,
    ) -> Result<Response<Self::StreamWorktreeStatsStream>, Status> {
        self.record_rpc_activity();
        let req = request.into_inner();
        let os_user = self.authorize(&req.session_token)?;
        let project_id = req.project_id.trim();
        let main_repo = self.resolve_main_repo(&os_user, project_id)?;

        let calculator = Arc::clone(&self.worktree_size_calculator);

        // Subscribe before the snapshot is read, so no Calculating/Cached transition after it is missed.
        let mut updates = calculator.subscribe(project_id);

        // Worktrees, their branch/diff and their size state, off the async runtime and without a
        // size walk. The project-home worktree tools read this same snapshot.
        let repo = main_repo.clone();
        let snapshot_calculator = Arc::clone(&calculator);
        let snapshot_project = project_id.to_string();
        let git = self.git.clone();
        let rows = blocking_within(
            self.request_timeout(),
            "StreamWorktreeStats: git worktree list + diff",
            move || {
                Ok(worktrees::project_worktree_snapshot(
                    &git,
                    &repo,
                    &snapshot_calculator,
                    &snapshot_project,
                ))
            },
        )
        .await?;

        // Branch/diff lookup keyed by path, so each later size update rebuilds a full row.
        let diff_by_path: HashMap<PathBuf, WorktreeDiffRow> = rows
            .iter()
            .map(|r| (r.diff.path.clone(), r.diff.clone()))
            .collect();

        // Snapshot: the size state per worktree, as read before any enqueue triggered below.
        let mut snapshot: Vec<WorktreeRow> = rows
            .iter()
            .map(|r| {
                worktree_row_from_diff(
                    &r.diff,
                    r.size.status,
                    r.size.disk_bytes,
                    r.size.calculated_at_unix_ms,
                    r.size.filesystem_free_bytes,
                    r.size.filesystem_total_bytes,
                )
            })
            .collect();

        // Lazily enqueue: all worktrees on recalculate_all, otherwise only the never-sized ones.
        for r in &rows {
            let status = calculator.state(project_id, &r.diff.path).status;
            if req.recalculate_all || status == WorktreeSizeStatus::None {
                calculator.enqueue(project_id, &r.diff.path).await;
            }
        }

        let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<WorktreeStatsEvent>();
        crate::target_worktree_stats::add_target_rows(
            self,
            &req.session_token,
            project_id,
            self.sessions_dir_of(&os_user).map_or_else(Vec::new, |dir| {
                crate::target_worktree_stats::target_sessions_of_project(
                    &*self.fs, &dir, project_id,
                )
            }),
            &mut snapshot,
            &tx,
        );
        if tx
            .send(WorktreeStatsEvent {
                snapshot,
                updated: None,
            })
            .is_err()
        {
            return Ok(Response::new(MpscWorktreeStatsStream::from(rx)));
        }

        tokio::spawn(async move {
            use tokio::sync::broadcast::error::RecvError;
            loop {
                match updates.recv().await {
                    Ok(update) => {
                        // Only forward worktrees present in the snapshot; a worktree created after
                        // this subscribe is picked up by a fresh StreamWorktreeStats call.
                        let Some(diff) = diff_by_path.get(&update.path) else {
                            continue;
                        };
                        let row = worktree_row_from_diff(
                            diff,
                            update.status,
                            update.disk_bytes,
                            update.calculated_at_unix_ms,
                            update.filesystem_free_bytes,
                            update.filesystem_total_bytes,
                        );
                        if tx
                            .send(WorktreeStatsEvent {
                                snapshot: Vec::new(),
                                updated: Some(row),
                            })
                            .is_err()
                        {
                            break;
                        }
                    }
                    Err(RecvError::Lagged(_)) => {}
                    Err(RecvError::Closed) => break,
                }
            }
        });

        Ok(Response::new(MpscWorktreeStatsStream::from(rx)))
    }

    /// (Re)trigger the on-disk size calculation for a single worktree.
    ///
    /// Membership-gated on `git worktree list` exactly as `RemoveWorktree` is, and for the same
    /// reason: the path is free text, and a size walk is a recursive read of whatever it names. The
    /// result surfaces on any `StreamWorktreeStats` subscriber and in `ListWorktreesForProject`.
    async fn calculate_worktree_size(
        &self,
        request: Request<CalculateWorktreeSizeRequest>,
    ) -> Result<Response<CalculateWorktreeSizeResponse>, Status> {
        self.record_rpc_activity();
        let req = request.into_inner();
        let os_user = self.authorize(&req.session_token)?;
        let project_id = req.project_id.trim();
        let worktree_path_raw = req.worktree_path.trim();
        if worktree_path_raw.is_empty() {
            return Err(Status::invalid_argument("worktree_path is required"));
        }
        if let Some(session) = self.target_session_of(&os_user, project_id, worktree_path_raw) {
            crate::target_worktree_stats::recalculate_target_row(
                self,
                &req.session_token,
                project_id,
                session,
            );
            return Ok(Response::new(CalculateWorktreeSizeResponse {
                ok: true,
                message: String::new(),
            }));
        }
        let main_repo = self.resolve_main_repo(&os_user, project_id)?;
        let worktree_path = PathBuf::from(worktree_path_raw);

        // Membership-gate on git's own worktree list (mirrors RemoveWorktree::NotListed -> NotFound).
        let repo_check = main_repo.clone();
        let wt_check = worktree_path.clone();
        let git = self.git.clone();
        let listed = blocking_within(
            self.request_timeout(),
            "CalculateWorktreeSize: worktree membership check",
            move || {
                Ok(worktrees::worktree_path_is_listed(
                    &git,
                    &repo_check,
                    &wt_check,
                ))
            },
        )
        .await?;
        if !listed {
            return Err(Status::not_found(
                "worktree path is not in git worktree list",
            ));
        }

        self.worktree_size_calculator
            .enqueue(project_id, &worktree_path)
            .await;

        Ok(Response::new(CalculateWorktreeSizeResponse {
            ok: true,
            message: String::new(),
        }))
    }

    // `#workqueue` 4/14 — the session inspector's Worktree and PR tabs; the handlers live in
    // `service/inspector.rs`.
    type StreamSessionPullRequestStream = MpscResultStream<SessionPullRequestView>;

    async fn get_worktree_sync_state(
        &self,
        request: Request<SessionWorktreeRequest>,
    ) -> Result<Response<WorktreeSyncState>, Status> {
        self.record_rpc_activity();
        self.session_sync(
            "GetWorktreeSyncState",
            request.into_inner(),
            read_sync_state,
        )
        .await
    }

    async fn pull_worktree(
        &self,
        request: Request<SessionWorktreeRequest>,
    ) -> Result<Response<WorktreeSyncState>, Status> {
        self.record_rpc_activity();
        self.session_sync("PullWorktree", request.into_inner(), pull_fast_forward)
            .await
    }

    async fn push_worktree(
        &self,
        request: Request<SessionWorktreeRequest>,
    ) -> Result<Response<WorktreeSyncState>, Status> {
        self.record_rpc_activity();
        self.session_sync("PushWorktree", request.into_inner(), push_branch)
            .await
    }

    async fn stream_session_pull_request(
        &self,
        request: Request<SessionWorktreeRequest>,
    ) -> Result<Response<Self::StreamSessionPullRequestStream>, Status> {
        self.record_rpc_activity();
        self.session_pull_request_stream(request.into_inner()).await
    }
}
