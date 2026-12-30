//! Coding backend abstraction for LLM-based coders.

pub mod acp_driver;
pub(crate) mod codex;
pub mod codex_acp;
pub mod conversation_drivers;
pub mod headless_driver;
mod mock;
pub mod model_catalog;
mod routed;
pub mod spec_backend;
pub mod spec_headless;
pub use spec_headless::SpecHeadlessBackend;
pub(crate) mod turn_process;
pub use routed::toml_route_overrides;
pub use turn_process::{kill_running_turns, RunningGroup};
mod stub;
mod tool_executor;

pub use codex::{
    spawn_codex_oauth_login_on, CODEX_DEFAULT_CLI_BINARY, CODEX_OAUTH_AUTHORIZE_URL_FILENAME,
    CODEX_THREAD_ID_FILENAME,
};
pub use mock::MockBackend;
pub use model_catalog::render_models_json;
pub use spec_backend::stub_shared_backend;
pub use stub::StubBackend;
// The `CodingBackend` port and its values, which live in the crate's interface.
pub use tddy_agent_backend_api::api::backend::*;
pub use tool_executor::{InMemoryToolExecutor, ProcessToolExecutor, ToolExecutor};

use crate::error::BackendError;
/// Format binary + args as a shell-like command for debug logging.
/// Truncates args longer than max_arg_len to keep logs readable.
pub(crate) fn format_command_for_log(
    binary: &std::path::Path,
    args: &[String],
    max_arg_len: usize,
) -> String {
    let mut parts = vec![binary.display().to_string()];
    for arg in args {
        let s = if arg.len() > max_arg_len {
            format!(
                "{}... ({} chars total)",
                &arg[..arg.floor_char_boundary(max_arg_len)],
                arg.len()
            )
        } else {
            arg.clone()
        };
        let escaped = if s.contains(' ') || s.contains('"') || s.contains('\n') {
            format!(
                "\"{}\"",
                s.replace('\\', "\\\\")
                    .replace('"', "\\\"")
                    .replace('\n', "\\n")
            )
        } else {
            s
        };
        parts.push(escaped);
    }
    parts.join(" ")
}

/// Build a PATH that prepends the directory of the current executable.
/// This ensures `tddy-tools` (built alongside `tddy-coder`) is discoverable
/// by agents that call it as a bare command.
pub(crate) fn path_with_exe_dir() -> std::ffi::OsString {
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            dirs.push(dir.to_path_buf());
        }
    }
    if let Some(existing) = std::env::var_os("PATH") {
        for p in std::env::split_paths(&existing) {
            if !dirs.contains(&p) {
                dirs.push(p);
            }
        }
    }
    std::env::join_paths(dirs).unwrap_or_default()
}

/// The model catalogue an ACP agent's session state advertises: its available models, with the
/// current one as the default.
pub fn acp_models_from_session_state(
    state: Option<&agent_client_protocol::SessionModelState>,
) -> Result<BackendModels, BackendError> {
    let state = state.ok_or_else(|| {
        BackendError::InvocationFailed("agent advertised no session model state".to_string())
    })?;
    if state.available_models.is_empty() {
        return Err(BackendError::InvocationFailed(
            "agent advertised no available models".to_string(),
        ));
    }
    Ok(BackendModels {
        models: state
            .available_models
            .iter()
            .map(|m| BackendModel::new(m.model_id.to_string(), m.name.clone()))
            .collect(),
        default_model: state.current_model_id.to_string(),
    })
}
