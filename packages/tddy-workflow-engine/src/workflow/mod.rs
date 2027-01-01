//! Workflow state machine for tddy-coder.

pub mod ids;
pub mod recipe;

use crate::backend::RemoteToolEnv;
use std::collections::HashMap;

/// Extract a [`RemoteToolEnv`] from a context map.
///
/// Returns `Some(RemoteToolEnv)` when `remote_daemon_url`, `remote_session_id`, and
/// `remote_session_token` are all present. Returns `None` when any required key is absent
/// (including the partial-config case).
///
/// Optional keys (`remote_daemon_instance_id`, `remote_livekit_url`, `remote_livekit_room`,
/// `remote_server_identity`, `remote_livekit_token`) are captured when present.
pub fn extract_remote_env_from_ctx(ctx: &HashMap<String, String>) -> Option<RemoteToolEnv> {
    let daemon_url = ctx.get("remote_daemon_url")?.clone();
    let session_id = ctx.get("remote_session_id")?.clone();
    let session_token = ctx.get("remote_session_token")?.clone();
    Some(RemoteToolEnv {
        daemon_url,
        daemon_socket: ctx.get("remote_daemon_socket").cloned(),
        session_id,
        session_token,
        daemon_instance_id: ctx.get("remote_daemon_instance_id").cloned(),
        livekit_url: ctx.get("remote_livekit_url").cloned(),
        livekit_room: ctx.get("remote_livekit_room").cloned(),
        server_identity: ctx.get("remote_server_identity").cloned(),
        livekit_token: ctx.get("remote_livekit_token").cloned(),
    })
}

pub mod action_cache;

mod agent_output;

pub use agent_output::{
    clear_sinks, get_agent_sink, get_progress_sink, set_agent_sink, set_progress_sink, set_sinks,
};

mod file_session_storage;
mod flow_runner;

// Re-export shims: the values and ports live in `tddy-graph`, the runner and the file storage in
// this crate; these modules expose the same paths.
pub mod context {
    pub use tddy_graph::context::*;
}
pub mod graph {
    pub use tddy_graph::graph::*;
}
pub mod hooks {
    pub use tddy_graph::hooks::*;
}
pub mod runner {
    pub use crate::workflow::flow_runner::FlowRunner;
}
pub mod session {
    pub use crate::workflow::file_session_storage::FileSessionStorage;
    pub use tddy_graph::session::*;
}
pub mod task {
    pub use crate::workflow::backend_invoke_task::BackendInvokeTask;
    pub use tddy_graph::task::*;
}
pub mod backend_invoke_task;

mod context_header;
pub mod controller;
pub mod engine;
pub mod engines;
pub mod goal_conditions;
pub mod orchestration;
mod session_continue;
pub(crate) mod session_dir_relocation;

pub use session_continue::start_goal_for_session_continue;

use std::path::PathBuf;

// Removed: Workflow struct, WorkflowState, and all goal methods (plan, acceptance_tests, red, etc.).
// Execution now uses WorkflowEngine + FlowRunner.

/// Options for invoking any workflow goal (backend-agnostic). Recipes map goal ids to behavior;
/// callers pass the same struct for every step.
#[derive(Debug)]
pub struct GoalOptions {
    pub model: Option<String>,
    pub agent_output: bool,
    pub agent_output_sink: Option<crate::backend::AgentOutputSink>,
    pub conversation_output_path: Option<PathBuf>,
    pub inherit_stdin: bool,
    pub allowed_tools_extras: Option<Vec<String>>,
    pub debug: bool,
}

impl Default for GoalOptions {
    fn default() -> Self {
        Self {
            model: None,
            agent_output: false,
            agent_output_sink: None,
            conversation_output_path: None,
            inherit_stdin: true,
            allowed_tools_extras: None,
            debug: false,
        }
    }
}

// ── Session directory relocation helpers (R1, R2, R4) ───────────────────────

pub use crate::workflow::session_dir_relocation::find_git_root;

pub use crate::workflow::context_header::{build_context_header_on, prepend_context_header};
