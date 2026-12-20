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
use tddy_service::proto::host::HostPromptOperation;
use tddy_service::proto::operator_prompts::{
    operator_prompt_update::Update, AnswerOperatorPromptRequest, AnswerOperatorPromptResponse,
    ConfirmPeerHostKeyRequest, ConfirmPeerHostKeyResponse, DeclineOperatorPromptRequest,
    DeclineOperatorPromptResponse, OperatorPrompt, OperatorPromptResolution, OperatorPromptResolved,
    OperatorPromptService, OperatorPromptUpdate, StreamOperatorPromptsRequest,
}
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

        tokio::spawn(async move {
            pump_operator_prompts(prompts, daemon_instance_id, subscriber, events, tx).await;
        });

        Ok(Response::new(OperatorPromptStream::new(rx)))
    }

    async fn answer_operator_prompt(
        &self,
        request: Request<AnswerOperatorPromptRequest>,
    ) -> Result<Response<AnswerOperatorPromptResponse>, Status> {
        self.record_rpc_activity();
        let metadata = request.metadata().clone();
        let req = request.into_inner();

        // This daemon's prompts only, and before the caller is authenticated — the order
        // `AnswerHostPrompt` routes in, for the same reason: a prompt of another daemon belongs to
        // nothing answered here.
        if req.daemon_instance_id != self.local_instance_id() {
            return Err(Status::unimplemented("not this daemon's prompt"));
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
            tddy_ssh_key::Passphrase::from_plaintext(req.answer),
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

        if req.daemon_instance_id != self.local_instance_id() {
            return Err(Status::unimplemented("not this daemon's prompt"));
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
        let _ = request;
        todo!("TODO(peer-prompt-relay): local-only two-step release of a peer's changed key")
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
/// the local link, so there is nothing to encrypt it under.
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
