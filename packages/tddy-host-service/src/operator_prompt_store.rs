//! The operator's prompt store (`#vault-prompt` 2/5): the questions waiting on an operator, served
//! by the daemon that serves their UI — over its `/rpc` and Tddy Desktop's in-process bridge.
//!
//! **Session-bound.** Every call names the operator's own sign-in ([`HostServiceImpl`]'s
//! `operator_only`, which refuses an agent's or a relay's token); the feed carries only that
//! operator's prompts; and nothing an answer carries outlives the call — the plaintext goes straight
//! down the prompt's single-use channel to the waiting operation ([`PromptReply::Plaintext`]).
//!
//! **Local answers only.** An answer is plaintext, so it is taken only from this machine
//! ([`tddy_rpc::require_this_machine`], `#vault-prompt` 1/5). A refused answer does not consume the
//! prompt.
//!
//! **This daemon's prompts.** A prompt of another daemon is refused here ("not this daemon's
//! prompt") until `#vault-prompt` 4/5 relays peers' prompts through the store.
//!
//! [`PromptReply::Plaintext`]: crate::host_prompts::PromptReply::Plaintext

use std::sync::Arc;

use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::host::{
    AnswerHostPromptRequest, AnswerHostPromptResponse, HostPromptOperation,
};
use tddy_service_interface::proto::operator_prompts::{
    operator_prompt_update::Update, AnswerOperatorPromptRequest, AnswerOperatorPromptResponse,
    ConfirmPeerHostKeyRequest, ConfirmPeerHostKeyResponse, DeclineOperatorPromptRequest,
    DeclineOperatorPromptResponse, HostKeyStanding, OperatorPrompt, OperatorPromptResolution,
    OperatorPromptResolved, OperatorPromptService, OperatorPromptUpdate,
    StreamOperatorPromptsRequest,
};
use tokio::sync::{broadcast::error::RecvError, mpsc::UnboundedSender};

use crate::host_prompts::{HostPromptRegistry, PendingPrompt, PromptEvent, PromptResolution};
use crate::service::HostServiceImpl;

/// What a plaintext answer is called in a refusal from a caller elsewhere.
pub const AN_OPERATOR_PROMPT_ANSWER: &str = "a prompt's answer";

/// The operator's prompts, as `StreamOperatorPrompts` carries them: primed with the outstanding
/// ones, then each issued and each resolved, until the subscriber goes away.
pub type OperatorPromptStream =
    tokio_stream::wrappers::UnboundedReceiverStream<Result<OperatorPromptUpdate, Status>>;

#[async_trait::async_trait]
impl OperatorPromptService for HostServiceImpl {
    type StreamOperatorPromptsStream = OperatorPromptStream;

    async fn stream_operator_prompts(
        &self,
        request: Request<StreamOperatorPromptsRequest>,
    ) -> Result<Response<Self::StreamOperatorPromptsStream>, Status> {
        self.record_rpc_activity();
        let req = request.into_inner();

        // Kept, not discarded: this is the identity the feed is filtered by, the way
        // `StreamHostPrompts` filters by its own subscriber.
        let subscriber = self.operator_only(&req.session_token)?;

        let (tx, rx) =
            tokio::sync::mpsc::unbounded_channel::<Result<OperatorPromptUpdate, Status>>();
        let prompts = self.host_prompts();
        let daemon_instance_id = self.local_instance_id();
        // Subscribed here rather than in the pump task, so a prompt issued the moment the feed
        // opens is buffered for the task instead of dropped before it runs.
        let events = prompts.events();

        let pump_tx = tx.clone();
        tokio::spawn(async move {
            pump_operator_prompts(prompts, daemon_instance_id, subscriber, events, pump_tx).await;
        });
        // Peers' prompts come to the operator's own daemon too: while this feed is open, every
        // eligible peer's prompt feed is followed with the operator's token and merged into it
        // under the peer's id (`#vault-prompt` 4/5).
        self.spawn_peer_follows(&req.session_token, tx);

        Ok(Response::new(OperatorPromptStream::new(rx)))
    }

    async fn answer_operator_prompt(
        &self,
        request: Request<AnswerOperatorPromptRequest>,
    ) -> Result<Response<AnswerOperatorPromptResponse>, Status> {
        self.record_rpc_activity();
        let metadata = request.metadata().clone();
        let req = request.into_inner();

        // Routed before the caller is authenticated — the order `AnswerHostPrompt` routes in, for
        // the same reason: a prompt of another daemon is answered by forwarding it there, under
        // the key pinned for that peer (`#vault-prompt` 4/5).
        if req.daemon_instance_id != self.local_instance_id() {
            return self.answer_peer_prompt(&metadata, req).await;
        }

        // Refused the way an unknown prompt is when the caller is not the operator — the same
        // refusal the browser already handles — and left unspent for the operator it belongs to.
        let answered_by = match self.operator_only(&req.session_token) {
            Ok(operator) => operator,
            Err(status) if status.code() == tddy_rpc::Code::PermissionDenied => {
                return Ok(Response::new(AnswerOperatorPromptResponse {
                    accepted: false,
                    rejection_reason: crate::host_messages::rejection_reason(
                        &crate::host_prompts::AnswerRejection::UnknownPrompt,
                    ),
                }));
            }
            Err(status) => return Err(status),
        };

        // The answer is plaintext, so it is taken only from this machine. A refusal here does not
        // touch the prompt: it stays answerable for a caller that is local.
        tddy_rpc::require_this_machine(&metadata, AN_OPERATOR_PROMPT_ANSWER)?;

        // A refusal is a `false` on the response, not a `Status` error — the same contract
        // `AnswerHostPrompt` keeps: an expired or replayed prompt is an ordinary outcome of an
        // operator taking their time, and the browser has to tell the operator which of the three
        // it was. Nothing about the answer is logged here at any level, deliberately.
        let answered = self.host_prompts().answer_plaintext(
            &req.prompt_id,
            &answered_by,
            tddy_ssh_key_api::api::Passphrase::from_plaintext(req.answer),
            crate::host_registry::now_unix_ms(),
        );
        Ok(Response::new(match answered {
            Ok(()) => AnswerOperatorPromptResponse {
                accepted: true,
                rejection_reason: String::new(),
            },
            Err(rejection) => AnswerOperatorPromptResponse {
                accepted: false,
                rejection_reason: crate::host_messages::rejection_reason(&rejection),
            },
        }))
    }

    async fn decline_operator_prompt(
        &self,
        request: Request<DeclineOperatorPromptRequest>,
    ) -> Result<Response<DeclineOperatorPromptResponse>, Status> {
        self.record_rpc_activity();
        let metadata = request.metadata().clone();
        let req = request.into_inner();

        // A decline is forwarded too, so a peer's waiting operation stops at once
        // (`#vault-prompt` 4/5). It spends nothing and reveals nothing, so it is not held to the
        // key's standing the way an answer is.
        if req.daemon_instance_id != self.local_instance_id() {
            return self.decline_peer_prompt(&metadata, req).await;
        }

        // An agent's decline is refused without spending the prompt, the way its answer is — and
        // an unresolvable token is still an authentication failure, as everywhere else.
        let declined_by = match self.operator_only(&req.session_token) {
            Ok(operator) => operator,
            Err(status) if status.code() == tddy_rpc::Code::PermissionDenied => {
                return Ok(Response::new(DeclineOperatorPromptResponse {
                    accepted: false,
                }));
            }
            Err(status) => return Err(status),
        };

        tddy_rpc::require_this_machine(&metadata, AN_OPERATOR_PROMPT_ANSWER)?;

        // Unknown, expired or already answered declines as `false`: there is nothing to stop
        // waiting on, and a reason the browser could act on no differently than a prompt that
        // simply is not there.
        let declined = self.host_prompts().decline(
            &req.prompt_id,
            &declined_by,
            crate::host_registry::now_unix_ms(),
        );
        Ok(Response::new(DeclineOperatorPromptResponse {
            accepted: declined.is_ok(),
        }))
    }

    async fn confirm_peer_host_key(
        &self,
        request: Request<ConfirmPeerHostKeyRequest>,
    ) -> Result<Response<ConfirmPeerHostKeyResponse>, Status> {
        self.record_rpc_activity();
        let metadata = request.metadata().clone();
        let req = request.into_inner();

        // The operator's own release, and nobody else's: an agent's confirmation is refused the
        // way its answer is, and an unresolvable token is still an authentication failure. Kept
        // a `Status` error rather than an `accepted: false`: a confirmation names no prompt, so
        // there is no unknown-prompt refusal to ride, and a confused deputy must not read a
        // refusal as a state of a key.
        self.operator_only(&req.session_token)?;

        // A key is released only from this machine, like an answer: the dialog that shows the new
        // fingerprint runs where the operator typed, not on the LAN.
        tddy_rpc::require_this_machine(&metadata, AN_OPERATOR_PROMPT_ANSWER)?;

        let peer = req.daemon_instance_id.clone();
        match self
            .host_key_pins()
            .confirm_change(&peer, &req.fingerprint, req.step)
        {
            Ok(true) => {
                // Released: the follow tasks show that peer's outstanding prompts again, now
                // matching, so the dialog learns they may be answered.
                let _ = self.peer_key_release_sender().send(
                    crate::peer_prompt_follow::PeerKeyRelease {
                        peer,
                        fingerprint: req.fingerprint,
                    },
                );
                Ok(Response::new(ConfirmPeerHostKeyResponse {
                    released: true,
                    rejection_reason: String::new(),
                }))
            }
            Ok(false) => Ok(Response::new(ConfirmPeerHostKeyResponse {
                released: false,
                rejection_reason: String::new(),
            })),
            Err(crate::host_key_pins::PinRefusal::NoChangeWaiting) => {
                Ok(Response::new(ConfirmPeerHostKeyResponse {
                    released: false,
                    rejection_reason:
                        "no key change is waiting for that peer under that fingerprint".to_string(),
                }))
            }
            Err(crate::host_key_pins::PinRefusal::OutOfOrder) => {
                Ok(Response::new(ConfirmPeerHostKeyResponse {
                    released: false,
                    rejection_reason: "confirm the new key once before confirming it again"
                        .to_string(),
                }))
            }
            Err(crate::host_key_pins::PinRefusal::Unwritable(reason)) => Err(Status::internal(
                format!("the peer key pins could not be kept: {reason}"),
            )),
        }
    }
}

impl HostServiceImpl {
    /// While an operator's store feed is open, follow every eligible peer's prompt feed with that
    /// operator's token and merge it into the feed under the peer's id (`#vault-prompt` 4/5).
    fn spawn_peer_follows(
        &self,
        operator_token: &str,
        tx: UnboundedSender<Result<OperatorPromptUpdate, Status>>,
    ) {
        let Some(room) = self.common_room() else {
            // A daemon with no peers has no feeds to follow: the store carries its own prompts.
            log::debug!(
                target: "tddy_daemon::operator_prompt_store",
                "no common room: no peer prompt feeds to follow"
            );
            return;
        };
        let local = self.local_instance_id();
        for peer in self
            .eligible_instance_ids()
            .into_iter()
            .filter(|id| *id != local)
        {
            let room = room.clone();
            // The operator's own token, forwarded as today: the peer resolves it to the same
            // login this feed was opened for and filters by it, so another operator's prompts
            // never reach this subscription.
            let token = operator_token.to_string();
            let pins = self.host_key_pins();
            let cache = self.peer_prompt_cache();
            let releases = self.peer_key_release_sender().subscribe();
            let tx = tx.clone();
            tokio::spawn(async move {
                crate::peer_prompt_follow::follow_peer(crate::peer_prompt_follow::PeerFollow {
                    room,
                    service_name: crate::service::SERVICE_NAME,
                    peer,
                    operator_token: token,
                    pins,
                    cache,
                    releases,
                    tx,
                })
                .await;
            });
        }
    }

    /// Answer a peer's prompt: check the published key against the pinned one, encrypt the
    /// plaintext answer under it, and forward only the ciphertext.
    async fn answer_peer_prompt(
        &self,
        metadata: &tddy_rpc::RequestMetadata,
        req: AnswerOperatorPromptRequest,
    ) -> Result<Response<AnswerOperatorPromptResponse>, Status> {
        // Refused the way an unknown prompt is when the caller is not the operator — the same
        // refusal the browser already handles.
        match self.operator_only(&req.session_token) {
            Ok(_) => {}
            Err(status) if status.code() == tddy_rpc::Code::PermissionDenied => {
                return Ok(Response::new(AnswerOperatorPromptResponse {
                    accepted: false,
                    rejection_reason: crate::host_messages::rejection_reason(
                        &crate::host_prompts::AnswerRejection::UnknownPrompt,
                    ),
                }));
            }
            Err(status) => return Err(status),
        }

        // The answer is plaintext, so it is taken only from this machine.
        tddy_rpc::require_this_machine(metadata, AN_OPERATOR_PROMPT_ANSWER)?;

        // Only a prompt the follows heard — with the key it was published under — can be
        // answered: anything else is refused exactly as an unknown prompt is.
        let peer = req.daemon_instance_id.clone();
        let known = self
            .peer_prompt_cache()
            .lock()
            .expect("peer prompt cache is not poisoned")
            .get(&(peer.clone(), req.prompt_id.clone()))
            .cloned();
        let Some(known) = known else {
            return Ok(Response::new(AnswerOperatorPromptResponse {
                accepted: false,
                rejection_reason: crate::host_messages::rejection_reason(
                    &crate::host_prompts::AnswerRejection::UnknownPrompt,
                ),
            }));
        };

        // The standing is what releases the answer. Nothing about the answer is logged here at
        // any level, deliberately.
        match self
            .host_key_pins()
            .sight(&peer, &known.spki_der, &known.fingerprint)
        {
            HostKeyStanding::FirstSight | HostKeyStanding::Matches => {}
            HostKeyStanding::Changed => {
                return Ok(Response::new(AnswerOperatorPromptResponse {
                    accepted: false,
                    rejection_reason: "that peer's prompt key changed: confirm the new key twice \
                        before answering"
                        .to_string(),
                }));
            }
            HostKeyStanding::Mismatched | HostKeyStanding::Unspecified => {
                return Ok(Response::new(AnswerOperatorPromptResponse {
                    accepted: false,
                    rejection_reason: "that prompt's advertised fingerprint is not its key's own: \
                        it cannot be answered"
                        .to_string(),
                }));
            }
        }

        let encrypted =
            match crate::answer_encryption::encrypt_for_host(&known.spki_der, &req.answer) {
                Ok(encrypted) => encrypted,
                Err(crate::answer_encryption::AnswerEncryptionError::NotAPublicKey(reason)) => {
                    return Ok(Response::new(AnswerOperatorPromptResponse {
                        accepted: false,
                        rejection_reason: format!(
                            "that peer published a key answers cannot be encrypted under: {reason}"
                        ),
                    }));
                }
                Err(crate::answer_encryption::AnswerEncryptionError::TooLong) => {
                    return Ok(Response::new(AnswerOperatorPromptResponse {
                        accepted: false,
                        rejection_reason: "that answer does not fit under that peer's prompt key"
                            .to_string(),
                    }));
                }
            };

        // Forwarded with the operator's token, as the follows are: the peer answers to its
        // operator alone, and this token names them. Never plaintext past this point.
        let forwarded: AnswerHostPromptResponse = match self
            .rpc_served_by_peer(
                "AnswerHostPrompt",
                &peer,
                &AnswerHostPromptRequest {
                    session_token: req.session_token,
                    daemon_instance_id: peer.clone(),
                    prompt_id: req.prompt_id,
                    encrypted_answer: encrypted,
                    decline: false,
                },
            )
            .await?
        {
            Some(forwarded) => forwarded,
            // The peer went away between the follow and the answer: refused as a prompt that is
            // not there, the way the local path refuses an unknown prompt.
            None => {
                return Ok(Response::new(AnswerOperatorPromptResponse {
                    accepted: false,
                    rejection_reason: crate::host_messages::rejection_reason(
                        &crate::host_prompts::AnswerRejection::UnknownPrompt,
                    ),
                }));
            }
        };
        Ok(Response::new(AnswerOperatorPromptResponse {
            accepted: forwarded.accepted,
            rejection_reason: forwarded.rejection_reason,
        }))
    }

    /// Turn a peer's prompt down: the waiting operation stops at once, by a forwarded decline
    /// that carries no answer (`#vault-prompt` 4/5).
    async fn decline_peer_prompt(
        &self,
        metadata: &tddy_rpc::RequestMetadata,
        req: DeclineOperatorPromptRequest,
    ) -> Result<Response<DeclineOperatorPromptResponse>, Status> {
        // An agent's decline is refused without spending the prompt, the way its answer is — and
        // an unresolvable token is still an authentication failure, as everywhere else.
        match self.operator_only(&req.session_token) {
            Ok(_) => {}
            Err(status) if status.code() == tddy_rpc::Code::PermissionDenied => {
                return Ok(Response::new(DeclineOperatorPromptResponse {
                    accepted: false,
                }));
            }
            Err(status) => return Err(status),
        }

        tddy_rpc::require_this_machine(metadata, AN_OPERATOR_PROMPT_ANSWER)?;

        // Only a prompt the follows heard can be declined: anything else reads as one that is
        // not there, the way the local path reads an unknown prompt.
        let peer = req.daemon_instance_id.clone();
        if !self
            .peer_prompt_cache()
            .lock()
            .expect("peer prompt cache is not poisoned")
            .contains_key(&(peer.clone(), req.prompt_id.clone()))
        {
            return Ok(Response::new(DeclineOperatorPromptResponse {
                accepted: false,
            }));
        }

        let forwarded: AnswerHostPromptResponse = match self
            .rpc_served_by_peer(
                "AnswerHostPrompt",
                &peer,
                &AnswerHostPromptRequest {
                    session_token: req.session_token,
                    daemon_instance_id: peer.clone(),
                    prompt_id: req.prompt_id,
                    encrypted_answer: Vec::new(),
                    decline: true,
                },
            )
            .await?
        {
            Some(forwarded) => forwarded,
            // The peer went away between the follow and the decline: a prompt that is not there
            // declines as unaccepted, the way the local path reads an unknown prompt.
            None => {
                return Ok(Response::new(DeclineOperatorPromptResponse {
                    accepted: false,
                }));
            }
        };
        Ok(Response::new(DeclineOperatorPromptResponse {
            accepted: forwarded.accepted,
        }))
    }
}

/// Forward `subscriber`'s prompts to them until they go away.
///
/// Sends whatever is already outstanding first, then follows the registry's event feed — issued
/// and resolved alike, so a dialog showing a prompt closes when the prompt stops being answerable.
/// Prompts raised for any other operator never reach this subscription.
async fn pump_operator_prompts(
    prompts: Arc<dyn HostPromptRegistry>,
    daemon_instance_id: String,
    subscriber: String,
    mut events: tokio::sync::broadcast::Receiver<PromptEvent>,
    tx: UnboundedSender<Result<OperatorPromptUpdate, Status>>,
) {
    // The outstanding ones are read after the subscription above, so a prompt issued between the
    // two is delivered by the feed rather than falling into the gap. One issued exactly there
    // would arrive twice — once primed, once followed — and a consumer counting prompts would
    // read the repeat as a second prompt, so the pump sends each prompt id once.
    let mut sent = std::collections::HashSet::new();
    for prompt in prompts.pending(&subscriber, crate::host_registry::now_unix_ms()) {
        sent.insert(prompt.prompt_id.clone());
        if tx
            .send(Ok(OperatorPromptUpdate {
                update: Some(Update::Issued(as_shown(&prompt, &daemon_instance_id))),
            }))
            .is_err()
        {
            return;
        }
    }

    loop {
        let event = tokio::select! {
            // An idle store sends nothing, so the send that would report a departed subscriber is
            // never reached. Without this arm the pump outlives its stream for the life of the
            // daemon — see `host_prompt_stream.rs`.
            _ = tx.closed() => return,
            event = events.recv() => match event {
                Ok(event) => event,
                // The registry outlives every subscription in practice; if it ever does not, this
                // store can raise no further prompt and the subscription has nothing left to carry.
                Err(RecvError::Closed) => return,
                // The buffer is sized for far more than the one-at-a-time prompts an operator
                // raises, so this means something went badly wrong upstream.
                Err(RecvError::Lagged(missed)) => {
                    log::warn!(
                        target: "tddy_daemon::operator_prompt_store",
                        "an operator prompt subscriber fell {missed} events behind; those prompts \
                         will not reach it and will expire unanswered"
                    );
                    continue;
                }
            },
        };
        // Everything the registry publishes arrives here, including other operators' prompts; this
        // subscription carries only its own — resolutions included, so one operator never learns
        // another's prompt stopped being answerable.
        let (issued, resolved) = match event {
            PromptEvent::Issued(prompt) if prompt.issued_for == subscriber => (Some(prompt), None),
            PromptEvent::Resolved {
                prompt_id,
                issued_for,
                how,
            } if issued_for == subscriber => (None, Some((prompt_id, how))),
            _ => continue,
        };
        let update = if let Some(prompt) = issued {
            // Already primed above: the repeat the prime/follow gap would otherwise deliver.
            if !sent.insert(prompt.prompt_id.clone()) {
                continue;
            }
            OperatorPromptUpdate {
                update: Some(Update::Issued(as_shown(&prompt, &daemon_instance_id))),
            }
        } else if let Some((prompt_id, how)) = resolved {
            OperatorPromptUpdate {
                update: Some(Update::Resolved(OperatorPromptResolved {
                    prompt_id,
                    daemon_instance_id: daemon_instance_id.clone(),
                    resolution: wire_resolution(how) as i32,
                })),
            }
        } else {
            continue;
        };
        if tx.send(Ok(update)).is_err() {
            return;
        }
    }
}

/// `prompt` as the store shows it. Carries no key material: the answer travels in plaintext over
/// the local link, so there is nothing to encrypt it under. This daemon's own prompts carry no
/// fingerprint and no standing — nothing is encrypted, nothing is pinned.
fn as_shown(prompt: &PendingPrompt, daemon_instance_id: &str) -> OperatorPrompt {
    OperatorPrompt {
        prompt_id: prompt.prompt_id.clone(),
        daemon_instance_id: daemon_instance_id.to_string(),
        kind: crate::host_prompt_stream::wire_kind(prompt.kind) as i32,
        subject: prompt.subject.clone(),
        expires_at_unix_ms: prompt.expires_at_unix_ms,
        session_id: prompt
            .context
            .as_ref()
            .and_then(|context| context.session_id.clone())
            .unwrap_or_default(),
        operation: prompt
            .context
            .as_ref()
            .map(|context| crate::host_prompt_stream::wire_operation(context.operation))
            .unwrap_or(HostPromptOperation::Unspecified) as i32,
        host_key_fingerprint: String::new(),
        standing: HostKeyStanding::Unspecified as i32,
    }
}

fn wire_resolution(how: PromptResolution) -> OperatorPromptResolution {
    match how {
        PromptResolution::Answered => OperatorPromptResolution::Answered,
        PromptResolution::Expired => OperatorPromptResolution::Expired,
        PromptResolution::Cancelled => OperatorPromptResolution::Cancelled,
        PromptResolution::Declined => OperatorPromptResolution::Declined,
    }
}
