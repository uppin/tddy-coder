//! The port a spec-driven headless launch is rendered through: in the crate's interface
//! (`tddy_agent_backend_api::api::adapters`), re-exported here at its old paths. The helpers
//! that write a turn's rendered files stay with the driver that spawns it.

use std::path::{Path, PathBuf};

use crate::error::BackendError;

pub use tddy_agent_backend_api::api::adapters::{
    render_env, EnvTemplate, FreshSession, GoalParams, HeadlessInvocation, HeadlessMcpServer,
    HeadlessModelListing, HeadlessProtocol, HeadlessRenderer, HeadlessTurn, RouteModel, ScratchDir,
    SystemPromptDelivery,
};

/// The mode a rendered file is written with: an MCP registration can carry the agent's tool
/// credential, so only its owner may read it.
const OWNER_ONLY_FILE: u32 = 0o600;

/// Writes a turn's rendered `files` owner-only, creating their directories, before the agent that
/// reads them is spawned.
pub(crate) fn write_rendered_files(
    fs: &dyn tddy_fs_contract::Fs,
    files: &[(PathBuf, Vec<u8>)],
) -> Result<(), BackendError> {
    for (path, contents) in files {
        fs.write_atomic(path, contents, Some(OWNER_ONLY_FILE))
            .map_err(|e| {
                BackendError::InvocationFailed(format!("could not write {}: {e}", path.display()))
            })?;
    }
    Ok(())
}

/// A turn's working directory: `cwd` when the request names one, else the directory this process
/// runs in, which the agent inherits.
pub(crate) fn turn_workdir(cwd: Option<&Path>) -> Result<PathBuf, BackendError> {
    match cwd {
        Some(cwd) => Ok(cwd.to_path_buf()),
        None => std::env::current_dir().map_err(|e| {
            BackendError::InvocationFailed(format!("the working directory cannot be read: {e}"))
        }),
    }
}
