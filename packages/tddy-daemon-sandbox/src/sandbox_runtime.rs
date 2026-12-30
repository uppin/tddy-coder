//! Sandbox action runtime — orchestrates plan build + confined spawn.

use std::path::PathBuf;
use std::sync::Arc;

use tddy_actions_api::api::{ActionSpec, SandboxRequest};
use tddy_task::{TaskHandle, TaskRegistry};

pub use crate::sandbox_action::spawn_sandbox_action;

/// Attach sandbox request from StartAction params when `sandbox` is true.
pub fn attach_sandbox_request(
    fs: &dyn tddy_fs_contract::Fs,
    mut spec: ActionSpec,
    output_dir: PathBuf,
    recipe: Option<String>,
    extra_read_paths: Vec<PathBuf>,
    stdin: Option<String>,
) -> ActionSpec {
    let output_dir = canonicalize_path_on(fs, &output_dir);
    let extra_read_paths = extra_read_paths
        .into_iter()
        .map(|p| canonicalize_path_on(fs, &p))
        .collect();
    spec.sandbox = Some(SandboxRequest {
        output_dir,
        extra_read_paths,
        recipe,
        stdin,
    });
    spec
}

/// Resolve `path` when it still exists through the filesystem port, else keep it as spelled.
fn canonicalize_path_on(fs: &dyn tddy_fs_contract::Fs, path: &std::path::Path) -> PathBuf {
    fs.canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Spawn an action declared with a [`SandboxRequest`] inside a platform sandbox.
pub struct SandboxRuntime;

impl SandboxRuntime {
    pub async fn spawn(
        fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
        registry: &TaskRegistry,
        spec: ActionSpec,
        session_id: impl Into<String>,
        ports: &tddy_sandbox_api::api::SandboxPorts,
    ) -> Result<Arc<TaskHandle>, String> {
        spawn_sandbox_action(fs, registry, spec, session_id, ports).await
    }
}
