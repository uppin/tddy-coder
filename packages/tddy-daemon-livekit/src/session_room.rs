//! What a session room is called, what it knows about its checkout, when it says so — and the
//! task that hosts it.
//!
//! Product contract: `docs/ft/daemon/session-room.md`; module docs:
//! `packages/tddy-daemon-livekit/docs/session-room.md`.
//!
//! Naming and the snapshot→event rules are pure, and snapshotting is `git` against a checkout on
//! disk, so the room's lifecycle at the bottom of this file is built on a layer that is already
//! pinned without it.

pub(crate) mod checkout_measurement;
pub(crate) mod delta_store;
mod git_diff;
mod patch_parse;
mod poll;
pub(crate) mod registry;
pub(crate) mod remote_checkout;
mod tick;
mod wip_ref;

use std::path::Path;
#[cfg(test)]
use std::path::PathBuf;
#[cfg(test)]
use std::sync::Arc;
#[cfg(test)]
use std::sync::Mutex;
use std::time::Duration;

#[cfg(test)]
use tddy_rpc::Status;

pub use tddy_worktree_service::worktree_measurement::{
    snapshot_worktree, snapshot_worktree_within,
};

/// The data-channel topic worktree activity is broadcast on, re-exported from where its payload's
/// schema lives: `tddy-tools` receives on the same topic and reaches `tddy-service`
/// unconditionally, while its LiveKit dependency is feature-gated.
pub use tddy_service::worktree_activity::WORKTREE_ACTIVITY_TOPIC;

/// The data-channel topic the agent's own tool calls are broadcast on inside a session room,
/// re-exported for the same reason as [`WORKTREE_ACTIVITY_TOPIC`]: publisher and receiver live in
/// different crates, and a topic each spelled for itself fails as silence.
pub use tddy_service::session_activity::SESSION_ACTIVITY_TOPIC;

/// The data-channel topic a session's agent roster is broadcast on inside its room, re-exported for
/// the same reason as the two above.
pub use tddy_service::session_agents::SESSION_AGENTS_TOPIC;

/// The broadcast wire types, re-exported so a caller reaches the topic's payload and the module that
/// produces it through one import.
pub use tddy_service::proto::worktree_activity::{WorktreeActivityEvent, WorktreeActivityKind};

pub use tddy_daemon_kernel::peer_forwarding::session_room_name;

pub use tddy_daemon_kernel::worktree_snapshot::WorktreeSnapshot;

pub use crate::session_room::wip_ref::{seed_scratch_index_on, write_wip_tree_within};

/// The worktree's `HEAD`, re-exported from where it now lives.
///
/// Moved to `tddy-core` so the coder's presenter can stamp records with it too — `tddy-core` is
/// the only crate both the daemon and the coder depend on. Re-exported here because every caller
/// in this crate reaches it through this module.
pub use tddy_core::git_head::read_head_commit;

pub use crate::session_room::wip_ref::{delete_wip_ref, publish_wip_ref, tick_delta, wip_ref_name};

pub use crate::session_room::delta_store::{
    ActivityDelta, DeltaLookupError, DeltaScope, SessionDeltaStore, SESSION_DELTA_RING_BYTES,
    SESSION_DELTA_RING_TICKS,
};

// ---------------------------------------------------------------------------
// A tick's patch, sliced by path
// ---------------------------------------------------------------------------
//
// A tick is measured once, for the whole window, and then partitioned: each call gets the slice
// that touches the files it declared, and what no call declared is the residual. The partition is
// taken from the patch that was recorded rather than by asking git for a narrower diff again —
// which is what makes every call's slice plus the residual add back up to exactly the bytes the
// tick produced, and keeps a lookup free of a subprocess and of any dependence on the checkout
// still holding the trees the tick was measured from.
//
// Slicing is safe because a patch is a concatenation of self-contained file sections: `git apply`
// accepts any subset of them, and the sections are delimited by a byte sequence that cannot occur
// anywhere else at the start of a line — a hunk's lines are prefixed with ' ', '+', '-' or '\',
// and a binary payload's lines are base85.

pub use crate::session_room::git_diff::{
    activity_between, changed_paths_between, diff_between, room_metadata_json,
};

// ---------------------------------------------------------------------------
// Room lifecycle
// ---------------------------------------------------------------------------

/// Lifetime of the join token the facilitating daemon holds its own session room with.
///
/// Matches the split agent's token (`split_session::SPLIT_AGENT_TOKEN_TTL`), for the same reason:
/// long enough that a working day never re-authenticates, short enough that a leaked token expires.
/// The LiveKit SDK refreshes a live connection's credentials on the signalling channel, so this
/// bounds the *join*, not how long the daemon may stay in the room.
const SESSION_ROOM_TOKEN_TTL: Duration = Duration::from_secs(86_400);

pub use crate::session_room::registry::DaemonRoomHosting;

pub use tddy_daemon_extensions::OpenedRoom;

pub use crate::session_room::registry::SessionRoomRegistry;

/// Whether two paths name the same checkout, resolved through symlinks when both still exist.
///
/// `RemoveWorktree` is given a path by a browser that got it from a listing, which need not be
/// spelled the way the session recorded it (`/tmp` vs `/private/tmp` on macOS, a symlinked home).
fn same_worktree(a: &Path, b: &Path) -> bool {
    same_worktree_on(&tddy_fs::DiskFs, a, b)
}

/// [`same_worktree`] through the filesystem port.
pub fn same_worktree_on(fs: &dyn tddy_fs::Fs, a: &Path, b: &Path) -> bool {
    match (fs.canonicalize(a), fs.canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

pub use crate::session_room::checkout_measurement::{Measurement, WorktreeSource};

pub use tddy_daemon_extensions::split_rooms::{RemoteSnapshotSource, SessionTokenMinter};

pub use crate::session_room::checkout_measurement::LocalCheckout;

// ---------------------------------------------------------------------------
// Attributing the agent's calls to the tick that covers them
// ---------------------------------------------------------------------------
//
// The durable activity log is the one place every session type's tool calls meet: the daemon writes
// it for claude-cli and sandbox sessions, the coder participant for tool and cursor-cli ones. So the
// poll loop *tails that log* rather than being told about a call by whoever recorded it, and the
// room ends up with one broadcaster for every session type instead of one per writer (AC5).
//
// It is also the only ordering that can be right. A record broadcast by its writer goes out before
// the tick that measured the call has run, so a client that looks the delta up the moment it hears
// about the call is told the call is unknown — a defect on one side or the other, as far as the
// client can tell, rather than "the tick has not happened yet". Attributing here means the delta a
// record names already exists by the time the record does.

pub use crate::session_room::tick::{
    tick_activity, BroadcastActivityRows, TickActivity, TickAttributionTarget,
};

#[cfg(test)]
mod remote_checkout_tests {
    use super::*;
    use crate::session_room::remote_checkout::RemoteCheckout;

    /// The codebase daemon as this room reaches it, remembering every credential it was presented.
    ///
    /// The real peer authenticates each `GetWorktreeSnapshot` the same way it authenticates a tool
    /// call, so what a poll hands it is the whole of what this room's freshness depends on.
    #[derive(Default)]
    struct RecordingCodebaseDaemon {
        credentials_presented: Mutex<Vec<String>>,
    }

    impl RecordingCodebaseDaemon {
        fn credentials_presented(&self) -> Vec<String> {
            self.credentials_presented.lock().unwrap().clone()
        }
    }

    #[async_trait::async_trait]
    impl RemoteSnapshotSource for RecordingCodebaseDaemon {
        async fn snapshot(
            &self,
            session_token: &str,
            _codebase_session_id: &str,
            _codebase_instance_id: &str,
        ) -> Result<WorktreeSnapshot, Status> {
            self.credentials_presented
                .lock()
                .unwrap()
                .push(session_token.to_string());
            Ok(WorktreeSnapshot {
                head_commit: "c0ffee".to_string(),
                branch: "main".to_string(),
                ..Default::default()
            })
        }
    }

    /// A signing-key holder that issues a distinguishable credential each time it is asked, so a
    /// poll reusing a stored one is visible rather than merely likely: two real tokens minted in the
    /// same second are byte-identical, which would make "they differ" untestable.
    struct CountingMinter {
        issued: Mutex<u32>,
    }

    impl CountingMinter {
        fn new() -> Self {
            Self {
                issued: Mutex::new(0),
            }
        }
    }

    impl SessionTokenMinter for CountingMinter {
        fn mint(&self) -> String {
            let mut issued = self.issued.lock().unwrap();
            *issued += 1;
            format!("minted-credential-{issued}")
        }
    }

    fn a_remote_checkout(
        peer: Arc<RecordingCodebaseDaemon>,
        minter: Arc<dyn SessionTokenMinter>,
    ) -> RemoteCheckout {
        RemoteCheckout::new(
            peer,
            "0199bbbb-0000-7000-8000-00000000000b".to_string(),
            "codebase-host".to_string(),
            minter,
            PathBuf::from("/nonexistent-session-dir"),
        )
    }

    #[tokio::test]
    async fn every_poll_presents_a_freshly_minted_credential() {
        // Given a room polling a checkout on another daemon
        let peer = Arc::new(RecordingCodebaseDaemon::default());
        let checkout = a_remote_checkout(Arc::clone(&peer), Arc::new(CountingMinter::new()));

        // When it is polled twice, as a long-lived room is
        checkout.measure().await;
        checkout.measure().await;

        // Then each poll authenticated with a credential of its own. A token frozen when the
        // session started is a five-minute one (`tddy_github::SESSION_TOKEN_TTL`), so a room built
        // on it stops being able to measure anything minutes in — and `measure` reports that as
        // `Unavailable`, which is indistinguishable from an unreachable peer.
        assert_eq!(
            peer.credentials_presented(),
            vec!["minted-credential-1", "minted-credential-2"]
        );
    }
}
