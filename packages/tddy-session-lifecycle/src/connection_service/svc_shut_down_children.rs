//! What a daemon shuts down when it is asked to stop.
//!
//! One named seam rather than an inline closure in `tddy-daemon`'s signal handler, because a
//! shutdown that reaches only some of a process's children is indistinguishable, from the outside,
//! from one that reached all of them — which is how the workspace jails came to be missed entirely
//! (`docs/dev/todo/2026-09-15-the-daemon-orphans-its-sandbox-children-on-shutdown.md`).

use super::DaemonSessionHost;

impl DaemonSessionHost {
    /// Stop every child process this daemon spawned that must not outlive it.
    ///
    /// The named seam `tddy-daemon`'s SIGTERM handler drives. It used to be an inline closure
    /// reaching `cli_sessions.kill_all()` and the index daemon only, so a workspace jail — a
    /// `tddy-sandbox-runner` this daemon started and is the only holder of — survived the daemon
    /// that spawned it
    /// (`docs/dev/todo/2026-09-15-the-daemon-orphans-its-sandbox-children-on-shutdown.md`).
    ///
    /// Scoped to what this host *holds*: the CLI sessions, the sessions' jails (main and tab) and the workspace jails. The index
    /// daemon belongs to the runtime, which stops it beside this call. The crash-detector and
    /// restart-policy half of that entry stays open.
    ///
    /// Then it stops serving the agent-tool sockets this host bound, which a daemon that exits
    /// leaves nobody listening on — last, so an agent still reporting while its session or jail is
    /// being stopped is still answered.
    pub async fn shut_down_children(&self) {
        // First the termination phase: every agent that dies with the daemon gets its SIGTERM
        // and its grace (`#hard-stop` 3/5). Everything below runs after, unchanged — `kill_all`
        // then finds dead children and returns quickly.
        self.begin_shutdown_terminations().await.wait_all().await;
        self.shut_down_the_rest().await;
    }

    /// Everything [`shut_down_children`](Self::shut_down_children) does once its shutdown
    /// terminations have all ended (`#hard-stop` 5/5: the desktop quit runs the terminations
    /// itself so it can report them, then finishes the shutdown through this).
    pub async fn shut_down_the_rest(&self) {
        self.cli_manager.kill_all().await;
        let main_jails = self.sandbox_manager.stop_all().await;
        if !main_jails.is_empty() {
            log::info!(
                "shutdown: stopped {} sandbox jail(s) of sessions: {main_jails:?}",
                main_jails.len()
            );
        }
        let tab_jails = self.registries.tab_jails.stop_all().await;
        if !tab_jails.is_empty() {
            log::info!(
                "shutdown: stopped {} tab jail(s): {tab_jails:?}",
                tab_jails.len()
            );
        }
        let stopped = self.workspace_sandboxes.stop_all().await;
        if !stopped.is_empty() {
            log::info!(
                "shutdown: stopped {} workspace jail(s): {stopped:?}",
                stopped.len()
            );
        }
        self.agent_tool_sockets.stop_serving();
    }
}
