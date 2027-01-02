//! The coding-agent backends — Claude Code, Claude over ACP, Codex, Codex over ACP, Cursor, and the
//! mock and stub backends — with the stream parsers for their CLI output, token accounting, and
//! the hook and argv builders they launch with.
//!
//! Extracted from `tddy-core`, which re-exports every module and root item at its old path.

pub mod adapters;
pub mod backend;
pub mod provider_route;
pub mod provider_route_file;
// The session pointer, in the `session-pointer` part (#flat-t4 69a), at the path it was reached by.
pub use tddy_agent_backend_session_pointer as session_pointer;
pub use tddy_agent_backend_spawn_env as spawn_env;
// The environment an agent process starts from, in the `spawn-env` part (#flat-t4 18).
pub use tddy_agent_backend_spawn_env::agent_env;
// The hooks codec, in its own library part (#flat-t4 18), re-exported at its old paths.
pub use tddy_agent_backend_hooks::{
    antigravity_hooks, claude_hooks, cursor_hooks, muse_hooks, remote_hook_command,
};
pub mod stream;
#[cfg(feature = "testing")]
pub mod testing;
pub mod turn_files;
pub mod usage_tap;

// The storage layer's interface and the tool-call channels a backend reports through, named at the
// `crate::` paths these modules used inside `tddy-core`.
use tddy_session_store_api::api::error;
use tddy_toolcall_api::api as toolcall;

pub use backend::acp_driver::{
    AcpAgentCommand, AcpAgentHooks, AcpDriver, AcpSession, AcpStopReason, AcpToolStatus,
    AcpTurnEnd, AcpUpdate, AcpUpdateSink, AllowOnce, McpServerSpec, NoHooks, OpenSession,
    PermissionDecision, PermissionHandler, PermissionOptionView, PermissionRequest,
    SessionErrorVerdict, SESSION_OPEN_DEADLINE,
};
pub use backend::headless_driver::{
    open_acp_conversation, AcpConversation, ConversationDriver, HeadlessCommand, HeadlessDriver,
};
pub use backend::{
    kill_running_turns, recipe_cli_name_from_selection_label, spawn_codex_oauth_login_on,
    stub_shared_backend, toml_route_overrides, workflow_recipe_selection_question,
    ClarificationQuestion, CodingBackend, InMemoryToolExecutor, InvokeRequest, InvokeResponse,
    MockBackend, ProcessToolExecutor, QuestionOption, RemoteToolEnv, RunningGroup, SessionMode,
    SharedBackend, StubBackend, ToolExecutor, CODEX_DEFAULT_CLI_BINARY,
    CODEX_OAUTH_AUTHORIZE_URL_FILENAME, CODEX_THREAD_ID_FILENAME,
};
// `#agent-tools 16/19`: the workflow backend built from any coding agent's spec.
pub use backend::spec_backend::{SpecAcpBackend, SpecBackend, SpecBackendRefusal, SpecTransport};
// `#agent-tools 15/19`: the one headless workflow backend, configured by an agent's spec.
pub use antigravity_hooks::{
    antigravity_session_hooks_file, antigravity_session_overlay_dir,
    build_antigravity_hooks_settings, build_antigravity_hooks_settings_with_guard,
    ANTIGRAVITY_HOOKS_RELPATH, ANTIGRAVITY_HOOK_EVENTS, ANTIGRAVITY_OVERLAY_ROOT,
};
pub use backend::spec_headless::{
    SpecHeadlessBackend, DEFAULT_TURN_DEADLINE, MODEL_LISTING_DEADLINE,
};
pub use claude_hooks::{
    build_claude_hooks_settings, HookCommandParams, AWAIT_CLIENT_MARGIN_SECS,
    CLAUDE_HOOK_TIMEOUT_MARGIN_SECS,
};
pub use cursor_hooks::build_cursor_hooks_settings;
pub use muse_hooks::build_muse_hooks_config_value;
pub use remote_hook_command::{
    remote_answering_hook_command, remote_hook_log_in, remote_messages_file_in, REMOTE_ANSWERS_DIR,
    REMOTE_HOOK_LOG, REMOTE_MESSAGES_FILE, REMOTE_MESSAGE_EVENT,
};
pub use stream::ProgressEvent;
