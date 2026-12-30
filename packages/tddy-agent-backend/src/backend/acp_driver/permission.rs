//! The permission requests an ACP agent asks the driver, and the handler that answers them:
//! in the crate's interface (`tddy_agent_backend_api::api::acp`), re-exported here at their
//! old paths.

pub use tddy_agent_backend_api::api::acp::{
    AllowOnce, PermissionDecision, PermissionHandler, PermissionOptionView, PermissionRequest,
    ALLOW_ONCE_KIND,
};
