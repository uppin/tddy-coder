//! Installing a host's cached launch scripts on that host and probing them there
//! (#host-launch 2/5). The probe is dry: it starts no agent and creates no worktree.

use tddy_remote_shell::RemoteShell;

use crate::model::{HostLaunchScript, HostLaunchScriptSet, RosterError};

/// Where launch scripts live on a target.
pub const LAUNCH_BIN_DIR: &str = "~/.tddy/bin";

/// The start script's file name on a target.
pub const START_SCRIPT_NAME: &str = "tddy-start-session";

/// What a successful install did: the scripts now on the host and the probe's output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchInstallOutcome {
    pub installed: Vec<HostLaunchScript>,
    pub probe_output: String,
}

/// Install every script of `set` into [`LAUNCH_BIN_DIR`] through `shell` (each body on
/// its install command's stdin), then run the start script's `--probe`. A set with no
/// scripts fails and makes no call; a failed write or probe fails carrying its stderr.
// TODO(n2): implement install_launch_scripts
pub async fn install_launch_scripts(
    _shell: &dyn RemoteShell,
    _set: &HostLaunchScriptSet,
) -> Result<LaunchInstallOutcome, RosterError> {
    todo!("n2: implement install_launch_scripts")
}

/// Run only the start script's `--probe` on the host and return its output.
// TODO(n2): implement probe_launch_scripts
pub async fn probe_launch_scripts(
    _shell: &dyn RemoteShell,
) -> Result<String, RosterError> {
    todo!("n2: implement probe_launch_scripts")
}

/// The shell command that installs `name` from its stdin and makes it executable.
pub fn install_command(name: &str) -> String {
    format!("mkdir -p {LAUNCH_BIN_DIR} && cat > {LAUNCH_BIN_DIR}/{name} && chmod +x {LAUNCH_BIN_DIR}/{name}")
}

/// The shell command that probes the installed start script.
pub fn probe_command() -> String {
    format!("{LAUNCH_BIN_DIR}/{START_SCRIPT_NAME} --probe")
}
