//! Following peers' prompt feeds for the operator (`#vault-prompt` 4/5).
//!
//! While an operator's store feed is open, the serving daemon follows `StreamHostPrompts` of
//! every eligible peer **with that operator's token** (forwarded, as today) and merges what it
//! hears into the feed under the peer's id. A heartbeat keeps a quiet forwarded feed alive past
//! the peer forward's idle timeout, and a feed that ends is followed again with backoff. A peer's
//! prompts that already expired when its feed ends are dropped instead of kept.
//!
//! Private to the operator prompt store: no test or crate names it.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use prost::Message;

use tddy_rpc::Status;
use tddy_service_interface::proto::host::{HostPromptEvent, StreamHostPromptsRequest};
use tddy_service_interface::proto::operator_prompts::{
    operator_prompt_update::Update, HostKeyStanding, OperatorPrompt, OperatorPromptResolution,
    OperatorPromptResolved, OperatorPromptUpdate,
};
use tokio::sync::mpsc::UnboundedSender;

/// How long a re-follow waits after a peer's feed ends, doubling to [`MAX_FOLLOW_BACKOFF`].
const FOLLOW_BACKOFF: Duration = Duration::from_secs(1);
/// The longest a re-follow waits. Past peer restarts the feed is followed again within this.
const MAX_FOLLOW_BACKOFF: Duration = Duration::from_secs(30);

/// A peer's prompt as its frames carry it: everything the store needs to show it, answer it, and
/// re-issue it after the operator releases its changed key.
#[derive(Clone, Debug)]
pub(crate) struct PeerPrompt {
    /// The key the peer published with the prompt, which the store encrypts an answer under.
    pub spki_der: Vec<u8>,
    /// The fingerprint the peer advertised with the prompt.
    pub fingerprint: String,
    pub kind: i32,
    pub subject: String,
    pub expires_at_unix_ms: i64,
    pub session_id: String,
    pub operation: i32,
}

/// The peers' prompts the store has heard, keyed `(peer daemon_instance_id, prompt_id)`. Written
/// by the follow tasks, read by the store's answer and decline paths.
pub(crate) type PeerPromptCache = Mutex<HashMap<(String, String), PeerPrompt>>;

/// A peer's changed key the operator released: that peer's outstanding prompts are answerable
/// again, and the feeds show them as such.
#[derive(Clone, Debug)]
pub(crate) struct PeerKeyRelease {
    pub peer: String,
    pub fingerprint: String,
}

/// Follow `peer`'s prompt feed for `subscriber` until `tx` goes away.
///
/// Frames merge into the store feed under the peer's id; resolutions resolve them out. Heartbeats
/// carry no prompt and change nothing — they only keep the forwarded stream alive. When the feed
/// ends, the prompts of it that already expired are dropped, and the feed is followed again.
/// Everything one peer follow holds: the feed to open, whose prompts it carries, and where
/// they merge.
pub(crate) struct PeerFollow {
    pub room: tddy_daemon_kernel_api::api::peer_forwarding::CommonRoom,
    pub service_name: &'static str,
    pub peer: String,
    pub operator_token: String,
    pub pins: std::sync::Arc<crate::host_key_pins::HostKeyPins>,
    pub cache: std::sync::Arc<PeerPromptCache>,
    pub releases: tokio::sync::broadcast::Receiver<PeerKeyRelease>,
    pub tx: UnboundedSender<Result<OperatorPromptUpdate, Status>>,
}

pub(crate) async fn follow_peer(
    PeerFollow {
        room,
        service_name,
        peer,
        operator_token,
        pins,
        cache,
        mut releases,
        tx,
    }: PeerFollow,
) {
    let mut backoff = FOLLOW_BACKOFF;
    loop {
        if tx.is_closed() {
            return;
        }
        match open_peer_feed(&room, service_name, &peer, &operator_token).await {
            Ok(rx) => {
                // A feed that opened resets the backoff: a flap costs one wait, not the maximum.
                backoff = FOLLOW_BACKOFF;
                relay_peer_feed(rx, &peer, &pins, &cache, &mut releases, &tx).await;
                drop_expired(&peer, &cache, &tx);
            }
            Err(status) => {
                log::debug!(
                    target: "tddy_daemon::peer_prompt_follow",
                    "cannot follow {peer}'s prompt feed yet: {status}"
                );
            }
        }
        if tx.is_closed() {
            return;
        }
        tokio::time::sleep(backoff).await;
        backoff = (backoff * 2).min(MAX_FOLLOW_BACKOFF);
    }
}

/// Open `peer's` prompt feed with the operator's token, the way a dashboard would.
async fn open_peer_feed(
    room: &tddy_daemon_kernel_api::api::peer_forwarding::CommonRoom,
    service_name: &'static str,
    peer: &str,
    operator_token: &str,
) -> Result<tokio::sync::mpsc::UnboundedReceiver<Result<HostPromptEvent, Status>>, Status> {
    // Empty `daemon_instance_id` is the protocol's spelling for "the daemon this call arrived
    // on": the prompt exists on the peer this feed is opened against.
    let body = StreamHostPromptsRequest {
        session_token: operator_token.to_string(),
        daemon_instance_id: String::new(),
    };
    room.forward_server_stream_to_peer(
        peer,
        service_name,
        "StreamHostPrompts",
        prost::Message::encode_to_vec(&body),
        |bytes| {
            HostPromptEvent::decode(bytes.as_slice())
                .map_err(|e| Status::internal(format!("decode prompt frame from peer: {e}")))
        },
    )
    .await
}

/// Relay one peer feed into the store feed until it ends or the subscriber goes away.
async fn relay_peer_feed(
    mut rx: tokio::sync::mpsc::UnboundedReceiver<Result<HostPromptEvent, Status>>,
    peer: &str,
    pins: &std::sync::Arc<crate::host_key_pins::HostKeyPins>,
    cache: &std::sync::Arc<PeerPromptCache>,
    releases: &mut tokio::sync::broadcast::Receiver<PeerKeyRelease>,
    tx: &UnboundedSender<Result<OperatorPromptUpdate, Status>>,
) {
    loop {
        tokio::select! {
            _ = tx.closed() => return,
            release = releases.recv() => match release {
                Ok(release) => {
                    if release.peer == peer {
                        reissue_released(peer, &release.fingerprint, pins, cache, tx);
                    }
                }
                // The store never closes this channel while a feed is open; a lag only means a
                // release was missed, and the re-sight on the next answer still releases it.
                Err(tokio::sync::broadcast::error::RecvError::Closed) => return,
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
            },
            frame = rx.recv() => match frame {
                Some(Ok(event)) => {
                    if !forward_frame(event, peer, pins, cache, tx) {
                        return;
                    }
                }
                // The feed ended — cut, or the peer went away — or a frame failed: either way
                // this feed carries nothing more, and the caller follows it again. A failed
                // frame is logged, so a peer sending garbage does not look like silence.
                Some(Err(status)) => {
                    log::debug!(
                        target: "tddy_daemon::peer_prompt_follow",
                        "{peer}'s prompt feed failed: {status}"
                    );
                    return;
                }
                None => return,
            },
        }
    }
}

/// Merge one peer frame into the store feed, reporting whether it is still worth pumping.
fn forward_frame(
    event: HostPromptEvent,
    peer: &str,
    pins: &std::sync::Arc<crate::host_key_pins::HostKeyPins>,
    cache: &std::sync::Arc<PeerPromptCache>,
    tx: &UnboundedSender<Result<OperatorPromptUpdate, Status>>,
) -> bool {
    // A keepalive carries no prompt: it only kept this feed alive.
    if event.heartbeat {
        return true;
    }
    if event.resolution != 0 {
        cache
            .lock()
            .expect("peer prompt cache is not poisoned")
            .remove(&(peer.to_string(), event.prompt_id.clone()));
        return tx
            .send(Ok(OperatorPromptUpdate {
                update: Some(Update::Resolved(OperatorPromptResolved {
                    prompt_id: event.prompt_id,
                    daemon_instance_id: peer.to_string(),
                    resolution: event.resolution,
                })),
            }))
            .is_ok();
    }
    if event.prompt_id.is_empty() {
        return true;
    }
    let seen = {
        let cached = cache.lock().expect("peer prompt cache is not poisoned");
        cached
            .get(&(peer.to_string(), event.prompt_id.clone()))
            .map(|known| (known.fingerprint.clone(), known.spki_der.clone()))
    };
    match seen {
        // Re-primed after a re-follow: already shown, unless the key rotated mid-flight.
        Some((fingerprint, _)) if fingerprint == event.host_public_key_fingerprint => true,
        _ => {
            let standing = pins.sight(
                peer,
                &event.host_public_key,
                &event.host_public_key_fingerprint,
            );
            cache
                .lock()
                .expect("peer prompt cache is not poisoned")
                .insert(
                    (peer.to_string(), event.prompt_id.clone()),
                    PeerPrompt {
                        spki_der: event.host_public_key.clone(),
                        fingerprint: event.host_public_key_fingerprint.clone(),
                        kind: event.kind,
                        subject: event.subject.clone(),
                        expires_at_unix_ms: event.expires_at_unix_ms,
                        session_id: event.session_id.clone(),
                        operation: event.operation,
                    },
                );
            tx.send(Ok(OperatorPromptUpdate {
                update: Some(Update::Issued(as_shown(&event, peer, standing))),
            }))
            .is_ok()
        }
    }
}

/// A peer's prompt as the store shows it: under the peer's id, with the key it will be encrypted
/// under and how that key stands against the pinned one. This daemon's own prompts carry neither.
fn as_shown(event: &HostPromptEvent, peer: &str, standing: HostKeyStanding) -> OperatorPrompt {
    OperatorPrompt {
        prompt_id: event.prompt_id.clone(),
        daemon_instance_id: peer.to_string(),
        kind: event.kind,
        subject: event.subject.clone(),
        expires_at_unix_ms: event.expires_at_unix_ms,
        session_id: event.session_id.clone(),
        operation: event.operation,
        host_key_fingerprint: event.host_public_key_fingerprint.clone(),
        standing: standing as i32,
    }
}

/// After the operator released `peer's` changed key, show that peer's outstanding prompts under it
/// again — now matching — so the dialog learns they may be answered.
fn reissue_released(
    peer: &str,
    fingerprint: &str,
    pins: &std::sync::Arc<crate::host_key_pins::HostKeyPins>,
    cache: &std::sync::Arc<PeerPromptCache>,
    tx: &UnboundedSender<Result<OperatorPromptUpdate, Status>>,
) {
    let outstanding: Vec<(String, PeerPrompt)> = cache
        .lock()
        .expect("peer prompt cache is not poisoned")
        .iter()
        .filter(|((id, _), prompt)| id == peer && prompt.fingerprint == fingerprint)
        .map(|((_, prompt_id), prompt)| (prompt_id.clone(), prompt.clone()))
        .collect();
    for (prompt_id, prompt) in outstanding {
        // Re-sighted rather than stamped: the pin is what releases answering, and the feed shows
        // what the pin says.
        let standing = pins.sight(peer, &prompt.spki_der, &prompt.fingerprint);
        let event = HostPromptEvent {
            prompt_id,
            kind: prompt.kind,
            subject: prompt.subject,
            expires_at_unix_ms: prompt.expires_at_unix_ms,
            session_id: prompt.session_id,
            operation: prompt.operation,
            host_public_key_fingerprint: prompt.fingerprint,
            ..Default::default()
        };
        if tx
            .send(Ok(OperatorPromptUpdate {
                update: Some(Update::Issued(as_shown(&event, peer, standing))),
            }))
            .is_err()
        {
            return;
        }
    }
}

/// A peer's feed ended: resolve out the prompts of it that already expired. The live ones stay
/// tracked — the re-followed feed primes them again — so the operator never loses a question to a
/// flap.
fn drop_expired(
    peer: &str,
    cache: &std::sync::Arc<PeerPromptCache>,
    tx: &UnboundedSender<Result<OperatorPromptUpdate, Status>>,
) {
    let now = crate::host_registry::now_unix_ms();
    let expired: Vec<String> = {
        let mut cached = cache.lock().expect("peer prompt cache is not poisoned");
        let expired: Vec<String> = cached
            .iter()
            .filter(|((id, _), prompt)| id == peer && prompt.expires_at_unix_ms <= now)
            .map(|((_, prompt_id), _)| prompt_id.clone())
            .collect();
        for prompt_id in &expired {
            cached.remove(&(peer.to_string(), prompt_id.clone()));
        }
        expired
    };
    for prompt_id in expired {
        if tx
            .send(Ok(OperatorPromptUpdate {
                update: Some(Update::Resolved(OperatorPromptResolved {
                    prompt_id,
                    daemon_instance_id: peer.to_string(),
                    resolution: OperatorPromptResolution::Expired as i32,
                })),
            }))
            .is_err()
        {
            return;
        }
    }
}
