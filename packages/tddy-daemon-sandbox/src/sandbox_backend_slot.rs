//! The sandbox backend this process was given by its binary: what a jail is spawned through.

use std::sync::{Arc, OnceLock};

use tddy_daemon_sandbox_api::api::{
    NoSandboxBackend, SandboxBackend, SandboxBackendAlreadyInstalled,
};

static SANDBOX_BACKEND: OnceLock<Arc<dyn SandboxBackend>> = OnceLock::new();

/// Hand this process's sandbox backend to the sandbox crate.
///
/// The binary calls this once at startup, because it is the one that chooses the implementation —
/// this library names none. Until it is called, spawning a jail fails with [`NoSandboxBackend`].
pub fn install_sandbox_backend(
    backend: Arc<dyn SandboxBackend>,
) -> Result<(), SandboxBackendAlreadyInstalled> {
    SANDBOX_BACKEND
        .set(backend)
        .map_err(|_| SandboxBackendAlreadyInstalled)
}

/// The installed backend.
pub fn sandbox_backend() -> Result<Arc<dyn SandboxBackend>, NoSandboxBackend> {
    SANDBOX_BACKEND.get().cloned().ok_or(NoSandboxBackend)
}
