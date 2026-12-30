//! The demo plan the `plan` phase writes, and the port that reads it from a session directory.

use std::path::Path;

use tddy_session_store_api::api::error::WorkflowError;

/// Demo execution mode: how the running app is presented to the user.
///
/// `PortForward` — HTTP port inside the guest is forwarded to a host port; share link is
/// `http://localhost:<host_port>`. `ScreenShare` — VNC framebuffer → LiveKit H264 track;
/// share link is a LiveKit viewer URL. Mode is decided by the `plan` step.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DemoMode {
    PortForward,
    ScreenShare,
}

/// A single host ↔ guest port mapping for QEMU slirp `hostfwd`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PortMap {
    pub host_port: u16,
    pub guest_port: u16,
}

/// Demo plan for presenting the feature to the user.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DemoPlan {
    pub demo_type: String,
    pub setup_instructions: String,
    pub steps: Vec<DemoStep>,
    pub verification: String,
    /// Execution mode for the demo (port-forward or screen-share). Decided during plan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<DemoMode>,
    /// Host ↔ guest port mappings for QEMU slirp hostfwd (beyond SSH).
    #[serde(default)]
    pub hostfwd: Vec<PortMap>,
    /// Shell commands to run inside the guest (via SSH) after boot to deploy the app.
    #[serde(default)]
    pub deploy_steps: Vec<String>,
    /// Command to run inside the guest to assert the app is healthy after deploy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verify_command: Option<String>,
    /// The build target id (from BUILD.yaml) that produces the guest qcow2 image.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build_target: Option<String>,
}

/// A single demo step.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DemoStep {
    pub description: String,
    pub command_or_action: String,
    pub expected_result: String,
}

/// Reads the demo plan a session wrote.
pub trait DemoPlans: Send + Sync {
    /// The plan in `session_dir/demo-plan.md`.
    fn read(&self, session_dir: &Path) -> Result<DemoPlan, WorkflowError>;
}
