use super::CliSessionManager;

use tddy_task::TaskId;

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use super::{RecordedTerminal, MAIN_TERMINAL_ID};

use super::pty_handle;

use tddy_terminal_rpc::service::TMUX_KIND;

use std::sync::Arc;

#[async_trait::async_trait]
impl tddy_daemon_kernel_api::api::live_sessions::HeldSessions for CliSessionManager {
    async fn live_sessions(&self) -> tddy_daemon_kernel_api::api::live_sessions::LiveSessions {
        self.live_agent_sessions().await
    }

    async fn stop_session(&self, session_id: &str) {
        self.stop_session_for_delete(session_id).await;
    }
}

/// Whether a terminal of this kind is a tool of the user's, not an agent.
fn is_non_agent_kind(kind: &str) -> bool {
    kind == "bash" || kind == TMUX_KIND
}

impl CliSessionManager {
    /// Look up the **main** (`claude`) terminal of a session by id.
    ///
    /// Back-compat convenience: equivalent to `get_terminal(session_id, MAIN_TERMINAL_ID)`.
    pub async fn get(&self, session_id: &str) -> Option<Arc<pty_handle::PtyHandle>> {
        self.get_terminal(session_id, MAIN_TERMINAL_ID).await
    }

    /// Start a **Bash tool** attached to `session_id`: a shell (`shell_path`, resolved from
    /// `$SHELL` at the RPC layer) in `worktree_path`, taking no inputs. Returns the new handle with
    /// a fresh `terminal_id` (never the reserved `MAIN_TERMINAL_ID`) and kind `"bash"`.
    pub async fn start_terminal(
        &self,
        session_id: &str,
        worktree_path: PathBuf,
        shell_path: &str,
        os_user: Option<&str>,
    ) -> anyhow::Result<Arc<pty_handle::PtyHandle>> {
        self.start_terminal_under_id(
            session_id,
            &uuid::Uuid::now_v7().to_string(),
            worktree_path,
            RecordedTerminal::Shell {
                shell_path: shell_path.to_string(),
            },
            os_user,
        )
        .await
    }

    /// Start an **agent terminal** attached to `session_id`: the CLI harness `kind` names (its
    /// session type, `"warp-cli"`, …) running `argv` in `worktree_path`. Returns the new handle with
    /// a fresh `terminal_id` (never the reserved `MAIN_TERMINAL_ID`) and that kind.
    pub async fn start_agent_terminal(
        &self,
        session_id: &str,
        worktree_path: PathBuf,
        kind: &str,
        argv: Vec<String>,
        os_user: Option<&str>,
    ) -> anyhow::Result<Arc<pty_handle::PtyHandle>> {
        self.start_terminal_under_id(
            session_id,
            &uuid::Uuid::now_v7().to_string(),
            worktree_path,
            RecordedTerminal::Agent {
                kind: kind.to_string(),
                argv,
            },
            os_user,
        )
        .await
    }

    /// Start a **tmux terminal** attached to `session_id`: `argv` (a tmux client attaching to, or
    /// creating, `tmux_session`) in `worktree_path`, run **as `os_user`** so it reaches that user's
    /// own tmux server. Returns the new handle with a fresh `terminal_id`, kind `"tmux"`, and
    /// `tmux_session` recorded so a listing can name it. Stopping it ends the client only, which
    /// detaches it.
    pub async fn start_tmux_terminal(
        &self,
        session_id: &str,
        worktree_path: PathBuf,
        os_user: &str,
        argv: Vec<String>,
        tmux_session: &str,
    ) -> anyhow::Result<Arc<pty_handle::PtyHandle>> {
        let terminal_id = uuid::Uuid::now_v7().to_string();
        self.spawn_tool(
            session_id,
            &terminal_id,
            TMUX_KIND,
            worktree_path,
            "",
            argv,
            Vec::new(),
            Some(os_user),
            None,
            Some(tmux_session),
        )
        .await
    }

    /// Look up a specific tool of a session by `terminal_id` (use `MAIN_TERMINAL_ID` for the
    /// `claude` terminal).
    pub async fn get_terminal(
        &self,
        session_id: &str,
        terminal_id: &str,
    ) -> Option<Arc<pty_handle::PtyHandle>> {
        self.resolve_pty_handle(session_id, terminal_id).await
    }

    /// List all running tools of a session, including the `MAIN_TERMINAL_ID` terminal.
    pub async fn list_terminals(&self, session_id: &str) -> Vec<Arc<pty_handle::PtyHandle>> {
        let ids: Vec<String> = self
            .terminals
            .read()
            .await
            .get(session_id)
            .map(|tools| tools.keys().cloned().collect())
            .unwrap_or_default();
        let mut out = Vec::new();
        for terminal_id in ids {
            if let Some(handle) = self.resolve_pty_handle(session_id, &terminal_id).await {
                out.push(handle);
            }
        }
        out
    }

    /// Every session this manager holds a live **agent** for: a resolving terminal whose kind is an
    /// agent's — the main terminal, an agent tab — or a tmux-run agent whose client ended while a
    /// detach watcher still holds it. A shell (`"bash"`) or a tmux attach (`"tmux"`) is not an
    /// agent and never makes its session live.
    ///
    /// A snapshot, for a listing to read off the async locks — see
    /// [`tddy_daemon_kernel::live_sessions`].
    pub async fn live_agent_sessions(
        &self,
    ) -> tddy_daemon_kernel_api::api::live_sessions::LiveSessions {
        let candidates: Vec<(String, Vec<String>)> = self
            .terminals
            .read()
            .await
            .iter()
            .map(|(session_id, tools)| (session_id.clone(), tools.keys().cloned().collect()))
            .collect();
        let mut live: Vec<String> = Vec::new();
        for (session_id, terminal_ids) in candidates {
            for terminal_id in terminal_ids {
                let Some(handle) = self.resolve_pty_handle(&session_id, &terminal_id).await else {
                    continue;
                };
                if terminal_id == MAIN_TERMINAL_ID || !is_non_agent_kind(&handle.kind) {
                    live.push(session_id.clone());
                    break;
                }
            }
        }
        live.extend(self.detached_watchers.read().await.watched_sessions());
        live.extend(self.process_tabs.read().await.keys().cloned());
        tddy_daemon_kernel_api::api::live_sessions::LiveSessions::of(live)
    }

    /// The sessions a detach watcher holds while it cannot ask their tmux session's location
    /// (`#live-truth` 3/5): not live — [`Self::live_agent_sessions`] leaves them out — but possibly
    /// running.
    pub async fn unreachable_agent_sessions(&self) -> Vec<String> {
        self.detached_watchers.read().await.unreachable_sessions()
    }

    /// Stop a started tool: cancel its task and remove it from the registry.
    /// Returns `true` if the tool existed. The reserved `MAIN_TERMINAL_ID` is not stoppable
    /// here (callers must reject it before calling).
    pub async fn stop_terminal(&self, session_id: &str, terminal_id: &str) -> bool {
        let task_id = {
            let mut reg = self.terminals.write().await;
            let removed = reg
                .get_mut(session_id)
                .and_then(|tools| tools.remove(terminal_id));
            if reg.get(session_id).is_some_and(|tools| tools.is_empty()) {
                reg.remove(session_id);
            }
            removed.map(|e| e.task_id)
        };

        match task_id {
            Some(id) => {
                self.task_registry.cancel_task(&id).await;
                true
            }
            None => false,
        }
    }

    /// Stop all PTY terminals belonging to `session_id`: cancel each task and remove from registry.
    ///
    /// Called when a session ends (natural exit or explicit termination) so its processes don't
    /// outlive the session. This is the per-session counterpart to [`kill_all`]. A process tab is not a
    /// terminal: its holder is asked to stop the child, and the tab leaves with the child's reported end.
    pub async fn stop_session(&self, session_id: &str) {
        self.stop_process_tab(session_id).await;
        self.forget_control(session_id).await;
        let task_ids: Vec<TaskId> = {
            let mut reg = self.terminals.write().await;
            reg.remove(session_id)
                .map(|tools| tools.into_values().map(|e| e.task_id).collect())
                .unwrap_or_default()
        };

        for task_id in task_ids {
            log::info!(
                target: "tddy_daemon::claude_cli_session",
                "stop_session: session={} task_id={} — cancelling task",
                session_id,
                task_id
            );
            self.task_registry.cancel_task(&task_id).await;
        }
    }

    /// [`Self::stop_session`] for a stop that owns the session's fate — a close: the client it
    /// cancels is never handed to a detach watcher, whether or not its tmux session can be asked,
    /// and the session's own watchers are stopped with it (`#live-truth` 1/5).
    pub async fn stop_session_unheld(&self, session_id: &str) {
        self.detached_watchers
            .write()
            .await
            .begin_unheld_stop(session_id);
        self.stop_session(session_id).await;
    }

    /// [`Self::stop_session`] for a session whose directory is about to be deleted: its terminal is
    /// not recorded again, so once this returns no recording is written into that directory.
    pub async fn stop_session_for_delete(&self, session_id: &str) {
        self.stop_session(session_id).await;
        super::capture_recorder::discard_main_recording(&self.main_recordings, session_id).await;
    }

    /// Empty the terminal index, returning every terminal's task. A tmux-run main is only a tmux
    /// *client*: stopping its task detaches the client and leaves its tmux session, and with it the
    /// agent, running (`#tmux-agent` 2/3); a tmux tab's session is the user's own and is never
    /// touched.
    async fn drain_terminals(&self) -> Vec<TaskId> {
        let mut reg = self.terminals.write().await;
        let task_ids = reg
            .values()
            .flat_map(|tools| tools.values())
            .map(|entry| entry.task_id.clone())
            .collect();
        reg.clear();
        task_ids
    }

    /// Stop every watcher of a tmux-run agent — detached and exit-hook alike — and start no more:
    /// the agents outlive the daemon, and the next daemon's re-attach watches them again.
    async fn close_tmux_watchers(&self) {
        self.detached_watchers.write().await.close();
        self.exit_hook_watched
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .close();
    }

    /// Stop all tracked PTY processes across every session: cancel each task (see
    /// [`Self::drain_terminals`]), wait up to 5 s, then SIGKILL any child PIDs that remain. Clears
    /// the terminal index on completion. A tmux-run agent's tmux session is left running.
    ///
    /// Called during daemon shutdown so that spawned `claude` / shell processes do not
    /// outlive the daemon as orphans.
    pub async fn kill_all(&self) {
        // Set before the clients are cancelled: every end they announce from here reads as the
        // shutdown's, which is not the run's end (`#live-truth` 1/5).
        self.shutting_down.store(true, Ordering::Relaxed);
        // Closed before the clients are cancelled: each cancelled tmux-run main exits as a client
        // only, and a watcher started for it now would outlive the shutdown.
        self.close_tmux_watchers().await;
        let task_ids = self.drain_terminals().await;
        if task_ids.is_empty() {
            log::debug!(
                target: "tddy_daemon::claude_cli_session",
                "kill_all: no registered sessions — nothing to terminate"
            );
            return;
        }

        let pids: Vec<u32> = {
            let mut collected = Vec::new();
            for id in &task_ids {
                if let Some(handle) = self.task_registry.get(id).await {
                    collected.extend(handle.pid_slot.lock().unwrap().iter().copied());
                    handle.cancel.cancel();
                }
            }
            collected
        };

        log::info!(
            target: "tddy_daemon::claude_cli_session",
            "kill_all: cancelling {} task(s), {} pid(s): {:?}",
            task_ids.len(),
            pids.len(),
            pids
        );

        for id in &task_ids {
            self.task_registry.cancel_task(id).await;
        }

        #[cfg(unix)]
        reap_or_kill(&pids).await;
    }
}

/// How long [`CliSessionManager::kill_all`] lets cancelled processes exit before SIGKILL.
#[cfg(unix)]
const KILL_ALL_GRACE: std::time::Duration = std::time::Duration::from_secs(5);
/// How often [`reap_or_kill`] checks whether the cancelled processes have exited.
#[cfg(unix)]
const KILL_ALL_POLL: std::time::Duration = std::time::Duration::from_millis(50);

/// Wait up to [`KILL_ALL_GRACE`] for `pids` to exit, then SIGKILL the survivors.
///
/// Polled on the async timer rather than on the blocking pool: shutdown must not queue behind
/// blocking work it does not own — on Tddy Desktop it runs on the UI thread, and a saturated pool
/// held a quit for 7 minutes (2026-11-26).
#[cfg(unix)]
async fn reap_or_kill(pids: &[u32]) {
    // The interface's process-table probes (`api::process_probe`): the same `kill(2)` semantics
    // the deletion path shares, without an edge onto the activity handling.
    let is_alive = tddy_session_activity_api::api::process_probe::is_pid_alive;
    let deadline = tokio::time::Instant::now() + KILL_ALL_GRACE;
    while tokio::time::Instant::now() < deadline && pids.iter().any(|&pid| is_alive(pid)) {
        tokio::time::sleep(KILL_ALL_POLL).await;
    }
    let still_alive: Vec<u32> = pids.iter().copied().filter(|&pid| is_alive(pid)).collect();
    if still_alive.is_empty() {
        log::info!(
            target: "tddy_daemon::claude_cli_session",
            "kill_all: all processes exited cleanly after cancel"
        );
        return;
    }
    log::warn!(
        target: "tddy_daemon::claude_cli_session",
        "kill_all: {} process(es) still alive after {:?} — sending SIGKILL: {:?}",
        still_alive.len(),
        KILL_ALL_GRACE,
        still_alive
    );
    for &pid in &still_alive {
        let _ =
            tddy_session_activity_api::api::process_probe::signal_pid(pid as i32, libc::SIGKILL);
    }
}
