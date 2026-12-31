use crate::session_room::checkout_measurement::checkout_is_repository;
use crate::session_room::poll::SessionRoomPoll;
use crate::session_room::registry::lock_wip_ref;
use crate::session_room::wip_ref::write_wip_tree_within;
use crate::session_room::wip_ref::{publish_wip_ref, tick_delta};
use log::warn;
use std::sync::Arc;
use tddy_changeset_api::api::agent_activity::AgentActivityRecord;
use tddy_daemon_extensions::split_rooms::WorktreeSnapshot;

impl SessionRoomPoll {
    /// Stage this tick's working tree, keep the delta it produced, and publish the ref that makes
    /// the objects behind that delta reachable (AC13).
    ///
    /// All of it is git against a checkout, so all of it runs on the blocking pool — the same
    /// reason [`LocalCheckout::measure`] does. One dispatch rather than three: the tree, the diff
    /// taken from it and the ref that makes it fetchable are one tick's work, and a tree that had
    /// been written by a thread which then handed it on would for that moment be an object nothing
    /// in the repository names.
    ///
    /// Measuring is deliberately *not* where this happens. `git add -A` materialises loose objects
    /// in the repository every checkout of the project shares, so it belongs where the ref that
    /// makes them reachable is published in the same breath — here — rather than in a snapshot the
    /// room takes twice a second whether or not anything came of it.
    ///
    /// A failure costs this tick its delta and nothing else: the loop measures again, and a client
    /// that was left with a gap reconciles by fetching that ref, which is what it is for.
    ///
    /// Returns the seq of the delta this tick recorded, or `None` when it produced none — which is
    /// where the tick's tool calls are attributed, so it is answered here rather than inferred from
    /// [`Self::last_delta_seq`] by arithmetic.
    /// Publish the checkout's uncommitted state once, so a participant has something to restore
    /// from before the session has moved at all.
    ///
    /// **No delta is recorded**, and that is the difference from [`Self::record_uncommitted_state`]
    /// rather than an omission. A delta is a diff between two ticks; this one has no predecessor, so
    /// a delta taken here would be the whole worktree against nothing — which a client would then
    /// apply on top of a checkout that already contains it.
    ///
    /// Silent on failure beyond the warning [`write_wip_tree_within`] already logs: the next tick
    /// takes this from the top, and the client waiting on the ref reports its own timeout, which is
    /// the report an operator can act on.
    pub(super) async fn seed_uncommitted_state(&mut self, measured: &WorktreeSnapshot) {
        let Some(worktree_root) = self.worktree_root.clone() else {
            // Split placement: the files are on the codebase daemon, and so is the ref.
            return;
        };
        if !checkout_is_repository(&*self.fs, &worktree_root) {
            self.seed_unavailable = true;
            return;
        }
        let session_id = self.session_id.clone();
        let fs = self.fs.clone();
        let room_name = self.room_name.clone();
        let git_timeout = self.git_timeout;
        let head_commit = measured.head_commit.clone();
        let wip_ref_released = Arc::clone(&self.wip_ref_released);
        let staged_root = worktree_root.clone();
        let git = self.git.clone();
        let room_git = self.room_git.clone();

        let staged = tokio::task::spawn_blocking(move || {
            let wip_tree =
                write_wip_tree_within(&*room_git, &git, &*fs, &staged_root, git_timeout);
            if wip_tree.is_empty() {
                return String::new();
            }
            // Held across the publish: see [`WipRefRelease`].
            let released = lock_wip_ref(&wip_ref_released);
            if *released {
                return String::new();
            }
            if let Err(reason) = publish_wip_ref(
                &*room_git,
                &git,
                &staged_root,
                &session_id,
                &head_commit,
                &wip_tree,
            ) {
                warn!(
                    "session_room: {room_name} could not publish its opening uncommitted state: {reason}"
                );
                return String::new();
            }
            wip_tree
        })
        .await;

        match staged {
            Ok(wip_tree) if !wip_tree.is_empty() => self.previous_wip_tree = wip_tree,
            Ok(_) => {
                if !checkout_is_repository(&*self.fs, &worktree_root) {
                    self.seed_unavailable = true;
                }
            }
            Err(join_error) => warn!(
                "session_room: {} could not take its opening uncommitted state: {join_error}",
                self.room_name
            ),
        }
    }

    pub(super) async fn record_uncommitted_state(
        &mut self,
        measured: &WorktreeSnapshot,
    ) -> Option<u64> {
        let Some(worktree_root) = self.worktree_root.clone() else {
            // Split placement. A delta is a diff between two objects of the project's repository
            // and the WIP ref lives in it, so both are published by the daemon that holds the
            // files; this one hosts the room and has nothing to stage.
            return None;
        };
        // The pair the delta is taken between: the previous tick's measurement carrying the tree it
        // wrote, and this one's carrying the tree about to be written.
        let previous = WorktreeSnapshot {
            wip_tree: self.previous_wip_tree.clone(),
            ..self.previous.clone()
        };
        let next = measured.clone();
        let seq = tddy_service_interface::session_activity::next_tick(self.last_delta_seq);
        let fs = self.fs.clone();
        let session_id = self.session_id.clone();
        let room_name = self.room_name.clone();
        let git_timeout = self.git_timeout;
        let wip_ref_released = Arc::clone(&self.wip_ref_released);

        let git = self.git.clone();
        let room_git = self.room_git.clone();
        let produced = tokio::task::spawn_blocking(move || {
            let next = WorktreeSnapshot {
                wip_tree: write_wip_tree_within(
                    &*room_git,
                    &git,
                    &*fs,
                    &worktree_root,
                    git_timeout,
                ),
                ..next
            };
            let delta = tick_delta(&*room_git, &git, &worktree_root, &previous, &next, seq);
            if !next.wip_tree.is_empty() {
                // Held across the publish: see [`WipRefRelease`].
                let released = lock_wip_ref(&wip_ref_released);
                if *released {
                    log::debug!(
                        "session_room: {room_name} closed while this tick was measuring; its uncommitted state was not republished"
                    );
                } else if let Err(reason) = publish_wip_ref(
                    &*room_git,
                    &git,
                    &worktree_root,
                    &session_id,
                    &next.head_commit,
                    &next.wip_tree,
                ) {
                    // A client can still be handed this tick's delta; what it loses is the ref it
                    // would recover from if it ever fell behind, which is worth saying so.
                    warn!("session_room: {room_name} could not publish its uncommitted state: {reason}");
                }
            }
            (next.wip_tree, delta)
        })
        .await;

        let (wip_tree, delta) = match produced {
            Ok(produced) => produced,
            Err(join_error) => {
                // A panic in the tick's git work is a bug, not a slow repository — and it must not
                // take the loop with it: the room goes on measuring and announcing.
                warn!(
                    "session_room: {} could not take this tick's uncommitted state: {join_error}",
                    self.room_name
                );
                return None;
            }
        };
        if !wip_tree.is_empty() {
            self.previous_wip_tree = wip_tree;
        }
        let delta = delta?;
        let recorded_seq = delta.seq;
        // Advanced only for a delta that exists, so the numbers a client de-duplicates by have a
        // gap exactly where one was lost. See [`Self::last_delta_seq`].
        self.last_delta_seq = Some(recorded_seq);
        // Poisoned by a panic in some other holder means one call's slice of one tick was left
        // half-computed; the ring itself is a queue of finished deltas, and refusing to record any
        // more of them would cost every client every remaining tick of the session.
        self.deltas
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .record(delta);
        Some(recorded_seq)
    }

    /// The session's coalesced calls as of now via [`ActivityTail::read_coalesced`], or `None`
    /// when its log could not be read.
    ///
    /// The log is the source because it is where every session type's calls meet and the only
    /// ordering in which a record can name a delta that exists. A failed read attributes nothing
    /// this tick — never an empty reading — and the next tick retries from the same offset.
    /// Called before the measurement: see the note at the call site.
    pub(super) async fn read_activity_log(&self) -> Option<Vec<AgentActivityRecord>> {
        // Blocking file I/O, on the blocking pool for the same reason the tick's git work is: this
        // runs on the runtime that serves every room's RPC.
        let activity_tail = Arc::clone(&self.activity_tail);
        let fs = self.fs.clone();
        match tokio::task::spawn_blocking(move || {
            activity_tail
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .read_coalesced(&*fs)
        })
        .await
        {
            Ok(Ok(log)) => Some(log),
            Ok(Err(e)) => {
                warn!(
                    "session_room: {} could not read its session's activity log; this tick attributed nothing: {e}",
                    self.room_name
                );
                None
            }
            Err(join_error) => {
                // A panic while reading the log is a bug, not a slow filesystem — and it must not
                // take the loop with it.
                warn!(
                    "session_room: {} could not read its session's activity log: {join_error}",
                    self.room_name
                );
                None
            }
        }
    }
}
