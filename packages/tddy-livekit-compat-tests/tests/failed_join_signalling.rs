//! Joins that fail or are cancelled leave no signalling connection behind, and a participant that is
//! dropped leaves its room.
//!
//! The first two are regression guards recorded by the #bounds n2 dig (2026-12-04): on livekit 0.7.47
//! they already hold through tddy's `LiveKitParticipant::connect` — a failed or cancelled join closes
//! its signalling. They stay so an SDK change that reopens the leak is caught. The last is #bounds n10's.
//!
//! Run with: `scripts/bazel-livekit.sh //packages/tddy-livekit-compat-tests:all`; this suite is
//! `nonhermetic-test-failed_join_signalling`

use std::time::Duration;

use livekit::prelude::RoomOptions;
use livekit::webrtc::prelude::ContinualGatheringPolicy;
use livekit::webrtc::prelude::IceTransportsType;
use serial_test::serial;
use tddy_livekit::participant::LiveKitParticipant;
use tddy_livekit_testkit::LiveKitTestkit;
use tddy_service::{EchoServiceImpl, EchoServiceServer};
use tddy_testing_commons::wait::{eventually, eventually_awaiting};

const SETTLE: Duration = Duration::from_secs(30);

/// Options under which ICE can never connect: relay-only transport with no TURN server to relay
/// through, so the engine has no candidate pair to check and gives up at its ICE timeout. One join
/// attempt, so a failure costs one timeout rather than four.
fn options_that_never_complete_ice() -> RoomOptions {
    let mut options =
        tddy_livekit::room_options::tddy_room_options(ContinualGatheringPolicy::GatherOnce);
    options.rtc_config.ice_transport_type = IceTransportsType::Relay;
    options.join_retries = 0;
    options
}

/// A failed join under its own identity, so the server lists each attempt separately.
async fn a_join_as_that_fails_at_ice(livekit: &LiveKitTestkit, room: &str, identity: &str) {
    let token = livekit.generate_token(room, identity).expect("a token");
    let outcome = LiveKitParticipant::connect(
        &livekit.get_ws_url(),
        &token,
        EchoServiceServer::new(EchoServiceImpl),
        options_that_never_complete_ice(),
        None,
        None,
    )
    .await;
    assert!(
        outcome.is_err_and(|e| e.to_string().contains("wait_pc_connection timed out")),
        "the join did not fail at ICE, which is the failure under test"
    );
}

/// A join through tddy's participant that its caller gives up on while the SDK is still waiting for
/// ICE — what a join deadline or a daemon shutting down mid-join does to the connect future.
async fn a_join_as_cancelled_while_waiting_for_ice(
    livekit: &LiveKitTestkit,
    room: &str,
    identity: &str,
) {
    let token = livekit.generate_token(room, identity).expect("a token");
    let ws_url = livekit.get_ws_url();
    let connect = LiveKitParticipant::connect(
        &ws_url,
        &token,
        EchoServiceServer::new(EchoServiceImpl),
        options_that_never_complete_ice(),
        None,
        None,
    );
    let outcome = tokio::time::timeout(CANCEL_DURING_ICE_AFTER, connect).await;
    assert!(
        outcome.is_err(),
        "the connect ended before the caller gave up on it"
    );
}

/// Past the signal join response, well before the SDK's own ICE timeout.
const CANCEL_DURING_ICE_AFTER: Duration = Duration::from_secs(4);

/// Established TCP connections this process holds to the LiveKit server's signal port — one per
/// live signalling websocket.
fn signal_connections_to(livekit: &LiveKitTestkit) -> usize {
    let port = livekit
        .get_ws_url()
        .rsplit(':')
        .next()
        .and_then(|p| p.trim_end_matches('/').parse::<u16>().ok())
        .expect("the testkit's ws url names a port");
    let listing = std::process::Command::new("lsof")
        .args([
            "-a",
            "-n",
            "-P",
            "-p",
            &std::process::id().to_string(),
            &format!("-iTCP:{port}"),
            "-sTCP:ESTABLISHED",
        ])
        .output()
        .expect("lsof");
    // One header line when anything matched, then one line per connection.
    String::from_utf8_lossy(&listing.stdout)
        .lines()
        .count()
        .saturating_sub(1)
}

#[tokio::test(flavor = "multi_thread")]
#[serial]
async fn failed_and_cancelled_joins_leave_no_signalling_connection_open() {
    // Given
    let livekit = LiveKitTestkit::start().await.expect("a LiveKit server");
    let room = LiveKitTestkit::unique_room("join-signalling");
    let before = signal_connections_to(&livekit);

    // When two joins fail at ICE and two are cancelled while waiting for it
    a_join_as_that_fails_at_ice(&livekit, &room, "failed-1").await;
    a_join_as_that_fails_at_ice(&livekit, &room, "failed-2").await;
    a_join_as_cancelled_while_waiting_for_ice(&livekit, &room, "cancelled-1").await;
    a_join_as_cancelled_while_waiting_for_ice(&livekit, &room, "cancelled-2").await;

    // Then
    eventually(
        "no signalling connection of a failed or cancelled join is still open",
        SETTLE,
        || match signal_connections_to(&livekit) {
            now if now <= before => Ok(now),
            now => Err(format!(
                "{now} signalling connections open, {before} before the joins"
            )),
        },
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
#[serial]
async fn the_signalling_probe_sees_a_connected_participant() {
    // Given
    let livekit = LiveKitTestkit::start().await.expect("a LiveKit server");
    let room = LiveKitTestkit::unique_room("probe-sanity");
    let before = signal_connections_to(&livekit);
    let token = livekit
        .generate_token(&room, "probe-sanity")
        .expect("a token");

    // When
    let connected = LiveKitParticipant::connect(
        &livekit.get_ws_url(),
        &token,
        EchoServiceServer::new(EchoServiceImpl),
        tddy_livekit::room_options::tddy_room_options(ContinualGatheringPolicy::GatherOnce),
        None,
        None,
    )
    .await
    .expect("a normal join connects");
    let during = signal_connections_to(&livekit);
    drop(connected);

    // Then
    assert!(
        during > before,
        "probe saw {during} during, {before} before"
    );
}

async fn not_listed_as_active(
    livekit: &LiveKitTestkit,
    room: &str,
    identity: &str,
) -> Result<(), String> {
    let active = livekit
        .active_participant_identities(room)
        .await
        .map_err(|e| e.to_string())?;
    if active.iter().any(|id| id == identity) {
        Err(format!("{identity} is still in {room}: {active:?}"))
    } else {
        Ok(())
    }
}

#[tokio::test(flavor = "multi_thread")]
#[serial]
async fn dropping_a_participant_takes_it_out_of_the_room() {
    // Given a participant that joined and is active in its room
    let livekit = LiveKitTestkit::start().await.expect("a LiveKit server");
    let room = LiveKitTestkit::unique_room("participant-drop");
    let token = livekit
        .generate_token(&room, "leaving-daemon")
        .expect("a token");
    let participant = LiveKitParticipant::connect(
        &livekit.get_ws_url(),
        &token,
        EchoServiceServer::new(EchoServiceImpl),
        tddy_livekit::room_options::tddy_room_options(ContinualGatheringPolicy::GatherOnce),
        None,
        None,
    )
    .await
    .expect("a normal join connects");
    eventually_awaiting("the participant is active", SETTLE, || async {
        match not_listed_as_active(&livekit, &room, "leaving-daemon").await {
            Ok(()) => Err("not active yet".to_string()),
            Err(_) => Ok(()),
        }
    })
    .await;

    // When it is dropped (its connection's owner went away)
    drop(participant);

    // Then — well before the server's own departure timeout
    eventually_awaiting(
        "the dropped participant has left the room",
        Duration::from_secs(5),
        || not_listed_as_active(&livekit, &room, "leaving-daemon"),
    )
    .await;
}
