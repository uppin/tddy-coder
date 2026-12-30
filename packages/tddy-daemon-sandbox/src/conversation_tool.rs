//! A subagent conversation's tool call arriving over the jail's session channel.
//!
//! That channel reaches [`DaemonToolHandler`](crate::sandbox_session) directly and never enters the
//! exec-tool route, so it applies the conversation rule — the [`ConversationCalls`] port — itself.

use std::path::Path;

use tddy_subagent_worktree_api::api::conversation_call::{
    ConversationCallRefused, ConversationCalls,
};
use tddy_task::TaskRegistry;
use tddy_tool_engine_api::api::exec_tools::{ExecToolCall, ExecTools};
use tddy_tool_engine_api::api::outcome::ToolOutcome;

/// One tool call as the jail's session channel delivers it.
pub(crate) struct ToolCall<'a> {
    pub(crate) fs: &'a std::sync::Arc<dyn tddy_fs_contract::Fs>,
    pub(crate) conversations: &'a dyn ConversationCalls,
    /// What runs the call.
    pub(crate) tools: &'a dyn ExecTools,
    /// The session worktree the call's session owns.
    pub worktree: &'a Path,
    /// The subagent conversation the call belongs to; empty for the session's own call.
    pub conversation_id: &'a str,
    pub tool_name: &'a str,
    pub args_json: &'a str,
    pub registry: &'a TaskRegistry,
    pub session_id: &'a str,
    pub env: &'a [(String, String)],
}

/// Run `call` — in the conversation's worktree under the session worktree when it names a
/// conversation, and put what it changed on the result; in the session worktree itself when it
/// does not. An id that cannot be a conversation, or a worktree that cannot be prepared, answers as
/// a tool error: the call never runs in the session worktree instead.
pub(crate) async fn execute_in_conversation(call: ToolCall<'_>) -> ToolOutcome {
    let ToolCall {
        fs,
        conversations,
        tools,
        worktree,
        conversation_id,
        tool_name,
        args_json,
        registry,
        session_id,
        env,
    } = call;
    let in_the_session_worktree = ExecToolCall {
        fs: &**fs,
        worktree_root: worktree,
        tool_name,
        args_json,
        tasks: registry,
        session_id,
        extra_env: env,
    };
    if conversation_id.is_empty() {
        return tools.execute(in_the_session_worktree).await;
    }
    let prepared = match conversations
        .prepare(worktree, session_id, conversation_id, tool_name)
        .await
    {
        Ok(prepared) => prepared,
        Err(ConversationCallRefused::UnsafeId(message)) => return refused(message),
        Err(ConversationCallRefused::WorktreeNotPrepared {
            conversation,
            reason,
        }) => {
            return refused(format!(
                "conversation {conversation}: its worktree could not be prepared ({reason}); \
                 refusing to run the call in the session worktree instead"
            ))
        }
    };
    let outcome = tools
        .execute(ExecToolCall {
            worktree_root: &prepared.root,
            ..in_the_session_worktree
        })
        .await;
    let result_json = conversations
        .finish(worktree, session_id, prepared, &outcome.result_json)
        .await;
    ToolOutcome {
        result_json,
        ..outcome
    }
}

fn refused(message: String) -> ToolOutcome {
    log::warn!(target: "tddy_daemon_sandbox::conversation_tool", "{message}");
    ToolOutcome {
        result_json: serde_json::json!({ "error": message }).to_string(),
        is_error: true,
        error_message: message,
        job_id: String::new(),
        job_running: false,
    }
}
