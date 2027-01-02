//! [`terminal_entry`]: the `terminal_session.TerminalSessionService` of the coder's participant,
//! over the terminals the coder says it runs. A mapping without decisions.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_coder::session_participant::terminal_session_service::{
    AskedTerminal, CoderTerminalRoster, SessionTerminals,
};
use tddy_rpc::{ServiceEntry, Status};
use tddy_terminal_rpc::{
    build_terminal_session_entry, TerminalDescriptor, TerminalKind, TerminalLaunch, TerminalRoster,
    TerminalSessionPorts,
};

/// The coder's roster as the terminal service reads it.
pub struct ServedRoster(pub Arc<CoderTerminalRoster>);

#[async_trait]
impl TerminalRoster for ServedRoster {
    async fn start(&self, session_id: &str, launch: &TerminalLaunch) -> Result<String, Status> {
        let asked = match &launch.kind {
            TerminalKind::Bash => AskedTerminal::LoginShell,
            TerminalKind::Agent(agent) | TerminalKind::TmuxWrappedAgent { agent } => {
                AskedTerminal::Agent(agent)
            }
            TerminalKind::Tmux { .. } | TerminalKind::TmuxNew { .. } => AskedTerminal::Tmux,
            TerminalKind::SandboxedShell => AskedTerminal::SandboxedShell,
            TerminalKind::SandboxedAgent { agent } => AskedTerminal::SandboxedAgent(agent),
            TerminalKind::TargetShell => AskedTerminal::TargetShell,
            TerminalKind::TargetAgent { agent } => AskedTerminal::TargetAgent(agent),
            TerminalKind::TargetTmux { .. }
            | TerminalKind::TargetTmuxNew { .. }
            | TerminalKind::TargetTmuxAgent { .. } => AskedTerminal::TargetTmux,
        };
        self.0.start(session_id, asked, &launch.login_shell).await
    }

    async fn stop(&self, _session_id: &str, terminal_id: &str) -> bool {
        self.0.stop(terminal_id).await
    }

    async fn list(&self, _session_id: &str) -> Vec<TerminalDescriptor> {
        self.0
            .list()
            .await
            .into_iter()
            .map(|shell| TerminalDescriptor {
                terminal_id: shell.terminal_id,
                kind: shell.kind,
                pid: shell.pid,
                tmux_session: None,
            })
            .collect()
    }
}

/// `terminal_session.TerminalSessionService` over `session`.
pub fn terminal_entry(session: SessionTerminals) -> ServiceEntry {
    build_terminal_session_entry(TerminalSessionPorts {
        github_users: session.identities,
        os_users: session.os_users,
        terminals: session.terminals,
        control: session.control,
        roster: Arc::new(ServedRoster(session.roster)),
        // A tool session's terminals are not recorded: its history ends with its process.
        recorded_history: Arc::new(tddy_terminal_rpc::NoRecordedHistory),
        main_reattach: Arc::new(tddy_terminal_rpc::NoMainReattach),
        // A tool session offers no tmux: its terminals run bash only.
        tmux: Arc::new(tddy_terminal_rpc::NoTmux),
        initial_frame_bytes: tddy_terminal_rpc::bridge::DEFAULT_INITIAL_FRAME_BYTES,
    })
}
