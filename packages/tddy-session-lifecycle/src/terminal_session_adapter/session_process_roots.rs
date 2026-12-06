//! Which pids each live session's processes descend from, for the metrics store's per-session
//! process series (`tddy_metrics_store::SessionProcessSource`).
//!
//! A session's roots are its agent and its own shell terminals:
//! - a PTY-run agent: the agent process the daemon spawned (the main [`PtyHandle`]);
//! - a tmux-run agent: the **pane** process — the main handle is only the tmux client, and the agent
//!   is a child of the OS user's tmux server. The pane pid comes from `.session.yaml` and is trusted
//!   only when its start equals the one `tabs.yaml` recorded at launch ([`tmux_pane_root`]);
//! - a tool session: its process tab; a sandboxed session: its runner;
//! - every `bash` terminal of the session.
//!
//! A session whose agent runs elsewhere (`.session.yaml` names a `target`) has no local roots and is
//! left out; so is a tmux-run session whose pane cannot be verified.

use std::path::Path;

use tddy_metrics_store::SessionProcessRoots;

use super::DaemonTerminalSessionStore;

/// Why a tmux-run session has no verified pane root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaneRootRefusal {
    /// `.session.yaml` names a tmux session but records no `pid`, or `tabs.yaml` recorded no start.
    NotRecorded,
    /// No process has the recorded pid.
    Gone { pid: u32 },
    /// The pid now names a process that started at another time: it was reused.
    Reused {
        pid: u32,
        recorded_start: u64,
        actual_start: u64,
    },
    /// `.session.yaml` or `tabs.yaml` could not be read.
    Unreadable(String),
}

/// The pane pid of the tmux-run main of the session in `session_dir`: `Ok(None)` when the session
/// is not tmux-run, `Ok(Some(pid))` when `.session.yaml`'s `pid` still names the process whose start
/// `tabs.yaml` recorded. Never runs tmux.
pub fn tmux_pane_root(session_dir: &Path) -> Result<Option<u32>, PaneRootRefusal> {
    // TODO(session-process-metrics): implement — read_session_metadata (tmux_session, pid),
    // tddy_agent_launch::tmux_main_roster::recorded_tmux_main_start, and
    // tddy_cli_sessions::process_start::process_start(pid).
    Err(PaneRootRefusal::Unreadable(format!(
        "pane roots are not implemented ({})",
        session_dir.display()
    )))
}

impl DaemonTerminalSessionStore {
    /// Each live session whose agent runs on this host, and the pids its processes descend from.
    /// Session directories are `<tddy_data_dir>/sessions/<session id>`.
    pub async fn session_process_roots(&self, tddy_data_dir: &Path) -> Vec<SessionProcessRoots> {
        // TODO(session-process-metrics): implement — per id in self.live_sessions(): skip a
        // `target:` session; tmux_pane_root, else the main PtyHandle pid, else the process tab,
        // else the sandbox runner; plus every `bash` terminal.
        let _ = tddy_data_dir;
        Vec::new()
    }
}
