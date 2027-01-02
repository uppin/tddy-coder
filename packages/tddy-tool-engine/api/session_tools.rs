//! What a session host runs and lists its sessions' exec tools with.

use std::sync::Arc;

use crate::api::exec_tools::ExecTools;
use crate::api::offered_tools::OfferedTools;
use crate::api::project_home_tools::ProjectHomeTools;
use crate::api::reach::SessionReaches;
use crate::api::shell_exec_tools::ShellExecTools;
use crate::api::start_ledger::StartLedgers;
use crate::api::typing::TerminalTyping;

/// The ports a session host is given for its sessions' exec tools, installed as one so a
/// host cannot run tools it cannot list, nor record no start they ask for.
#[derive(Clone)]
pub struct SessionTools {
    /// Runs a tool on a checkout of this host.
    pub local: Arc<dyn ExecTools>,
    /// Runs a tool on a checkout reached through a shell.
    pub over_shell: Arc<dyn ShellExecTools>,
    /// Lists what a session is offered.
    pub offered: Arc<dyn OfferedTools>,
    /// Opens the ledger of the starts a session asked for.
    pub starts: Arc<dyn StartLedgers>,
    /// Runs a project main's tools against what the host answers them from.
    pub project_home: Arc<dyn ProjectHomeTools>,
    /// Builds the reach of an orchestrator call.
    pub reaches: Arc<dyn SessionReaches>,
    /// Types a message into a session's terminal.
    pub typing: Arc<dyn TerminalTyping>,
}
