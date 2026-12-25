//! Ports and values of the daemon's LiveKit surface. No LiveKit SDK, no logic.
//!
//! `WorktreeSource` and `RoomRoster` stay with the implementation: their signatures name
//! `tddy-daemon-kernel` and `tddy-service` types, which are deep modules an interface may not
//! depend on.

#![allow(unexpected_cfgs)]

use std::future::Future;
use std::pin::Pin;
use tddy_rpc::Status;

pub use tddy_daemon_extensions::split_rooms::{RemoteSnapshotSource, SessionTokenMinter};

/// LiveKit's id on the integration status board.
pub const LIVEKIT_INTEGRATION_ID: &str = "livekit";

/// Why a roster read produced no rooms.
///
/// The two cases are different problems for whoever is looking at the panel: one is this daemon's
/// configuration, the other is the LiveKit server or the path to it — so they reach the subscriber
/// as different status codes rather than as one opaque `internal`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RosterError {
    /// This daemon cannot address a LiveKit server API at all — credentials missing, or a
    /// `livekit.url` that is not a WebSocket address. A deployment gap, not a fault of the server.
    Unconfigured(String),
    /// The server API was addressed and the read failed, timed out, or answered with an error.
    ReadFailed(String),
}

impl From<RosterError> for Status {
    fn from(err: RosterError) -> Self {
        match err {
            // A configuration gap is a precondition the caller's daemon has not met: retrying the
            // subscription changes nothing until the operator configures LiveKit.
            RosterError::Unconfigured(reason) => Status::failed_precondition(reason),
            RosterError::ReadFailed(reason) => Status::internal(reason),
        }
    }
}

/// What makes a session's terminal drivable over LiveKit, named here so the room registry can
/// establish it in the same breath as the room without knowing what a PTY is.
///
/// The room and the terminal bridge are two participants serving one session, and they are wanted
/// at the same moment: when something reaches that session *over LiveKit*. The desktop's own host
/// is reached over IPC and needs neither, which is why neither is created when a session starts.
///
/// The method is `async_trait`'s own expansion, written out: an interface target depends on no
/// proc-macro crate, and implementations may still write `#[async_trait] impl SessionTerminalBridge`.
pub trait SessionTerminalBridge: Send + Sync {
    /// Put a participant serving `session_id`'s terminal into the room a remote client drives it
    /// from, unless one is already there or this session has no terminal to bridge.
    ///
    /// A session with no terminal is not a failure — not every session type has one, and the room
    /// is not the terminal's to refuse. A session that has one and could not be bridged is.
    fn bridge<'life0, 'life1, 'async_trait>(
        &'life0 self,
        session_id: &'life1 str,
    ) -> Pin<Box<dyn Future<Output = Result<(), Status>> + Send + 'async_trait>>
    where
        'life0: 'async_trait,
        'life1: 'async_trait,
        Self: 'async_trait;
}

/// This daemon's signing identity as it goes on the wire, ready to advertise.
///
/// Two opaque strings, deliberately: the crate that owns the keypair
/// (`tddy_daemon_auth::DaemonSigningKey`) builds this and hands it in, so the key material and the
/// crypto types stay off this crate's dependency path while the fleet still learns the key.
///
/// [`Default`] advertises no key: the advertisement then omits the pair, and peers refuse the
/// daemon's tokens rather than guess. No production daemon runs discovery without a key —
/// `runtime::build` starts the loop only for a daemon that signs — so it serves the suites that
/// exercise discovery without a signing identity.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AdvertisedSigningKey {
    /// The key id, as `tddy_github::session_token_v2::KeyId` renders it.
    pub key_id: String,
    /// SPKI DER, base64url without padding.
    pub public_key: String,
}
