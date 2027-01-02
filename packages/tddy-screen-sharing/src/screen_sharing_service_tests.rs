#![cfg(test)]

use super::*;

use std::time::Duration;

use crate::bridge_config::build_bridge_spawn_config;
use tddy_daemon_kernel_config::LiveKitConfig;

/// Reachable from the daemon, not from a browser.
const THE_INTERNAL_LIVEKIT_URL: &str = "ws://livekit.internal:7880";

/// A minter that answers with a fixed token and records the room and identity it was asked for.
#[derive(Default)]
struct RecordingMinter {
    asked: std::sync::Mutex<Vec<(String, String, Duration)>>,
}

impl tddy_daemon_extensions::RoomTokenMinter for RecordingMinter {
    fn mint(&self, room: &str, identity: &str, ttl: Duration) -> Result<String, Status> {
        self.asked
            .lock()
            .unwrap()
            .push((room.to_string(), identity.to_string(), ttl));
        Ok("the-minted-bridge-token".to_string())
    }
}

#[test]
fn the_bridge_is_handed_the_token_minted_for_its_room_and_identity() {
    // Given a daemon whose LiveKit block is complete, and the daemon's minter
    let config = DaemonConfig {
        livekit: Some(LiveKitConfig {
            url: Some(THE_INTERNAL_LIVEKIT_URL.to_string()),
            api_key: Some("an-api-key".to_string()),
            api_secret: Some("an-api-secret".to_string()),
            ..Default::default()
        }),
        ..Default::default()
    };
    let minter = RecordingMinter::default();
    let target = BridgeTarget {
        id: "desk-1".to_string(),
        host: "10.0.0.9".to_string(),
        port: 5900,
        protocol: Protocol::Vnc,
        device: None,
    };

    // When a bridge's spawn configuration is assembled
    let spawn = build_bridge_spawn_config(
        &config,
        &target,
        "operator".to_string(),
        "screenshare-desk-1",
        "desk-1-track",
        "tddy-lobby",
        &minter,
    )
    .expect("a complete block assembles a bridge");

    // Then the bridge joins with the minter's token, minted for its room and identity
    assert_eq!(spawn.livekit_token, "the-minted-bridge-token");
    assert_eq!(
        *minter.asked.lock().unwrap(),
        vec![(
            "tddy-lobby".to_string(),
            "screenshare-desk-1".to_string(),
            Duration::from_secs(tddy_livekit_api::api::DEFAULT_LIVEKIT_JWT_TTL_SECS)
        )]
    );
}
