//! What a caller of the tool-call relay names without running it.

pub mod request;
pub mod ssh_key;
pub mod submit;
pub mod transition;

pub use request::{RedactedToken, ToolCallRequest, ToolCallResponse};
pub use ssh_key::{SshKeyHandler, SshKeyRequest, SshKeyResponse};
pub use submit::{store_submit_result, take_submit_result_for_goal, SubmitResultChannel};
pub use transition::{
    clear_transition_handler, register_transition_handler, transition_handler, TransitionHandler,
    TransitionRelayOutcome,
};
