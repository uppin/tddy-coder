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

use tddy_rpc::{Request, Response, Status};
use tddy_service::proto::operator_prompts::{
    AnswerOperatorPromptRequest, AnswerOperatorPromptResponse, DeclineOperatorPromptRequest,
    DeclineOperatorPromptResponse, OperatorPromptService, OperatorPromptUpdate,
    StreamOperatorPromptsRequest,
};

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
        let _ = request;
        todo!("TODO(operator-prompt-store): prime with pending prompts, then follow issued + resolved")
    }

    async fn answer_operator_prompt(
        &self,
        request: Request<AnswerOperatorPromptRequest>,
    ) -> Result<Response<AnswerOperatorPromptResponse>, Status> {
        let _ = request;
        todo!("TODO(operator-prompt-store): local-only plaintext answer for the operator's prompt")
    }

    async fn decline_operator_prompt(
        &self,
        request: Request<DeclineOperatorPromptRequest>,
    ) -> Result<Response<DeclineOperatorPromptResponse>, Status> {
        let _ = request;
        todo!("TODO(operator-prompt-store): decline the operator's prompt")
    }
}
