//! Where a session room's picture of its checkout comes from: the measurement result, the
//! [`WorktreeSource`] port, and the local checkout measured through it.

use crate::checkout_probe::{probe_checkout, CheckoutProbe};
use log::warn;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tddy_daemon_extensions::split_rooms::WorktreeSnapshot;
use tddy_git_exec_contract::GitProgram;
use tddy_session_worktree_head::read_head_commit_on;
use tddy_worktree_service_api::api::host_worktrees::RoomGit;

/// One measurement of the hosted checkout, and what the session shares alongside it.
pub struct MeasuredWorktree {
    pub snapshot: WorktreeSnapshot,
    pub attachments: Vec<String>,
}

/// What one attempt to measure the checkout produced.
pub enum Measurement {
    Taken(MeasuredWorktree),
    /// Nothing was measured this time, and the next tick should simply try again — the source's
    /// own problem (a repository that did not answer, a host that could not be reached), not the
    /// checkout's.
    Unavailable,
    /// Git did not read a HEAD that the checkout does have. Read as a measurement this would say "no
    /// commit": the room would announce a commit to the empty sha and publish the session's work
    /// without a parent, which stops every mirror of it. So a tick does nothing and the next one
    /// tries again, while a room that is being opened opens with its summary marked unavailable: a
    /// slow disk must not keep a session from starting.
    HeadUnread {
        attachments: Vec<String>,
    },
    /// The checkout is gone. Distinct from `Unavailable` because there is nothing to come back to:
    /// a missing checkout answers every git question with silence, which read as a measurement
    /// would look like "HEAD moved to the empty sha" and announce a commit that never happened.
    Gone,
    /// The checkout exists but is not a git checkout (no `.git`, or a `.git` naming a gitdir that
    /// was pruned). Unlike [`Measurement::Gone`] the room keeps running — it still tails the
    /// session's activity — but there is nothing for git to measure, so the poll stops asking.
    NotARepository {
        reason: String,
    },
}

/// Where a room's picture of its checkout comes from.
///
/// A trait rather than a call to git, because the daemon hosting a room and the host holding the
/// checkout need not be the same machine: the only source today measures a local checkout, and a
/// remote one — asking the daemon that holds the worktree over RPC — is the shape this exists for.
/// The poll loop below is written against this and knows nothing about git.
#[async_trait::async_trait]
pub trait WorktreeSource: Send + Sync {
    async fn measure(&self) -> Measurement;
}

/// Whether `root` probes as a usable git checkout.
pub(super) fn checkout_is_repository(fs: &dyn tddy_fs_contract::Fs, root: &Path) -> bool {
    matches!(probe_checkout(fs, root), CheckoutProbe::Repository)
}

/// A checkout on this host's filesystem, measured by shelling out to git.
pub struct LocalCheckout {
    pub(super) git: GitProgram,
    pub(super) room_git: std::sync::Arc<dyn RoomGit>,
    pub(super) fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    pub(super) worktree_root: PathBuf,
    pub(super) session_dir: PathBuf,
    pub(super) git_timeout: Duration,
}

impl LocalCheckout {
    /// Measure `worktree_root`, listing the attachments in `session_dir`, each git command bounded
    /// by `git_timeout`.
    #[must_use]
    pub fn new(
        git: GitProgram,
        fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
        room_git: std::sync::Arc<dyn RoomGit>,
        worktree_root: PathBuf,
        session_dir: PathBuf,
        git_timeout: Duration,
    ) -> Self {
        Self {
            git,
            room_git,
            fs,
            worktree_root,
            session_dir,
            git_timeout,
        }
    }
}

#[async_trait::async_trait]
impl WorktreeSource for LocalCheckout {
    /// Measure the checkout without ever making the caller wait on git.
    ///
    /// The measurement runs on the blocking pool and bounds *itself* by `git_timeout`
    /// ([`WorktreeMeasurement::snapshot_worktree_within`](tddy_worktree_service_api::api::host_worktrees::WorktreeMeasurement::snapshot_worktree_within)), killing any `git` that overruns. That is the difference
    /// between "the waiter gave up" and "the work stopped": a repository that has stopped answering
    /// (a stale index lock, a filesystem that went away) costs this worktree its freshness for a
    /// tick and nothing else, rather than leaving a pool thread and up to four `git` children
    /// behind on every poll until the process-wide blocking pool is full and every other blocking
    /// caller — the spawn worker, worktree removal — is stuck behind it (PRD NFR2).
    async fn measure(&self) -> Measurement {
        if !self.worktree_root.is_dir() {
            return Measurement::Gone;
        }
        match probe_checkout(&*self.fs, &self.worktree_root) {
            CheckoutProbe::Repository => {}
            CheckoutProbe::NoGitDir => {
                return Measurement::NotARepository {
                    reason: format!("{} has no .git", self.worktree_root.display()),
                };
            }
            CheckoutProbe::MissingGitDir(gitdir) => {
                return Measurement::NotARepository {
                    reason: format!(
                        "{}'s .git names {}, which does not exist (a pruned worktree)",
                        self.worktree_root.display(),
                        gitdir.display()
                    ),
                };
            }
        }
        let worktree_root = self.worktree_root.clone();
        let session_dir = self.session_dir.clone();
        let git_timeout = self.git_timeout;
        let git = self.git.clone();
        let fs = self.fs.clone();
        let room_git = self.room_git.clone();
        match tokio::task::spawn_blocking(move || {
            let snapshot = room_git.snapshot_worktree_within(&git, &worktree_root, git_timeout);
            let attachments = attachment_basenames(&*fs, &session_dir);
            if snapshot.head_commit.is_empty()
                && !read_head_commit_on(&*fs, &worktree_root).is_empty()
            {
                return Measurement::HeadUnread { attachments };
            }
            Measurement::Taken(MeasuredWorktree {
                snapshot,
                attachments,
            })
        })
        .await
        {
            Ok(measurement) => measurement,
            Err(join_error) => {
                // A panic in the measuring task is a bug, not a slow repository.
                warn!("session_room: measuring the checkout panicked: {join_error}");
                Measurement::Unavailable
            }
        }
    }
}

/// The basenames of what the session shares, so a joining agent discovers them from the room's
/// metadata instead of asking for a listing it would first have to know to request.
pub(super) fn attachment_basenames(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
) -> Vec<String> {
    tddy_workflow::session_attachments_from(tddy_fs_contract::regular_files_in(
        fs,
        &tddy_workflow::session_attachments_root(session_dir),
    ))
    .into_iter()
    .map(|attachment| attachment.basename)
    .collect()
}
