//! Starting a terminal under the id a session's tab roster recorded for it, rather than a freshly
//! minted one — what Resume needs to bring a tab back as the same tab (`#session-liveness` 2/4 owns
//! the entry point; 4/4 calls it). The roster store every tab start and stop writes through is held
//! here too, so there is exactly one per daemon.

use std::path::PathBuf;
use std::sync::Arc;

use super::{pty_handle, CliSessionManager, MAIN_TERMINAL_ID};
use crate::tab_roster_store::TabRosterStore;

/// What a terminal started under a recorded id runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordedTerminal {
    /// A shell (`shell_path`) in the session's worktree, kind `"bash"`.
    Shell { shell_path: String },
    /// An agent CLI of `kind` (its session type) running `argv`.
    Agent { kind: String, argv: Vec<String> },
}

impl CliSessionManager {
    /// Start `terminal` for `session_id` under `terminal_id`, as the session's `os_user` (`None`:
    /// this process's own user). Refused for the reserved main id (main is restored by its own
    /// resume path) and for an id that is already live in this session.
    pub async fn start_terminal_under_id(
        &self,
        session_id: &str,
        terminal_id: &str,
        worktree: PathBuf,
        terminal: RecordedTerminal,
        os_user: Option<&str>,
    ) -> anyhow::Result<Arc<pty_handle::PtyHandle>> {
        if terminal_id == MAIN_TERMINAL_ID {
            anyhow::bail!("the {MAIN_TERMINAL_ID} terminal is restored by its own resume path");
        }
        if self.get_terminal(session_id, terminal_id).await.is_some() {
            anyhow::bail!("terminal {terminal_id} of session {session_id} is already running");
        }
        let (kind, argv) = match terminal {
            RecordedTerminal::Shell { shell_path } => ("bash".to_string(), vec![shell_path]),
            // A tab's exit is never recorded: it carries no resume token of its own.
            RecordedTerminal::Agent { kind, argv } => (kind, argv),
        };
        self.spawn_tool(
            session_id,
            terminal_id,
            &kind,
            worktree,
            "",
            argv,
            Vec::new(),
            // A supervised cross-user tab is the supervisor's to spawn, as the main terminal is
            // (`supervised_pty_backend_for`); otherwise this process runs it, as before.
            os_user,
            None,
            None,
        )
        .await
    }

    /// The daemon's one tab-roster writer.
    pub fn tab_rosters(&self) -> &TabRosterStore {
        &self.tab_rosters
    }
}
