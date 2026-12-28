//! Which pids each live session's processes descend from, for the metrics store's per-session
//! process series (`tddy_metrics_store::SessionProcessSource`).
//!
//! A session's roots are its agent and its own shell terminals:
//! - a PTY-run agent: the agent process the daemon spawned (the main `PtyHandle`);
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
pub fn tmux_pane_root(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    session_dir: &Path,
) -> Result<Option<u32>, PaneRootRefusal> {
    let metadata = tddy_core::session_metadata::read_session_metadata_on(&**fs, session_dir)
        .map_err(|error| PaneRootRefusal::Unreadable(error.to_string()))?;
    let Some(_tmux_session) = metadata.tmux_session else {
        return Ok(None);
    };
    let Some(pid) = metadata.pid else {
        return Err(PaneRootRefusal::NotRecorded);
    };
    let recorded = tddy_agent_launch::tmux_main_roster::recorded_tmux_main_start(
        &tddy_fs::DiskFs,
        session_dir,
    )
    .map_err(|error| PaneRootRefusal::Unreadable(error.to_string()))?;
    let Some(recorded) = recorded else {
        return Err(PaneRootRefusal::NotRecorded);
    };
    let Some(actual) = tddy_cli_sessions::process_start::process_start(pid) else {
        return Err(PaneRootRefusal::Gone { pid });
    };
    if actual == recorded {
        Ok(Some(pid))
    } else {
        Err(PaneRootRefusal::Reused {
            pid,
            recorded_start: recorded.epoch_secs(),
            actual_start: actual.epoch_secs(),
        })
    }
}

impl DaemonTerminalSessionStore {
    /// Each live session whose agent runs on this host, and the pids its processes descend from.
    /// Session directories are `<tddy_data_dir>/sessions/<session id>`.
    pub async fn session_process_roots(&self, tddy_data_dir: &Path) -> Vec<SessionProcessRoots> {
        let mut roots_per_session = Vec::new();
        for session_id in self
            .live_sessions()
            .await
            .ids()
            .map(str::to_string)
            .collect::<Vec<_>>()
        {
            let session_dir = tddy_data_dir.join("sessions").join(&session_id);
            let metadata = match tddy_core::session_metadata::read_session_metadata_on(
                &*self.fs,
                &session_dir,
            ) {
                Ok(metadata) => metadata,
                Err(error) => {
                    log::warn!(
                        target: "tddy_session_lifecycle",
                        "session {session_id}: its `.session.yaml` is unreadable, so its \
                         process roots are unknown: {error}"
                    );
                    continue;
                }
            };
            // The agent runs on another host: the local process is only the transport client.
            if metadata.target.is_some() {
                continue;
            }
            let pane = if metadata.tmux_session.is_some() {
                match tmux_pane_root(&self.fs, &session_dir) {
                    Ok(Some(pane)) => Some(pane),
                    Ok(None) => None,
                    Err(refusal) => {
                        log::warn!(
                            target: "tddy_session_lifecycle",
                            "session {session_id}: no verified tmux pane root: {refusal:?}"
                        );
                        continue;
                    }
                }
            } else {
                None
            };
            let mut pids = Vec::new();
            if let Some(pane) = pane {
                pids.push(pane);
            } else if let Some(main) = self.manager.get(&session_id).await {
                pids.push(main.pid);
            } else if let Some(tab) = self.manager.process_tab(&session_id).await {
                pids.push(tab.pid);
            } else if let Some(runner_pid) = self
                .sandboxes
                .get(&session_id)
                .await
                .and_then(|sandbox| sandbox.runner_pid())
            {
                pids.push(runner_pid);
            }
            pids.extend(
                self.manager
                    .list_terminals(&session_id)
                    .await
                    .iter()
                    .filter(|terminal| terminal.kind == "bash")
                    .map(|terminal| terminal.pid),
            );
            if !pids.is_empty() {
                roots_per_session.push(SessionProcessRoots { session_id, pids });
            }
        }
        roots_per_session
    }
}
