//! The LiveKit credentials a spawned process is given, read from the daemon's configuration.

use crate::DaemonConfig;

/// LiveKit credentials to pass to spawned process (url, api_key, api_secret).
/// Optional `common_room` forces all daemon spawns into one LiveKit room.
#[derive(Debug, Clone)]
pub struct LiveKitCreds {
    pub url: String,
    pub api_key: String,
    pub api_secret: String,
    /// When set (non-empty after trim), spawned processes use this room instead of `daemon-{session_id}`.
    pub common_room: Option<String>,
    /// When set, LiveKit server identity is `daemon-{id}-{session_id}` (multi-host).
    pub daemon_instance_id: Option<String>,
}

/// True when sessions join a shared LiveKit room (`livekit.common_room`), so participant identities
/// must be disambiguated per daemon instance (see [`livekit_spawn_daemon_instance_id`]).
fn livekit_common_room_is_set(config: &DaemonConfig) -> bool {
    config
        .livekit
        .as_ref()
        .and_then(|l| l.common_room.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .is_some()
}

/// Instance id segment for **`tddy-coder` LiveKit identity** (`daemon-{instance}-{session}`).
///
/// `daemon_instance_id` is the daemon's own routing id, resolved by the caller with
/// `tddy_daemon_kernel::daemon_identity::local_instance_id_for_config` — the spawn layer does not
/// re-derive the identity the daemon already knows (`#flat-ports` p10). When
/// **`livekit.common_room`** is set, every spawned coder joins that shared room; use the same
/// effective id so identities never collide with another daemon on the same host and match
/// **ConnectSession** / **ResumeSession**.
///
/// When common room is unset, rooms are per-session (`daemon-{session_id}`) and the legacy rule
/// applies: only honor an explicit `daemon_instance_id` YAML override (no implicit hostname).
pub fn livekit_spawn_daemon_instance_id(
    config: &DaemonConfig,
    daemon_instance_id: &str,
) -> Option<String> {
    if livekit_common_room_is_set(config) {
        Some(daemon_instance_id.to_string())
    } else {
        config
            .daemon_instance_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    }
}

/// Build LiveKitCreds from daemon config. `daemon_instance_id` is the daemon's own routing id —
/// see [`livekit_spawn_daemon_instance_id`].
pub fn livekit_creds_from_config(
    config: &DaemonConfig,
    daemon_instance_id: &str,
) -> Option<LiveKitCreds> {
    let lk = config.livekit.as_ref()?;
    let url = lk.url.as_ref()?.clone();
    let api_key = lk.api_key.as_ref()?.clone();
    let api_secret = lk.api_secret.as_ref()?.clone();
    Some(LiveKitCreds {
        url: lk.public_url.as_ref().cloned().unwrap_or(url),
        api_key,
        api_secret,
        common_room: lk.common_room.clone(),
        daemon_instance_id: livekit_spawn_daemon_instance_id(config, daemon_instance_id),
    })
}

#[cfg(test)]
mod livekit_creds_from_config_tests {
    use super::livekit_creds_from_config;
    use crate::DaemonConfig;

    const LIVEKIT_URL: &str = "wss://livekit.example.com:7883";

    /// A complete LiveKit block whose `public_url` line is `public_url_value` verbatim.
    fn a_daemon_whose_public_url_is(public_url_value: &str) -> DaemonConfig {
        serde_yaml::from_str(&format!(
            "livekit:\n  enabled: true\n  url: {LIVEKIT_URL}\n  public_url: {public_url_value}\n  \
             api_key: devkey\n  api_secret: the-secret\n  common_room: tddy-lobby\n"
        ))
        .expect("the daemon fixture did not parse")
    }

    #[test]
    fn dials_the_livekit_url_when_the_public_url_was_saved_blank() {
        // Given a daemon whose Settings screen saved the public URL blank
        let config = a_daemon_whose_public_url_is("''");

        // When the coordinates a session's terminal is bridged with are derived
        let creds = livekit_creds_from_config(&config, "daemon-west-1")
            .expect("the fixture has complete creds");

        // Then the server the daemon itself connects to is dialled, not an empty URL
        assert_eq!(creds.url, LIVEKIT_URL);
    }
}

#[cfg(test)]
mod livekit_spawn_instance_id_tests {
    use super::livekit_spawn_daemon_instance_id;
    use crate::{DaemonConfig, LiveKitConfig};

    #[test]
    fn without_common_room_only_yaml_instance_id_opt_in() {
        let base = DaemonConfig {
            livekit: Some(LiveKitConfig {
                url: Some("ws://x".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(livekit_spawn_daemon_instance_id(&base, "routing-1"), None);
        let c = DaemonConfig {
            livekit: base.livekit.clone(),
            daemon_instance_id: Some(" west ".into()),
            ..Default::default()
        };
        assert_eq!(
            livekit_spawn_daemon_instance_id(&c, "routing-1").as_deref(),
            Some("west")
        );
    }

    #[test]
    fn with_common_room_uses_local_instance_id_even_without_yaml_override() {
        let c = DaemonConfig {
            livekit: Some(LiveKitConfig {
                url: Some("ws://x".into()),
                common_room: Some("lobby".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let id = livekit_spawn_daemon_instance_id(&c, "routing-1").expect("some");
        assert_eq!(
            id, "routing-1",
            "the common room shares the daemon's routing id"
        );
    }
}
