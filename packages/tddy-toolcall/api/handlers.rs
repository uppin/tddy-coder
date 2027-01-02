//! The per-session capabilities a tool-call listener is bound with.

use async_trait::async_trait;

/// Per-session capability to spawn a brand-new interactive conversation on a fresh worktree.
///
/// It takes a free-form `prompt` (plus an optional `branch` and `base_ref`) and materializes a new
/// coding session tagged with the calling session as its orchestrator. Bound per instance on a
/// managed session's listener (e.g. grill-me). `spawn_conversation` returns the new child session
/// id, or an error message surfaced verbatim to the agent.
#[async_trait]
pub trait ConversationSpawnHandler: Send + Sync {
    async fn spawn_conversation(
        &self,
        prompt: &str,
        branch: Option<&str>,
        base_ref: Option<&str>,
    ) -> Result<String, String>;

    /// Start a session of any type, on any eligible host, from `StartSession`'s own arguments
    /// (`args_json`, the `tddy_tool_engine_api::api::start_session_args::StartSessionArgs` shape), linked to
    /// the calling session as its orchestrator. Returns the start's handle as JSON
    /// (`{start_id, task_id, daemon_instance_id}`) once it is under way (`#start-parity` 9/9).
    ///
    /// A handler that cannot start conversations refuses, naming that.
    async fn start_conversation(&self, args_json: &str) -> Result<String, String> {
        let _ = args_json;
        Err(UNIVERSAL_START_UNSUPPORTED.to_string())
    }

    /// The start ledger's record of `start_id`, as JSON.
    async fn conversation_start_status(&self, start_id: &str) -> Result<String, String> {
        let _ = start_id;
        Err(UNIVERSAL_START_UNSUPPORTED.to_string())
    }

    /// Cancel `start_id` on whichever host runs it.
    async fn cancel_conversation_start(&self, start_id: &str) -> Result<(), String> {
        let _ = start_id;
        Err(UNIVERSAL_START_UNSUPPORTED.to_string())
    }
}

/// The refusal of a [`ConversationSpawnHandler`] that does not implement the universal start.
const UNIVERSAL_START_UNSUPPORTED: &str =
    "this session's conversation handler does not start conversations through the universal start";

/// Per-session capability to hand the agent the GitHub token of the account its project acts as.
///
/// Bound per instance on a managed session's listener, so a call is unambiguously that session's:
/// the socket is the identity. The token is resolved **per call** and goes back over the socket only
/// — never into an environment variable or a file. `github_token` returns the token, or the reason
/// there is none, surfaced verbatim to the agent (no account assigned, account unknown on this
/// host, …). There is no environment fallback behind it.
#[async_trait]
pub trait GithubCredentialHandler: Send + Sync {
    async fn github_token(&self) -> Result<String, String>;
}
