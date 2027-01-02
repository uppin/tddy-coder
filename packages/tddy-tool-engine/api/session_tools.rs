//! What a session host runs and lists its sessions' exec tools with.

use std::sync::Arc;

use crate::api::exec_tools::ExecTools;
use crate::api::offered_tools::OfferedTools;
use crate::api::shell_exec_tools::ShellExecTools;

/// The three ports a session host is given for its sessions' exec tools, installed as one so a
/// host cannot run tools it cannot list.
#[derive(Clone)]
pub struct SessionTools {
    /// Runs a tool on a checkout of this host.
    pub local: Arc<dyn ExecTools>,
    /// Runs a tool on a checkout reached through a shell.
    pub over_shell: Arc<dyn ShellExecTools>,
    /// Lists what a session is offered.
    pub offered: Arc<dyn OfferedTools>,
}
