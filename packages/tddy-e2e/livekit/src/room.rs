//! A room of its own on the LiveKit server the run was given, and the participants the test puts in it.

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use livekit::prelude::{ParticipantIdentity, RoomEvent, RoomOptions};
use livekit_api::access_token::{AccessToken, VideoGrants};
use tokio::sync::mpsc;
use tokio::time::timeout;

use tddy_e2e_coder::{Seat, Terminal};

use crate::call;

/// Set by `scripts/bazel-livekit.sh`.
const SERVER_ENV: &str = "LIVEKIT_TESTKIT_WS_URL";
/// The credentials of a LiveKit server in development mode.
const DEV_KEY: &str = "devkey";
const DEV_SECRET: &str = "secret";
/// How long a participant may take to join: a program starts first, and its peer connection follows.
const JOIN_WAIT: Duration = Duration::from_secs(60);

/// A LiveKit room no other test uses.
#[derive(Debug)]
pub struct Room {
    url: String,
    name: String,
}

/// A new room on the server `LIVEKIT_TESTKIT_WS_URL` names.
pub fn a_room() -> Room {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let url = std::env::var(SERVER_ENV).unwrap_or_else(|_| {
        panic!("{SERVER_ENV} is unset: run the suite with scripts/bazel-livekit.sh")
    });
    let since_epoch = std::time::UNIX_EPOCH
        .elapsed()
        .expect("the clock is past 1970");
    let name = format!(
        "tddy-e2e-{}-{}-{}",
        std::process::id(),
        since_epoch.as_nanos(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    Room { url, name }
}

impl Room {
    /// What a program needs to join the room as `identity`.
    pub fn seat(&self, identity: &str) -> Seat {
        let token = AccessToken::with_api_key(DEV_KEY, DEV_SECRET)
            .with_identity(identity)
            .with_grants(VideoGrants {
                room_join: true,
                room: self.name.clone(),
                can_publish: true,
                can_subscribe: true,
                can_publish_data: true,
                can_update_own_metadata: true,
                ..Default::default()
            })
            .to_jwt()
            .expect("sign a LiveKit token");
        Seat {
            url: self.url.clone(),
            room: self.name.clone(),
            identity: identity.to_string(),
            token,
        }
    }

    /// Joins the room from this test.
    pub async fn join(&self, identity: &str) -> Guest {
        let seat = self.seat(identity);
        let (room, events) = livekit::Room::connect(&seat.url, &seat.token, RoomOptions::default())
            .await
            .unwrap_or_else(|error| panic!("join {} as {identity}: {error}", seat.url));
        Guest { room, events }
    }
}

/// A participant of the room that is the test's own. Dropping it leaves the room.
pub struct Guest {
    room: livekit::Room,
    events: mpsc::UnboundedReceiver<RoomEvent>,
}

impl Guest {
    /// A terminal of the program that joins, or has joined, the room as `identity`. It has 24 rows of 80 columns until it
    /// is resized.
    pub async fn terminal_of(mut self, identity: &str) -> Terminal {
        let program = ParticipantIdentity::from(identity.to_string());
        self.wait_for(&program).await;
        let (input, output) = call::open(
            self.room,
            program,
            "terminal.TerminalService",
            "StreamTerminalIO",
        );
        Terminal::attached(input, output).await
    }

    async fn wait_for(&mut self, identity: &ParticipantIdentity) {
        let joined = timeout(JOIN_WAIT, async {
            while !self.room.remote_participants().contains_key(identity) {
                assert!(self.events.recv().await.is_some(), "the room was closed");
            }
        });
        if joined.await.is_err() {
            panic!("{identity} did not join the room within {JOIN_WAIT:?}");
        }
    }
}
