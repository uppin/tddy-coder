//! Where a coding agent's permission requests wait, and which caller may answer them.

use std::sync::Arc;

use tddy_agent_backend_api::api::acp::{PermissionDecision, PermissionRequest};

/// A request parked until it is answered: the id it is named by, and where its answer arrives.
pub struct ParkedRequest {
    pub request_id: String,
    pub decided: tokio::sync::oneshot::Receiver<PermissionDecision>,
}

/// Where a conversation's permission requests wait for an answer.
pub trait PermissionParking: Send + Sync {
    /// Park `request` behind the requests already waiting.
    fn park(&self, request: PermissionRequest) -> ParkedRequest;

    /// Answer the one parked request named `request_id` as cancelled. Returns whether it was parked.
    fn cancel_request(&self, request_id: &str) -> bool;

    /// Answer every parked request as cancelled.
    fn cancel_pending(&self);
}

/// Which headless conversation an approval is for, and which caller may ask for it.
#[async_trait::async_trait]
pub trait ApprovalRouting: Send + Sync {
    /// Bind `conversation_id` to `session_id`, and to the credential `session_token` its agent was
    /// minted with, so only a caller presenting both may answer for it.
    fn register_launch(&self, conversation_id: &str, session_id: &str, session_token: &str);

    /// Route approvals for `conversation_id` to `permissions`, the handle its open session parks
    /// its agent's permission requests on.
    fn register_permissions(&self, conversation_id: &str, permissions: Arc<dyn PermissionParking>);

    /// Forget `conversation_id`, so a later approval for it is refused. A request still parked on it
    /// is cancelled.
    fn remove(&self, conversation_id: &str);

    /// Ask permission for `tool_name` with `input` on behalf of the caller presenting `session_id`
    /// and `session_token`. `Err` means the approval was refused before anything parked; `Ok(true)`
    /// is an allow; `Ok(false)` is a rejection, a cancellation or a timeout.
    async fn request(
        &self,
        conversation_id: &str,
        session_id: &str,
        session_token: &str,
        tool_name: &str,
        input: &serde_json::Value,
    ) -> Result<bool, String>;
}
