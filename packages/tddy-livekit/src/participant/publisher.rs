use crate::chunking;
use crate::envelope::encode_response;
use crate::participant::RPC_TOPIC;
use crate::proto::RpcResponse;
use crate::rpc_trace;
use livekit::prelude::*;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, Mutex};

/// Shared publisher that survives room reconnection cycles.
/// Output tasks hold a clone and retry publishing through the latest `LocalParticipant`
/// when the room reconnects during token refresh.
#[derive(Clone)]
pub(crate) struct SharedPublisher {
    local: Arc<Mutex<Option<LocalParticipant>>>,
    notify: Arc<tokio::sync::Notify>,
    /// Set once the connection this publisher serves has ended: nothing will ever replace its
    /// participant again, so a publish fails at once instead of retrying against it.
    // TODO(livekit-publisher): read by `publish_data` once implemented; drop this `allow` then.
    #[cfg_attr(not(test), allow(dead_code))]
    ended: Arc<std::sync::atomic::AtomicBool>,
    /// Counted into while a publish waits on a retry (`livekit.publisher.retrying`).
    // TODO(livekit-publisher): read by `publish_data` once implemented; drop this `allow` then.
    #[cfg_attr(not(test), allow(dead_code))]
    retrying: tddy_limits::LimitHandle,
}

/// The limit publishes waiting on a retry are counted under.
pub const RETRYING_LIMIT: &str = "livekit.publisher.retrying";

/// What a publish on an ended connection fails with.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "TODO(livekit-publisher): wired into the serve loop by green"
    )
)]
pub const CONNECTION_ENDED: &str = "the LiveKit connection this publisher served has ended";

fn retrying_limit_spec() -> tddy_limits::LimitSpec {
    tddy_limits::LimitSpec::new(RETRYING_LIMIT, tddy_limits::LimitKind::Queue)
}

fn process_retrying_limit() -> tddy_limits::LimitHandle {
    static LIMIT: std::sync::OnceLock<tddy_limits::LimitHandle> = std::sync::OnceLock::new();
    LIMIT
        .get_or_init(|| tddy_limits::LimitRegistry::process().register(retrying_limit_spec()))
        .clone()
}

impl SharedPublisher {
    pub(crate) fn new() -> Self {
        Self {
            local: Arc::new(Mutex::new(None)),
            notify: Arc::new(tokio::sync::Notify::new()),
            ended: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            retrying: process_retrying_limit(),
        }
    }

    /// Count this publisher's retrying publishes into `limits` instead of the process registry.
    #[must_use]
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "TODO(livekit-publisher): wired into the serve loop by green"
        )
    )]
    pub(crate) fn with_limits(mut self, limits: &tddy_limits::LimitRegistry) -> Self {
        self.retrying = limits.register(retrying_limit_spec());
        self
    }

    /// The connection this publisher served has ended: every publish from now on fails with
    /// [`CONNECTION_ENDED`] at once, and publishes waiting on a retry give up.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "TODO(livekit-publisher): wired into the serve loop by green"
        )
    )]
    pub(crate) fn end(&self) {
        // TODO(livekit-publisher): implement — set `ended`, wake the waiters.
        let _ = (&self.ended, &self.retrying);
    }

    pub(super) async fn update(&self, lp: LocalParticipant) {
        *self.local.lock().await = Some(lp);
        self.notify.notify_waiters();
    }

    /// Publish data on `topic`, retrying with the latest LocalParticipant during reconnection gaps.
    ///
    /// `topic` is a parameter because the same indirection carries RPC responses ([`RPC_TOPIC`],
    /// addressed) and room-wide broadcasts ([`crate::BroadcastPublisher`], unaddressed): both need
    /// the current participant rather than the one that existed when they were wired up.
    pub(crate) async fn publish_data(
        &self,
        payload: Vec<u8>,
        topic: &str,
        destination_identities: &[ParticipantIdentity],
    ) -> Result<(), String> {
        for attempt in 0..30 {
            let local = { self.local.lock().await.clone() };
            if let Some(lp) = local {
                let packet = DataPacket {
                    payload: payload.clone(),
                    topic: Some(topic.to_string()),
                    reliable: true,
                    destination_identities: destination_identities.to_vec(),
                };
                if lp.publish_data(packet).await.is_ok() {
                    return Ok(());
                }
                if attempt == 0 {
                    log::debug!("[reconnect] publish_data failed, waiting for new participant");
                }
            }
            tokio::select! {
                _ = self.notify.notified() => {}
                _ = tokio::time::sleep(Duration::from_millis(500)) => {}
            }
        }
        Err("publish_data failed after 30 retries during reconnection".to_string())
    }
}

/// Spawn the response-drain task for a one-shot (non-reconnecting) connection ([`LiveKitParticipant::connect`]):
/// publishes directly through the given `LocalParticipant` snapshot.
pub(super) fn spawn_response_drain(
    mut outgoing_rx: mpsc::Receiver<(String, RpcResponse)>,
    local: LocalParticipant,
) {
    tokio::spawn(async move {
        while let Some((peer, response)) = outgoing_rx.recv().await {
            let request_id = response.request_id;
            match encode_response(response) {
                Ok(encoded) => {
                    // Fits-in-one-packet responses go out raw; oversized ones (e.g. a big
                    // StreamSessionActivity snapshot) are split into per-packet chunk frames.
                    let message_id = chunking::next_message_id();
                    let dest = vec![ParticipantIdentity::from(peer)];
                    let mut publish_error = None;
                    for frame in chunking::frame_for_transport(message_id, &encoded) {
                        let packet = DataPacket {
                            payload: frame,
                            topic: Some(RPC_TOPIC.to_string()),
                            reliable: true,
                            destination_identities: dest.clone(),
                        };
                        if let Err(e) = local.publish_data(packet).await {
                            publish_error = Some(e);
                            break;
                        }
                    }
                    if let Some(e) = publish_error {
                        log::error!(
                            "[echo_server] RPC request_id={} publish failed: {}",
                            request_id,
                            e
                        );
                    } else {
                        rpc_trace!(
                            "LiveKitParticipant: published response request_id={}",
                            request_id
                        );
                    }
                }
                Err(e) => {
                    log::error!(
                        "[echo_server] RPC request_id={} response encode failed: {}",
                        request_id,
                        e
                    );
                }
            }
        }
        log::debug!("LiveKitParticipant: response drain task ended");
    });
}

/// Spawn the response-drain task for a reconnect-resilient connection ([`LiveKitParticipant::run_with_reconnect_metadata`]):
/// publishes through `shared_publisher`, which retries against whatever `LocalParticipant` is
/// current across reconnection cycles.
pub(super) fn spawn_response_drain_reconnectable(
    mut outgoing_rx: mpsc::Receiver<(String, RpcResponse)>,
    shared_publisher: SharedPublisher,
) {
    tokio::spawn(async move {
        while let Some((peer, response)) = outgoing_rx.recv().await {
            let request_id = response.request_id;
            match encode_response(response) {
                Ok(encoded) => {
                    // See spawn_response_drain: raw when it fits, chunk frames when oversized.
                    let message_id = chunking::next_message_id();
                    let dest = [ParticipantIdentity::from(peer)];
                    let mut publish_error = None;
                    for frame in chunking::frame_for_transport(message_id, &encoded) {
                        if let Err(e) = shared_publisher.publish_data(frame, RPC_TOPIC, &dest).await
                        {
                            publish_error = Some(e);
                            break;
                        }
                    }
                    if let Some(e) = publish_error {
                        log::error!(
                            "[echo_server] RPC request_id={} reconnectable publish failed: {}",
                            request_id,
                            e
                        );
                    } else {
                        rpc_trace!(
                            "LiveKitParticipant: published response (reconnectable) request_id={}",
                            request_id
                        );
                    }
                }
                Err(e) => {
                    log::error!(
                        "[echo_server] RPC request_id={} response encode failed: {}",
                        request_id,
                        e
                    );
                }
            }
        }
        log::debug!("LiveKitParticipant: response drain task ended");
    });
}

#[cfg(test)]
mod connection_end_tests {
    use super::{SharedPublisher, CONNECTION_ENDED, RETRYING_LIMIT};
    use std::time::Duration;
    use tddy_limits::LimitRegistry;

    fn retrying(limits: &LimitRegistry) -> u64 {
        limits
            .readings()
            .into_iter()
            .find(|r| r.name == RETRYING_LIMIT)
            .map_or(0, |r| r.depth)
    }

    #[tokio::test(start_paused = true)]
    async fn a_publish_after_the_connection_ended_fails_at_once() {
        // Given a publisher whose connection has ended
        let publisher = SharedPublisher::new();
        publisher.end();
        let started = tokio::time::Instant::now();

        // When
        let published = publisher
            .publish_data(b"roster".to_vec(), "agents", &[])
            .await;

        // Then — not after thirty half-second retries
        assert_eq!(
            (published, started.elapsed() < Duration::from_secs(1)),
            (Err(CONNECTION_ENDED.to_string()), true)
        );
    }

    #[tokio::test(start_paused = true)]
    async fn ending_the_connection_releases_a_publish_that_was_waiting_on_a_retry() {
        // Given a publish waiting for a participant that will never come
        let publisher = SharedPublisher::new();
        let waiting = tokio::spawn({
            let publisher = publisher.clone();
            async move {
                publisher
                    .publish_data(b"roster".to_vec(), "agents", &[])
                    .await
            }
        });
        tokio::time::sleep(Duration::from_millis(600)).await;

        // When the connection ends
        publisher.end();
        let started = tokio::time::Instant::now();
        let published = waiting.await.expect("the publish task");

        // Then
        assert_eq!(
            (published, started.elapsed() < Duration::from_secs(1)),
            (Err(CONNECTION_ENDED.to_string()), true)
        );
    }

    #[tokio::test(start_paused = true)]
    async fn publishes_waiting_on_a_retry_read_on_the_retrying_limit() {
        // Given a publisher counting into its own registry
        let limits = LimitRegistry::new();
        let publisher = SharedPublisher::new().with_limits(&limits);

        // When one publish waits for a participant
        let _waiting = tokio::spawn({
            let publisher = publisher.clone();
            async move {
                publisher
                    .publish_data(b"roster".to_vec(), "agents", &[])
                    .await
            }
        });
        tokio::time::sleep(Duration::from_millis(600)).await;

        // Then
        assert_eq!(retrying(&limits), 1);
    }
}
