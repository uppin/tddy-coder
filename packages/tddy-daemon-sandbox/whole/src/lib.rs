//! The platform sandbox backends, installed behind `tddy-daemon-sandbox`'s [`SandboxBackend`] port.

use std::sync::Arc;

use tddy_daemon_sandbox_api::api::{SandboxBackend, SandboxBackendAlreadyInstalled};
use tddy_sandbox_api::api::{PlanMaterializer, SandboxError, SandboxHandle, SandboxPlan};

/// When set to `qemu`, [`PlatformSandboxBackend`] routes to [`tddy_sandbox_qemu::spawn_plan`]
/// instead of the per-OS default (Seatbelt on macOS, cgroups+namespaces on Linux). Unset (or any
/// other value) leaves existing per-OS dispatch unchanged — this is an explicit opt-in, not a
/// fallback.
fn qemu_backend_requested() -> bool {
    std::env::var("TDDY_SANDBOX_BACKEND").as_deref() == Ok("qemu")
}

/// This host's backend: Seatbelt on macOS, cgroups + namespaces on Linux, or the QEMU VM backend
/// when explicitly requested.
pub struct PlatformSandboxBackend;

impl SandboxBackend for PlatformSandboxBackend {
    #[cfg(target_os = "macos")]
    fn spawn_plan(
        &self,
        fs: Arc<dyn tddy_fs_contract::Fs>,
        plan: SandboxPlan,
        materializer: &dyn PlanMaterializer,
    ) -> Result<SandboxHandle, SandboxError> {
        if qemu_backend_requested() {
            return tddy_sandbox_qemu::spawn_plan(fs, plan);
        }
        tddy_sandbox_darwin::spawn_plan(&*fs, plan, materializer)
    }

    #[cfg(target_os = "linux")]
    fn spawn_plan(
        &self,
        fs: Arc<dyn tddy_fs_contract::Fs>,
        plan: SandboxPlan,
        materializer: &dyn PlanMaterializer,
    ) -> Result<SandboxHandle, SandboxError> {
        if qemu_backend_requested() {
            return tddy_sandbox_qemu::spawn_plan(fs, plan);
        }
        tddy_sandbox_cgroups::spawn_plan_on(fs, plan, materializer)
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    fn spawn_plan(
        &self,
        _fs: Arc<dyn tddy_fs_contract::Fs>,
        _plan: SandboxPlan,
        _materializer: &dyn PlanMaterializer,
    ) -> Result<SandboxHandle, SandboxError> {
        Err(SandboxError::Unsupported {
            platform: std::env::consts::OS.to_string(),
            message: "platform sandboxes are not available on this OS".to_string(),
        })
    }
}

/// Install [`PlatformSandboxBackend`] as this process's sandbox backend.
///
/// A binary calls this once at startup, beside the sandbox crate's stdio framing.
pub fn install_platform_sandbox_backend() -> Result<(), SandboxBackendAlreadyInstalled> {
    tddy_daemon_sandbox::install_sandbox_backend(Arc::new(PlatformSandboxBackend))
}
