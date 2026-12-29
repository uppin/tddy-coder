//! A session's whole life and the daemon RPC host the `#unbundle` stack dissolved out of `tddy-daemon`.

mod handler;
mod service;

pub use handler::{
    CloseSessionEventStream, EnsureProjectHomeSessionEventStream, ResumeSessionEventStream,
    SessionHandler, SessionListEventStream, SessionStartEventStream,
};
pub use service::{build_session_entry, SessionServiceImpl};

/// Why a session operation could not be completed.
#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error("no session {session_id}")]
    NoSuchSession { session_id: String },
    #[error("session {session_id} belongs to {daemon_instance_id}, not this host")]
    NotThisHost {
        session_id: String,
        daemon_instance_id: String,
    },
    #[error("the session could not be started: {reason}")]
    StartFailed { reason: String },
}

/// The two modules of `tddy-daemon-auth` this crate still names, out of the seven that moved there.
///
/// Named one by one rather than globbed, for the same reason the worktree and host lines below
/// give — and the absent ones are the point: `github_token_store` and `token_provider` had exactly
/// one caller each and it moved with them, while `codex_oauth_relay`'s only caller was
/// `tddy-integration-tests`, which now depends on the auth crate directly. A re-export kept for
/// nobody is an edge that reads as real.
pub use tddy_daemon_auth::{auth, github_pr_credentials};
// Named one by one rather than globbed: the sandbox crate and `tddy-daemon-kernel` below both carry
// an `api` module, and two globs would re-export the name twice.
pub use tddy_daemon_sandbox::{
    action_service, build_action_sandbox, install_stdio_framing, jail_exit_watch, sandbox_action,
    sandbox_plan_builder, sandbox_runtime, sandbox_session, stdio_framing, tab_jail_paths,
    tab_jails, task_service, tool_jail, workspace_tool_sandbox, NoStdioFraming,
    StdioFramingAlreadyInstalled,
};
/// The eight git/worktree modules, which now live in `tddy-worktree-service`.
///
/// Named one by one rather than globbed: both new crates carry a `service` and a `stream`
/// module, and two globs would re-export each name twice under one path. Every module keeps its
/// own name in the crate it moved to, so `crate::worktrees::X` goes on resolving here and no
/// caller in this crate changed.
pub use tddy_projects::{project_provision, project_storage};
pub use tddy_worktree_service::{
    base_sync_cache, branch_intent, branch_owner, remote_git_service, worktree_files, worktrees,
};
pub mod agent_run_records;
pub mod claude_cli_session;
pub mod coding_agent_as_user;
pub mod coding_agent_launcher;
pub mod coding_agent_relay;
pub use tddy_cli_sessions::{cli_session_manager, session_toolcall};
pub use tddy_daemon_kernel::{agent_list_mapping, config};
pub mod connection_service;
pub mod passphrase_notices;
pub use tddy_agent_launch::cursor_cli_spawn;
pub use tddy_daemon_kernel::*;
/// The ten session-file-I/O modules, which now live in `tddy-session-files`.
///
/// Named one by one rather than globbed, for the reason the worktree, host and LiveKit facades
/// above give: every module keeps its own name in the crate it moved to, so `crate::context_files::X`
/// goes on resolving here and no caller in this crate changed.
///
/// The edge runs `tddy-daemon` → `tddy-session-files`, which is the direction the extraction needed:
/// none of the ten names `connection_service`, while `connection_service` and eight of its
/// submodules call *into* nine of them.
pub use tddy_session_files::{
    context_files, context_sync, host_documents, session_attachment_staging, session_attachments,
    session_context_docs, session_file_upload, session_uploads, session_workflow_files,
    stack_doc_attachments,
};
pub mod worktree_tonic_adapter {
    pub use tddy_service::proto::worktree::WorktreeServiceTonicAdapter;
}
pub mod host_tonic_adapter {
    pub use tddy_service::proto::host::HostServiceTonicAdapter;
}

/// Which daemon serves an addressed request, shared with the families served above this crate. The
/// routing lives in `tddy-host-service`.
pub use tddy_host_service::peer_routing;
/// The nine host modules and the four host-key ones, which now live in `tddy-host-service`.
///
/// Named one by one for the reason above; see `tddy_worktree_service`'s facade.
pub use tddy_host_service::{
    host_desktop_targets, host_keypair, host_messages, host_private_key, host_prompt_stream,
    host_prompts, host_registry, host_session_service, host_stats, host_tooling, multi_host,
    remote_desktop_probe, ssh_agent, ssh_agent_add,
};
/// The PTY runtime and the user's tddy config, which now live in `tddy-terminal-rpc`.
pub use tddy_terminal_rpc::{pty_runtime, tddy_user_config};
/// Where a clone's checkout is on this host, plus a re-export of the clone store and the mirror
/// that moved to `tddy-session-agents` with `#unbundle` node 7. All are reached as
/// `crate::session_agent_clone::X`, as before.
pub mod session_agent_clone;
/// The stream subscriber `tddy-web` reads, which moved to `tddy-session-activity` with `#unbundle`
/// node 7 and is still reached as `crate::session_notification_subscribers::X`. The Telegram
/// subscriber that used to sit beside it left with the control plane for `tddy-telegram-control`.
pub use tddy_session_activity::{
    presenter_intent_client, presenter_observer_task, remote_git_pack_execution,
    session_notification_subscribers,
};
/// The session catalog's daemon side — listing with enrichment, reading and deletion — which now
/// lives in `tddy-session-activity`. Named one by one, not globbed, for the reason the facades above
/// give; every module keeps its name, so `crate::session_reader::X` goes on resolving here.
pub use tddy_session_activity::{
    service as activity_service, session_deletion, session_list_enrichment, session_reader,
    user_sessions_path,
};
/// The other three session-agent modules, which now live in `tddy-session-agents`.
///
/// Named one by one rather than globbed, for the reason the worktree, host, LiveKit and
/// session-file facades above give: every module keeps its own name in the crate it moved to, so
/// `crate::session_agent_roster::X` goes on resolving here and no caller in this crate changed.
/// `session_agent_clone` is absent because a fragment of it stays — see the module above.
pub use tddy_session_agents::{
    session_agent_inference, session_agent_roster, session_agent_status,
};
/// A session's display label and the publish context built on it, plus a re-export of the
/// notification bus, its event and its subscriber trait, which moved to `tddy-session-activity`
/// with `#unbundle` node 7. All are reached as `crate::session_notifications::X`, as before.
pub mod session_notifications;
pub use tddy_session_split::{split_session, workspace_session};
pub mod session_dir_recorded_history;

pub mod terminal_session_adapter;
pub use tddy_tool_engine::tool_call_log;
pub mod work_queue_rpc;
pub use work_queue_rpc::{build_pr_stack_entry, WorkQueueHandler, WorkQueueServiceImpl};
pub mod rpc_families;
pub use rpc_families::DaemonRpcFamilies;

// Re-export the shared tool engine so legacy `crate::tool_engine::...` references inside the
// daemon keep resolving after the extraction into the `tddy-tool-engine` crate.
pub use tddy_tool_engine as tool_engine;

pub mod test_util;

pub use cli_session_manager::CliSessionManager;
