//! An item's worktree on this daemon (`#queue-truth` 10/12): the worktree of each item's session —
//! its size on disk and whether it may be cleaned — is kept on the item, through the queue's own
//! door.
//!
//! Nothing here polls. A worktree is read again when something that changes it happens:
//!
//! - its session starts living or ends (the lifecycle subscriber's recorder asks);
//! - the worktree service removes, cleans or restores a checkout (it tells [`WorktreeChanges`]);
//! - the daemon starts, once, from the queues it stores.
//!
//! A Coder-target session's worktree lives on its target, out of this daemon's disk, and is not
//! recorded.

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use tddy_changeset_api::api::session_lifecycle::unified_session_dir_path;
use tddy_changeset_api::api::store::read_changeset_on;
use tddy_daemon_kernel::config::DaemonConfig;
use tddy_fs_contract::Fs;
use tddy_git_exec_contract::GitProgram;
use tddy_session_lifecycle::queue_state_sync::ChangesetItemResolver;
use tddy_work_queue::api::state_sync::{
    SessionItemResolver, WorktreeFacts, WorktreeFactsSource, WorktreeObservation, WorktreeRefresh,
};
use tddy_work_queue::state_sync::{AliveSessions, QueueWorktreeSync};
use tddy_worktree_service::api::worktree_changes::{
    ChangedWorktree, WorktreeChange, WorktreeChanges,
};

use super::QueueSyncHost;

/// The worktrees' state on a [`QueueSyncHost`].
#[derive(Default)]
pub(super) struct WorktreesState {
    /// The git the worktrees are read with; the worktrees are read only once it is attached.
    git: OnceLock<GitProgram>,
    /// The sessions whose agent lives.
    pub(super) alive: Arc<AliveSessions>,
}

/// [`WorktreeFactsSource`] over the disk and git of this host: the worktree a session's changeset
/// records, its size, and what removing it would lose.
struct SessionWorktreeFacts {
    fs: Arc<dyn Fs>,
    sessions_base: PathBuf,
    git: GitProgram,
    alive: Arc<AliveSessions>,
}

#[async_trait]
impl WorktreeFactsSource for SessionWorktreeFacts {
    async fn worktree_of(&self, session_id: &str) -> Result<Option<WorktreeFacts>, String> {
        let session_dir = unified_session_dir_path(&self.sessions_base, session_id);
        if tddy_worktree_service::target_worktrees::target_session_in(&*self.fs, &session_dir)
            .is_some()
        {
            return Ok(None);
        }
        let changeset =
            read_changeset_on(&*self.fs, &session_dir).map_err(|error| error.to_string())?;
        let Some(path) = changeset
            .worktree
            .filter(|path| !path.trim().is_empty())
            .map(PathBuf::from)
        else {
            return Ok(None);
        };
        let base = changeset.effective_worktree_integration_base_ref;
        let session_running = self.alive.is_alive(session_id);
        let fs = Arc::clone(&self.fs);
        let git = self.git.clone();
        tokio::task::spawn_blocking(move || {
            measure(&*fs, &git, &path, base.as_deref(), session_running)
        })
        .await
        .map_err(|error| error.to_string())?
    }
}

/// What is on disk at `path`: whether it exists, its size, and — when it exists — whether it has
/// uncommitted changes or commits no remote holds.
fn measure(
    fs: &dyn Fs,
    git: &GitProgram,
    path: &Path,
    base: Option<&str>,
    session_running: bool,
) -> Result<Option<WorktreeFacts>, String> {
    let facts = |size_bytes, seen| {
        Some(WorktreeFacts {
            host: String::new(),
            path: path.to_string_lossy().into_owned(),
            size_bytes,
            seen,
        })
    };
    if !path.is_dir() {
        return Ok(facts(
            None,
            WorktreeObservation {
                exists: false,
                session_running,
                ..WorktreeObservation::default()
            },
        ));
    }
    let loss = tddy_worktree_service::worktree_loss::read_local_worktree_loss(git, path, base)
        .map_err(|error| error.to_string())?;
    let size = tddy_worktree_service::directory_size_bytes_best_effort(fs, path);
    Ok(facts(
        Some(size),
        WorktreeObservation {
            exists: true,
            session_running,
            dirty: !loss.dirty_files.is_empty(),
            unpushed_commits: loss.unpushed_count,
        },
    ))
}

impl QueueSyncHost {
    /// Read worktrees with `git` from now on. Until then none is read.
    pub(in crate::runtime) fn attach_worktrees(&self, git: GitProgram) {
        if self.worktrees.git.set(git).is_err() {
            log::error!("the worktrees' git was attached twice; keeping the first");
        }
    }

    /// What the worktree service tells of each checkout it changes.
    pub(in crate::runtime) fn worktree_changes(self: &Arc<Self>) -> Arc<dyn WorktreeChanges> {
        Arc::new(ChangesToRefresh {
            host: Arc::clone(self),
        })
    }

    /// What the lifecycle recorder asks for a worktree to be read again, as `os_user`'s.
    pub(super) fn worktree_refresh_for(
        self: &Arc<Self>,
        os_user: &str,
    ) -> Arc<dyn WorktreeRefresh> {
        Arc::new(RefreshInBackground {
            host: Arc::clone(self),
            os_user: os_user.to_string(),
        })
    }

    /// Read the worktree of `session_id` again and record it on its item, as `os_user`'s. A session
    /// of no item, or whose queue is not held here, records nothing.
    async fn refresh_worktree(&self, os_user: &str, session_id: &str) {
        let Some(git) = self.worktrees.git.get() else {
            return;
        };
        let Some(sessions_base) = (self.sessions_base_resolver)(os_user) else {
            return;
        };
        let Some((queues, door)) = self.local_queue_door(os_user) else {
            return;
        };
        let fs: Arc<dyn Fs> = Arc::new(tddy_fs::DiskFs);
        let Some(item) =
            ChangesetItemResolver::new(Arc::clone(&fs), sessions_base.clone()).item_of(session_id)
        else {
            return;
        };
        let facts = SessionWorktreeFacts {
            fs,
            sessions_base,
            git: git.clone(),
            alive: Arc::clone(&self.worktrees.alive),
        };
        let sync = QueueWorktreeSync::new(
            queues,
            door,
            Arc::new(facts),
            Arc::new(tddy_daemon_kernel::now_unix_ms),
        );
        if let Err(error) = sync.refresh(&item, session_id).await {
            log::warn!("the worktree of session {session_id} was not recorded: {error}");
        }
    }

    /// The sessions of `os_user`'s queue items whose changeset records the worktree at `path`.
    fn sessions_working_in(&self, os_user: &str, path: &Path) -> Vec<String> {
        let (Some(sessions_base), Some((queues, _))) = (
            (self.sessions_base_resolver)(os_user),
            self.local_queue_door(os_user),
        ) else {
            return Vec::new();
        };
        let records = queues.list_all().unwrap_or_else(|error| {
            log::warn!("the queues of {os_user} were not listed: {error}");
            Vec::new()
        });
        let fs = tddy_fs::DiskFs;
        records
            .into_iter()
            .flat_map(|record| record.queue.nodes)
            .filter_map(|item| item.session_id)
            .filter(|session_id| {
                let dir = unified_session_dir_path(&sessions_base, session_id);
                read_changeset_on(&fs, &dir)
                    .ok()
                    .and_then(|changeset| changeset.worktree)
                    .is_some_and(|worktree| Path::new(&worktree) == path)
            })
            .collect()
    }

    /// A checkout the worktree service changed: record the worktree of every item whose session
    /// works in it.
    async fn on_worktree_change(&self, change: WorktreeChange) {
        let sessions = match change.worktree {
            ChangedWorktree::Session(session_id) => vec![session_id],
            ChangedWorktree::Path(path) => self.sessions_working_in(&change.os_user, &path),
        };
        for session_id in sessions {
            self.refresh_worktree(&change.os_user, &session_id).await;
        }
    }

    /// Once, at the daemon's start: record the worktree of every item of every queue this daemon
    /// stores, for the OS users `config` maps. The worktrees are read one after the other, off the
    /// startup path.
    pub(in crate::runtime) fn sweep_worktrees(self: &Arc<Self>, config: &Arc<DaemonConfig>) {
        let host = Arc::clone(self);
        let users: Vec<String> = config
            .users
            .snapshot()
            .into_iter()
            .map(|mapping| mapping.os_user)
            .collect();
        tokio::spawn(async move {
            for os_user in users {
                let Some((queues, _)) = host.local_queue_door(&os_user) else {
                    continue;
                };
                let records = queues.list_all().unwrap_or_else(|error| {
                    log::warn!("the queues of {os_user} were not listed: {error}");
                    Vec::new()
                });
                let sessions: Vec<String> = records
                    .into_iter()
                    .flat_map(|record| record.queue.nodes)
                    .filter_map(|item| item.session_id)
                    .collect();
                for session_id in sessions {
                    host.refresh_worktree(&os_user, &session_id).await;
                }
            }
        });
    }
}

struct ChangesToRefresh {
    host: Arc<QueueSyncHost>,
}

impl WorktreeChanges for ChangesToRefresh {
    fn changed(&self, change: WorktreeChange) {
        let host = Arc::clone(&self.host);
        tokio::spawn(async move { host.on_worktree_change(change).await });
    }
}

struct RefreshInBackground {
    host: Arc<QueueSyncHost>,
    os_user: String,
}

impl WorktreeRefresh for RefreshInBackground {
    fn refresh_worktree_of(&self, session_id: &str) {
        let host = Arc::clone(&self.host);
        let os_user = self.os_user.clone();
        let session_id = session_id.to_string();
        tokio::spawn(async move { host.refresh_worktree(&os_user, &session_id).await });
    }
}
