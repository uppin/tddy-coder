//! LiveKit testcontainer implementation.
//!
//! When `LIVEKIT_TESTKIT_WS_URL` is set (e.g. `ws://127.0.0.1:12345`), connects to
//! that existing instance instead of starting a new container. Use
//! `run-livekit-testkit-server` to launch a reusable server and get the URL.

use anyhow::Result;
use livekit_api::access_token::{AccessToken, VideoGrants};
use livekit_api::services::room::RoomClient;
use livekit_api::services::{ServiceError, TwirpError, TwirpErrorCode};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use testcontainers::core::client::docker_client_instance;
use testcontainers::core::wait::{HttpWaitStrategy, WaitFor};
use testcontainers::core::IntoContainerPort;
use testcontainers::runners::AsyncRunner;
use testcontainers::GenericImage;
use testcontainers::ImageExt;

/// The pinned server image, `name:tag`. One file is the source of truth, so the testkit, the CI
/// server script (`scripts/livekit-ci-server.sh`) and `run-livekit-testkit-server` cannot drift.
// TODO(shared-livekit-ci): the pin is not yet verified by two consecutive suite runs on CI.
const LIVEKIT_IMAGE_REF: &str = include_str!("../../../.config/livekit-server.image");
const DEV_API_KEY: &str = "devkey";
const DEV_API_SECRET: &str = "secret";
const API_READY_TIMEOUT: Duration = Duration::from_secs(15);
const API_READY_INTERVAL: Duration = Duration::from_millis(200);
/// How long a participant that was leaving when its removal arrived may still be listed.
const PARTICIPANT_LEAVE_TIMEOUT: Duration = Duration::from_secs(10);
/// How often the room is re-listed while waiting for that participant to drop out.
const PARTICIPANT_LEAVE_POLL_INTERVAL: Duration = Duration::from_millis(200);

/// Bind to :0 to let the OS assign a free TCP port; returns that port.
///
/// There is an inherent TOCTOU window between release and Docker binding, but the
/// window is tiny and much preferable to hardcoding well-known ports.
///
/// The bind is on 0.0.0.0, not loopback: Docker binds the host port on every interface, so a
/// port free on 127.0.0.1 but held elsewhere (another interface's daemon, a lingering proxy)
/// would still fail its bind. A port free on all interfaces is genuinely pickable.
fn free_tcp_port() -> u16 {
    std::net::TcpListener::bind("0.0.0.0:0")
        .expect("bind :0 to find free TCP port")
        .local_addr()
        .expect("local_addr")
        .port()
}

/// Same as [`free_tcp_port`] but for UDP.
fn free_udp_port() -> u16 {
    std::net::UdpSocket::bind("0.0.0.0:0")
        .expect("bind :0 to find free UDP port")
        .local_addr()
        .expect("local_addr")
        .port()
}

/// How long a handed-out host port stays unpickable: a removed container's docker-proxy releases
/// its host ports asynchronously (testcontainers reaps on drop), so a port the OS reports free
/// may still fail Docker's bind when the next starter hands it out. Skipping recently used ports
/// removes that overlap at the source. It is not a retry — the container start below runs once —
/// and no timeout changes.
const PORT_QUARANTINE_SECS: u64 = 120;

/// Where claimed ports are recorded, shared by every test process on this host.
fn quarantine_file() -> std::path::PathBuf {
    let cache = std::env::var_os("XDG_CACHE_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir);
    cache.join("tddy").join("livekit-testkit-ports")
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// `kind:port` lines claimed within the quarantine window. TCP and UDP ports live in separate
/// spaces, so the kind is part of the key.
fn quarantined_ports(now: u64, path: &std::path::Path) -> std::collections::HashSet<(char, u16)> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| {
            let (kind, rest) = line.split_once(':')?;
            let (port, at) = rest.split_once(' ')?;
            let at: u64 = at.parse().ok()?;
            if now.saturating_sub(at) >= PORT_QUARANTINE_SECS {
                return None;
            }
            Some((kind.chars().next()?, port.parse::<u16>().ok()?))
        })
        .collect()
}

/// Record freshly handed-out ports, dropping expired entries. Concurrent starters racing on the
/// file only lose entries — a forgotten port is a missed avoidance, never an error — so no
/// locking: appends of short lines are atomic enough, and a lost rewrite degrades to the old
/// behavior for one port, not a failure.
fn claim_ports(now: u64, path: &std::path::Path, ports: &[(char, u16)]) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut lines: Vec<String> = std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| {
            let rest = line.split_once(':')?.1;
            let at: u64 = rest.split_once(' ')?.1.parse().ok()?;
            (now.saturating_sub(at) < PORT_QUARANTINE_SECS).then(|| line.to_string())
        })
        .collect();
    lines.extend(
        ports
            .iter()
            .map(|(kind, port)| format!("{kind}:{port} {now}")),
    );
    let _ = std::fs::write(path, lines.join("\n") + "\n");
}

/// One port the OS reports free that no starter claimed recently and this call has not handed
/// out yet. Bounded: with the quarantine improbably full, the OS's pick is accepted rather than
/// failing — the start below must run, not loop.
fn fresh_port(
    tcp: bool,
    quarantined: &std::collections::HashSet<(char, u16)>,
    used: &mut std::collections::HashSet<(char, u16)>,
) -> u16 {
    let kind = if tcp { 't' } else { 'u' };
    for _ in 0..16 {
        let port = if tcp {
            free_tcp_port()
        } else {
            free_udp_port()
        };
        if !quarantined.contains(&(kind, port)) && used.insert((kind, port)) {
            return port;
        }
    }
    if tcp {
        free_tcp_port()
    } else {
        free_udp_port()
    }
}

/// Env var to reuse an existing LiveKit server instead of starting a container.
/// Value: `ws://HOST:PORT` (e.g. `ws://127.0.0.1:54321`).
pub const LIVEKIT_TESTKIT_WS_URL_ENV: &str = "LIVEKIT_TESTKIT_WS_URL";

fn parse_ws_url(ws_url: &str) -> Result<(String, u16)> {
    let after_scheme = ws_url
        .strip_prefix("ws://")
        .or_else(|| ws_url.strip_prefix("wss://"))
        .ok_or_else(|| anyhow::anyhow!("Invalid URL: expected ws:// or wss://, got {}", ws_url))?;
    let (host, port_str) = after_scheme
        .rsplit_once(':')
        .ok_or_else(|| anyhow::anyhow!("Invalid URL: no port in {}", ws_url))?;
    let port: u16 = port_str
        .parse()
        .map_err(|_| anyhow::anyhow!("Invalid port in {}: {}", ws_url, port_str))?;
    Ok((host.to_string(), port))
}

/// The outcome of a removal by name that did not simply succeed.
enum RemovalFailed {
    /// Docker knows no container by that name: there was nothing to remove.
    NeverExisted,
    /// The removal itself failed, for a reason worth reporting.
    Other(anyhow::Error),
}

/// Removes the Docker container `name`, with force and its volumes.
async fn remove_docker_container(name: &str) -> Result<(), RemovalFailed> {
    use testcontainers::bollard::errors::Error as BollardError;
    use testcontainers::bollard::query_parameters::RemoveContainerOptionsBuilder;

    let options = RemoveContainerOptionsBuilder::new()
        .force(true)
        .v(true)
        .build();
    let docker = docker_client_instance()
        .await
        .map_err(|e| RemovalFailed::Other(anyhow::Error::from(e)))?;
    docker
        .remove_container(name, Some(options))
        .await
        .map_err(|error| match &error {
            BollardError::DockerResponseServerError {
                status_code: 404, ..
            } => RemovalFailed::NeverExisted,
            _ => RemovalFailed::Other(anyhow::Error::from(error)),
        })
}

/// The host ports a LiveKit container is published on.
#[derive(Clone, Copy, Debug)]
pub struct HostPorts {
    pub ws: u16,
    pub ice_tcp: u16,
    pub ice_udp: u16,
}

impl HostPorts {
    /// Three free ports that no recent container used, recorded for the next starter.
    pub fn free() -> Self {
        // Recently handed-out ports are skipped and these are claimed at once: the pick is
        // the race with a previous container's still-releasing proxy (see PORT_QUARANTINE_SECS).
        let now = now_secs();
        let quarantine = quarantine_file();
        let quarantined = quarantined_ports(now, &quarantine);
        let mut used = std::collections::HashSet::new();
        let ports = Self {
            ws: fresh_port(true, &quarantined, &mut used),
            ice_tcp: fresh_port(true, &quarantined, &mut used),
            ice_udp: fresh_port(false, &quarantined, &mut used),
        };
        claim_ports(
            now,
            &quarantine,
            &[('t', ports.ws), ('t', ports.ice_tcp), ('u', ports.ice_udp)],
        );
        ports
    }

    /// What the name of a container published on these ports starts with; a `-` and more follow.
    pub fn container_name_stem(&self) -> String {
        format!("testkit-livekit-{}", self.ws)
    }
}

/// Manages a LiveKit server Docker container for use in tests.
///
/// When `LIVEKIT_TESTKIT_WS_URL` is set, uses that instance (no container lifecycle).
pub struct LiveKitTestkit {
    _container: Option<testcontainers::ContainerAsync<GenericImage>>,
    ws_url: String,
}

impl LiveKitTestkit {
    /// Start a LiveKit server container, or connect to an existing one if
    /// `LIVEKIT_TESTKIT_WS_URL` is set.
    ///
    /// Blocks until the server's Twirp API is fully responsive (not just HTTP).
    pub async fn start() -> Result<Self> {
        if let Ok(ws_url) = std::env::var(LIVEKIT_TESTKIT_WS_URL_ENV) {
            let ws_url = ws_url.trim().to_string();
            if !ws_url.is_empty() {
                log::debug!(
                    "LiveKitTestkit::start reusing existing instance from {}",
                    LIVEKIT_TESTKIT_WS_URL_ENV
                );
                let (host, port) = parse_ws_url(&ws_url)?;
                let http_url = format!("http://{}:{}", host, port);
                Self::wait_for_api_url_async(&http_url).await?;
                log::debug!("LiveKitTestkit: API ready at {}", ws_url);
                return Ok(Self {
                    _container: None,
                    ws_url,
                });
            }
        }

        Self::start_on(HostPorts::free()).await
    }

    /// Start a LiveKit server container published on `ports`, whatever `LIVEKIT_TESTKIT_WS_URL` says.
    pub async fn start_on(ports: HostPorts) -> Result<Self> {
        let HostPorts {
            ws: port_ws,
            ice_tcp: port_ice_tcp,
            ice_udp: port_ice_udp,
        } = ports;
        let (image_name, image_tag) = LIVEKIT_IMAGE_REF
            .trim()
            .split_once(':')
            .ok_or_else(|| anyhow::anyhow!("livekit-server.image must be name:tag"))?;
        log::debug!(
            "LiveKitTestkit::start launching {}:{} container",
            image_name,
            image_tag
        );

        // LiveKit embeds its internal (container) port numbers in ICE candidates, so the host
        // port MUST equal the container port for WebRTC to be reachable. We solve this by telling
        // LiveKit to listen on the same port numbers, then mapping host:N → container:N for each.
        // Configure LiveKit ports via --config-body (inline YAML) for HTTP+ICE/TCP,
        // and via UDP_PORT env var for ICE/UDP (which does not accept a YAML key here).
        let config_body = format!("port: {port_ws}\nrtc:\n  tcp_port: {port_ice_tcp}\n");

        let http_wait = HttpWaitStrategy::new("/")
            .with_port(port_ws.tcp())
            .with_expected_status_code(200u16);

        // testcontainers creates the container before it starts it and only builds the
        // value whose Drop would remove it once the start succeeds, so a start that fails
        // (e.g. on a taken host port) would leave the container behind in the "created"
        // state. The name is fixed up front so the failure path below can remove exactly
        // what was created.
        let container_name = Self::unique_room(&ports.container_name_stem());
        let image = GenericImage::new(image_name, image_tag)
            .with_wait_for(WaitFor::from(http_wait))
            .with_cmd([
                "--dev",
                "--bind",
                "0.0.0.0",
                "--node-ip",
                "127.0.0.1",
                "--config-body",
                &config_body,
            ])
            .with_container_name(container_name.clone())
            .with_env_var("UDP_PORT", port_ice_udp.to_string())
            .with_mapped_port(port_ws, port_ws.tcp())
            .with_mapped_port(port_ice_tcp, port_ice_tcp.tcp())
            .with_mapped_port(port_ice_udp, port_ice_udp.udp());

        let container: testcontainers::ContainerAsync<GenericImage> = match image.start().await {
            Ok(container) => container,
            Err(error) => {
                let error = anyhow::Error::from(error);
                match remove_docker_container(&container_name).await {
                    // A container Docker never knew is nothing to remove.
                    Ok(()) | Err(RemovalFailed::NeverExisted) => return Err(error),
                    Err(RemovalFailed::Other(removal_error)) => {
                        return Err(error.context(format!(
                            "the failed start left container {container_name} behind, and \
                             removing it failed: {removal_error:#}"
                        )));
                    }
                }
            }
        };
        let host_port = container.get_host_port_ipv4(port_ws.tcp()).await?;

        log::debug!(
            "LiveKitTestkit: HTTP ready on port {}, probing API...",
            host_port
        );

        Self::wait_for_api(host_port).await?;

        log::debug!("LiveKitTestkit: API ready on port {}", host_port);

        let ws_url = format!("ws://127.0.0.1:{}", host_port);

        Ok(Self {
            _container: Some(container),
            ws_url,
        })
    }

    async fn wait_for_api_url_async(http_url: &str) -> Result<()> {
        let client = RoomClient::with_api_key(http_url, DEV_API_KEY, DEV_API_SECRET);

        tokio::time::timeout(API_READY_TIMEOUT, async {
            loop {
                match client.list_rooms(vec![]).await {
                    Ok(_) => return,
                    Err(e) => {
                        log::debug!("LiveKitTestkit: API not ready yet: {}", e);
                        tokio::time::sleep(API_READY_INTERVAL).await;
                    }
                }
            }
        })
        .await
        .map_err(|_| {
            anyhow::anyhow!(
                "LiveKit API at {} did not become ready within {:?}",
                http_url,
                API_READY_TIMEOUT
            )
        })
    }

    /// Poll ListRooms until the Twirp API responds, proving the full server
    /// stack (including RTC engine) has initialized.
    async fn wait_for_api(host_port: u16) -> Result<()> {
        let url = format!("http://127.0.0.1:{}", host_port);
        Self::wait_for_api_url_async(&url).await
    }

    /// A room name no other test will use: `<prefix>-<hex nanos>-<pid>-<counter>`.
    ///
    /// Every test that talks to a LiveKit server names its room with this, so two tests can never
    /// share a room whether they run in one process, in two, or against one shared server
    /// (`LIVEKIT_TESTKIT_WS_URL`). The prefix is the room's purpose, so a room left behind by an
    /// aborted test can be attributed.
    pub fn unique_room(prefix: &str) -> String {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|since_epoch| since_epoch.as_nanos())
            .unwrap_or_default();
        let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
        format!("{prefix}-{nanos:x}-{}-{counter}", std::process::id())
    }

    /// Get the WebSocket URL for connecting to the LiveKit server.
    pub fn get_ws_url(&self) -> String {
        self.ws_url.clone()
    }

    /// Evict `identity` from `room`, as the server does when it loses a participant: the participant
    /// leaves the room at once and everyone still in it is told.
    ///
    /// Dropping or aborting a client task was not that on the old SDK: a client that vanished
    /// without a clean leave stayed listed as `ACTIVE` until the server's own timeout expired
    /// (more than 12s on this server image). Since livekit 0.12 an aborted participant leaves
    /// promptly, so which of the two makes a test's "the daemon is gone" true depends on the
    /// participant's state — this strict removal, or [`Self::ensure_participant_absent`] when
    /// gone, or leaving on its own, is good enough. A daemon has more than one participant in
    /// the room, so every identity it joined with.
    pub async fn remove_participant(&self, room: &str, identity: &str) -> Result<()> {
        let http_url = format!("http://{}", self.ws_url.trim_start_matches("ws://"));
        RoomClient::with_api_key(&http_url, DEV_API_KEY, DEV_API_SECRET)
            .remove_participant(room, identity)
            .await
            .map_err(|e| anyhow::anyhow!("remove participant {identity} from {room}: {e}"))
    }

    /// Make sure `identity` is not in `room`.
    ///
    /// The removal is sent once. The server's `not_found` is proof it already left. Its
    /// `unavailable` is what a removal gets when the participant leaves after the server looked it
    /// up, so that nobody is left to answer: the room is re-listed until no participant in any
    /// state carries the identity, for at most [`PARTICIPANT_LEAVE_TIMEOUT`]. Still listed at that
    /// deadline is an error naming the identity, the room and what the removal answered; a listing
    /// that fails is an error too. Every other removal error fails at once.
    ///
    /// [`Self::remove_participant`] stays strict for callers that need the removal itself to have
    /// happened.
    pub async fn ensure_participant_absent(&self, room: &str, identity: &str) -> Result<()> {
        self.ensure_participant_absent_within(room, identity, PARTICIPANT_LEAVE_TIMEOUT)
            .await
    }

    async fn ensure_participant_absent_within(
        &self,
        room: &str,
        identity: &str,
        leave_timeout: Duration,
    ) -> Result<()> {
        let http_url = format!("http://{}", self.ws_url.trim_start_matches("ws://"));
        let client = RoomClient::with_api_key(&http_url, DEV_API_KEY, DEV_API_SECRET);
        let Err(error) = client.remove_participant(room, identity).await else {
            return Ok(());
        };
        let answer = match &error {
            ServiceError::Twirp(TwirpError::Twirp(answer)) => Some(answer.code.as_str()),
            _ => None,
        };
        let removal_error = anyhow::anyhow!("remove participant {identity} from {room}: {error}");
        match answer {
            Some(TwirpErrorCode::NOT_FOUND) => return Ok(()),
            Some(TwirpErrorCode::UNAVAILABLE) => {}
            _ => return Err(removal_error),
        }

        let deadline = tokio::time::Instant::now() + leave_timeout;
        loop {
            match client.list_participants(room).await {
                Ok(participants) if participants.iter().all(|p| p.identity != identity) => {
                    return Ok(())
                }
                Ok(_) => {}
                Err(e) => {
                    return Err(anyhow::anyhow!("list participants of {room}: {e}"));
                }
            }
            if tokio::time::Instant::now() >= deadline {
                return Err(anyhow::anyhow!(
                    "participant {identity} is still listed in {room} after \
                     {leave_timeout:?}: {removal_error}"
                ));
            }
            tokio::time::sleep(PARTICIPANT_LEAVE_POLL_INTERVAL).await;
        }
    }

    /// The identities the server holds as `ACTIVE` in `room` right now: joined *and* with ICE
    /// connectivity established, so able to exchange data with everyone else in it.
    ///
    /// A participant whose signalling joined but whose peer connection is still being negotiated
    /// is listed too, as `JOINING`/`JOINED` — and the SDK's own connect retries rejoin under the
    /// same identity — so "listed" does not mean "in the room and serving". This does.
    pub async fn active_participant_identities(&self, room: &str) -> Result<Vec<String>> {
        let http_url = format!("http://{}", self.ws_url.trim_start_matches("ws://"));
        let participants = RoomClient::with_api_key(&http_url, DEV_API_KEY, DEV_API_SECRET)
            .list_participants(room)
            .await
            .map_err(|e| anyhow::anyhow!("list participants of {room}: {e}"))?;
        Ok(participants
            .into_iter()
            .filter(|p| p.state().as_str_name() == "ACTIVE")
            .map(|p| p.identity)
            .collect())
    }

    /// Generate an access token for a participant to join a room.
    pub fn generate_token(&self, room: &str, identity: &str) -> Result<String> {
        let token = AccessToken::with_api_key(DEV_API_KEY, DEV_API_SECRET)
            .with_identity(identity)
            .with_ttl(std::time::Duration::from_secs(3600))
            .with_grants(VideoGrants {
                room_join: true,
                room: room.to_string(),
                can_publish: true,
                can_subscribe: true,
                can_update_own_metadata: true,
                ..Default::default()
            })
            .to_jwt()?;
        Ok(token)
    }
}

#[cfg(test)]
mod quarantine_tests {
    use super::*;

    fn scratch_file() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "livekit-quarantine-test-{}",
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("ports")
    }

    #[test]
    fn claimed_ports_are_quarantined_until_the_window_passes() {
        let path = scratch_file();
        claim_ports(1_000, &path, &[('t', 41000), ('u', 42000)]);
        let quarantined = quarantined_ports(1_000 + PORT_QUARANTINE_SECS - 1, &path);
        assert!(quarantined.contains(&('t', 41000)));
        assert!(quarantined.contains(&('u', 42000)));
        // TCP and UDP spaces are separate: a TCP claim never quarantines the UDP port.
        assert!(!quarantined.contains(&('u', 41000)));
        assert!(!quarantined.contains(&('t', 42000)));
        // After the window the ports are pickable again.
        let free = quarantined_ports(1_000 + PORT_QUARANTINE_SECS + 1, &path);
        assert!(!free.contains(&('t', 41000)));
    }

    #[test]
    fn fresh_ports_skip_quarantined_and_already_used_ones() {
        let path = scratch_file();
        claim_ports(2_000, &path, &[('t', 43000)]);
        let quarantined = quarantined_ports(2_000, &path);
        let mut used = std::collections::HashSet::new();
        used.insert(('t', 43001));
        // A fresh pick is neither quarantined nor already handed out; two picks differ.
        for _ in 0..8 {
            let first = fresh_port(true, &quarantined, &mut used);
            assert_ne!(first, 43000);
            let second = fresh_port(true, &quarantined, &mut used);
            assert_ne!(first, second);
        }
    }
}

/// Making a participant absent, against a stand-in for the server's room API: the answer a removal
/// gets when the participant is leaving at that same moment cannot be asked of a real server.
#[cfg(test)]
mod participant_absence_tests {
    use super::*;
    use std::io::{Read, Write};
    use std::sync::{Arc, Mutex};

    const ROOM: &str = "absence-room";
    const DAEMON_C: &str = "daemon-c";
    /// What LiveKit answers a removal whose participant left after the server looked it up.
    const NO_RESPONSE: (u16, &str) = (
        503,
        r#"{"code":"unavailable","msg":"no response from servers"}"#,
    );

    /// A room API that answers every removal with one error, and each listing with the next entry
    /// of a script; the last entry repeats.
    struct RoomApiStandIn {
        testkit: LiveKitTestkit,
        calls: Arc<Mutex<Vec<String>>>,
    }

    impl RoomApiStandIn {
        fn answering_removals_with(
            removal: (u16, &'static str),
            listings: &[&[&'static str]],
        ) -> Self {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind the stand-in");
            let address = listener.local_addr().expect("the stand-in's address");
            let calls = Arc::new(Mutex::new(Vec::new()));
            let listings: Vec<Vec<&'static str>> = listings.iter().map(|l| l.to_vec()).collect();
            let seen = Arc::clone(&calls);
            std::thread::spawn(move || {
                let mut listed = 0;
                for stream in listener.incoming() {
                    let mut stream = stream.expect("accept a call");
                    let method = read_call(&mut stream);
                    let (status, body) = if method == "RemoveParticipant" {
                        (removal.0, removal.1.as_bytes().to_vec())
                    } else {
                        let entry = &listings[listed.min(listings.len() - 1)];
                        listed += 1;
                        (200, participants_response(entry))
                    };
                    seen.lock().unwrap().push(method);
                    let head = format!(
                        "HTTP/1.1 {status} Answer\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                        body.len()
                    );
                    stream.write_all(head.as_bytes()).expect("answer the call");
                    stream.write_all(&body).expect("answer the call");
                }
            });
            Self {
                testkit: LiveKitTestkit {
                    _container: None,
                    ws_url: format!("ws://{address}"),
                },
                calls,
            }
        }

        fn calls(&self) -> Vec<String> {
            self.calls.lock().unwrap().clone()
        }
    }

    /// Reads one whole request and returns the room API method it calls.
    fn read_call(stream: &mut std::net::TcpStream) -> String {
        let mut request = Vec::new();
        let mut chunk = [0u8; 4096];
        loop {
            let text = String::from_utf8_lossy(&request).to_ascii_lowercase();
            if let Some(end) = text.find("\r\n\r\n") {
                let length = text[..end]
                    .lines()
                    .find_map(|line| line.strip_prefix("content-length:"))
                    .map_or(0, |value| value.trim().parse::<usize>().unwrap());
                if request.len() >= end + 4 + length {
                    break;
                }
            }
            let read = stream.read(&mut chunk).expect("read the call");
            assert!(read > 0, "the call ended early");
            request.extend_from_slice(&chunk[..read]);
        }
        let line = String::from_utf8_lossy(&request);
        let path = line.split_whitespace().nth(1).expect("a request path");
        path.rsplit('/').next().unwrap().to_string()
    }

    /// `ListParticipantsResponse { participants: [ParticipantInfo { identity }] }` on the wire.
    fn participants_response(identities: &[&str]) -> Vec<u8> {
        let mut response = Vec::new();
        for identity in identities {
            let mut participant = vec![0x12, identity.len() as u8];
            participant.extend_from_slice(identity.as_bytes());
            response.extend_from_slice(&[0x0a, participant.len() as u8]);
            response.extend_from_slice(&participant);
        }
        response
    }

    #[tokio::test]
    async fn a_participant_that_leaves_during_its_removal_is_absent_once_the_server_lists_it_no_more(
    ) {
        // Given a participant that is still listed when its removal finds nobody to answer
        let server = RoomApiStandIn::answering_removals_with(
            NO_RESPONSE,
            &[&["daemon-a", DAEMON_C], &["daemon-a"]],
        );

        // When
        let absent = server
            .testkit
            .ensure_participant_absent(ROOM, DAEMON_C)
            .await;

        // Then
        absent.expect("the participant left, so it is absent");
        assert_eq!(
            server.calls(),
            ["RemoveParticipant", "ListParticipants", "ListParticipants"],
            "removed once, then waited until the server listed it no more"
        );
    }

    #[tokio::test]
    async fn a_participant_the_server_keeps_listing_is_not_absent() {
        // Given a participant that stays in the room although its removal went unanswered
        let server = RoomApiStandIn::answering_removals_with(NO_RESPONSE, &[&[DAEMON_C]]);

        // When
        let absent = server
            .testkit
            .ensure_participant_absent_within(ROOM, DAEMON_C, Duration::from_millis(300))
            .await;

        // Then
        let error = absent.expect_err("it is still in the room").to_string();
        assert!(
            error.contains(DAEMON_C) && error.contains("no response from servers"),
            "names the participant and what the removal answered: {error}"
        );
    }

    #[tokio::test]
    async fn a_participant_the_server_does_not_know_is_absent() {
        // Given
        let server = RoomApiStandIn::answering_removals_with(
            (
                404,
                r#"{"code":"not_found","msg":"participant does not exist"}"#,
            ),
            &[&[]],
        );

        // When
        let absent = server
            .testkit
            .ensure_participant_absent(ROOM, DAEMON_C)
            .await;

        // Then
        absent.expect("nobody by that name is in the room");
        assert_eq!(server.calls(), ["RemoveParticipant"]);
    }

    #[tokio::test]
    async fn a_removal_the_server_refuses_fails_at_once() {
        // Given
        let server = RoomApiStandIn::answering_removals_with(
            (
                403,
                r#"{"code":"permission_denied","msg":"no room admin grant"}"#,
            ),
            &[&[]],
        );

        // When
        let absent = server
            .testkit
            .ensure_participant_absent(ROOM, DAEMON_C)
            .await;

        // Then
        let error = absent.expect_err("the removal was refused").to_string();
        assert!(error.contains("no room admin grant"), "{error}");
        assert_eq!(server.calls(), ["RemoveParticipant"]);
    }
}
