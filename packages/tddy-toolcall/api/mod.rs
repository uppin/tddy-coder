//! What a caller of the tool-call relay names without running it.

pub mod conversation_wire;
pub mod handlers;
pub mod host_session;
pub mod lsp;
pub mod request;
pub mod restructure;
pub mod ssh_key;
pub mod submit;
pub mod transition;

pub use conversation_wire::{
    ConversationStartRequestWire, SpawnConversationRequestWire, StartConversationRequestWire,
};
pub use handlers::{ConversationSpawnHandler, GithubCredentialHandler};
pub use host_session::{
    CONVERSATION_START_CANCEL_METHOD, CONVERSATION_START_STATUS_METHOD, GITHUB_TOKEN_METHOD,
    HOST_SESSION_SERVICE, SPAWN_CONVERSATION_METHOD, SSH_KEY_METHOD, START_CONVERSATION_METHOD,
};
pub use lsp::{lsp_executor, register_lsp_executor, LspExecutor, LspQuery};
pub use request::{RedactedToken, ToolCallRequest, ToolCallResponse};
pub use restructure::{register_restructure_executor, restructure_executor, RestructureExecutor};
pub use ssh_key::{SshKeyHandler, SshKeyRequest, SshKeyResponse};
pub use submit::{store_submit_result, take_submit_result_for_goal, SubmitResultChannel};
pub use transition::{
    clear_transition_handler, register_transition_handler, transition_handler, TransitionHandler,
    TransitionRelayOutcome,
};
