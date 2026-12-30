//! Re-attaching a session's main terminal to the tmux session its agent runs in, and telling a
//! tmux client ending from the agent ending (`#tmux-agent` 2/3).

pub(crate) mod main_exit;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::RwLock;

use super::{
    pty_handle, CliSessionManager, ExposedTerminalRegistry, ManagedWorkflowRegistry, TerminalIndex,
    MAIN_TERMINAL_ID,
};
#[cfg(test)]
use crate::tmux_location::HostTmux;
use crate::tmux_location::{SharedTmuxLocation, WatchBackoff};
use main_exit::FirstHold;

/// How often a detached tmux-run agent is checked for being gone.
pub const DETACH_WATCH_INTERVAL: Duration = Duration::from_secs(10);

/// The longest a watcher waits between probes while its location cannot be asked (D4).
pub const DETACH_WATCH_MAX_INTERVAL: Duration = Duration::from_secs(300);

/// The watchers of detached tmux-run agents, by session and terminal.
pub(crate) type DetachedWatchers = Arc<RwLock<Watchers>>;

/// The running watchers, and whether new ones may start: a manager that has shut down
/// ([`CliSessionManager::kill_all`]) starts none.
#[derive(Default)]
pub(crate) struct Watchers {
    closed: bool,
    /// The sessions a stop that owns their fate — a close — is stopping without a hold
    /// ([`CliSessionManager::stop_session_unheld`]): no watcher starts for their cancelled
    /// clients, and their existing watchers are stopped with the stop. A main registering for a
    /// session again takes its name off it.
    unheld: std::collections::HashSet<String>,
    /// `session_id → (terminal_id → watcher)`: a session's main and each of its tmux-wrapped tabs
    /// are watched on their own.
    by_session: HashMap<String, HashMap<String, tokio::task::AbortHandle>>,
    /// `(session_id, terminal_id)` of the tmux clients that just ended and whose agent has not yet
    /// been told apart from the client: held, so the session is never between its terminal and its
    /// watcher.
    settling: std::collections::HashSet<(String, String)>,
    /// `(session_id, terminal_id)` a watcher holds live: its last probe found the agent's tmux
    /// session alive.
    held: std::collections::HashSet<(String, String)>,
    /// `(session_id, terminal_id)` a watcher holds while it cannot ask its location
    /// (`#live-truth` 3/5): never live, but possibly running — the agent may run where nobody can
    /// tell. There is no release back into live: a target that answers alive moves the session to
    /// `held` within one probe.
    unreachable: std::collections::HashSet<(String, String)>,
}

impl Watchers {
    /// Stop the watcher of `session_id`'s terminal `terminal_id`, if one runs.
    pub(crate) fn stop(&mut self, session_id: &str, terminal_id: &str) {
        self.held
            .remove(&(session_id.to_string(), terminal_id.to_string()));
        self.unreachable
            .remove(&(session_id.to_string(), terminal_id.to_string()));
        let Some(terminals) = self.by_session.get_mut(session_id) else {
            return;
        };
        if let Some(watcher) = terminals.remove(terminal_id) {
            watcher.abort();
        }
        if terminals.is_empty() {
            self.by_session.remove(session_id);
        }
    }

    /// The sessions whose detached agent a watcher still holds live.
    pub(crate) fn watched_sessions(&self) -> Vec<String> {
        self.held
            .iter()
            .chain(self.settling.iter())
            .map(|(session_id, _)| session_id.clone())
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .collect()
    }

    /// The sessions a watcher holds while it cannot ask their location (`#live-truth` 3/5).
    pub(crate) fn unreachable_sessions(&self) -> Vec<String> {
        self.unreachable
            .iter()
            .map(|(session_id, _)| session_id.clone())
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .collect()
    }

    /// Stop every watcher of `session_id` — its main's and each watched tab's — and release
    /// their holds: a stop that owns the session's fate leaves nothing holding it.
    pub(crate) fn stop_all_of(&mut self, session_id: &str) {
        self.held.retain(|(held, _)| held != session_id);
        self.unreachable.retain(|(held, _)| held != session_id);
        if let Some(terminals) = self.by_session.remove(session_id) {
            for (_, watcher) in terminals {
                watcher.abort();
            }
        }
    }

    /// Mark `session_id` as being stopped without a hold, and stop its watchers with it: the
    /// mark is what refuses a watcher for the clients the stop then cancels.
    pub(crate) fn begin_unheld_stop(&mut self, session_id: &str) {
        self.unheld.insert(session_id.to_string());
        self.stop_all_of(session_id);
    }

    /// `session_id`'s run is registered again: a later stop of its clients holds them again.
    pub(crate) fn end_unheld_stop(&mut self, session_id: &str) {
        self.unheld.remove(session_id);
    }

    /// Stop every watcher and refuse new ones.
    pub(crate) fn close(&mut self) {
        self.closed = true;
        self.held.clear();
        self.unreachable.clear();
        for (_, terminals) in self.by_session.drain() {
            for (_, watcher) in terminals {
                watcher.abort();
            }
        }
    }
}

/// What a watcher of a detached agent reads and cleans up: the manager's shared state, cloned.
#[derive(Clone)]
pub(crate) struct DetachWatch {
    terminals: TerminalIndex,
    managed_workflows: ManagedWorkflowRegistry,
    exposed_terminals: ExposedTerminalRegistry,
    watchers: DetachedWatchers,
    /// The terminal this watch is for: the session's main unless [`Self::for_terminal`] says
    /// otherwise.
    terminal_id: String,
    interval: Duration,
    watch_cap: Duration,
    /// Where an agent end is announced — read by both announcing sites: a main ending with its
    /// agent (`main_ended`) and a detached agent whose tmux session is gone (`start`).
    agent_ends: super::agent_end::AgentEndSender,
    /// The manager's announcement order, which each end takes a number from when observed.
    pub(super) agent_seq: super::agent_end::AgentSequence,
    /// The control leases, so an ended agent's session is left uncontrolled.
    control: super::ControlRegistry,
}

impl DetachWatch {
    /// The same watch, for the terminal `terminal_id` of the session instead of its main. A tab's
    /// agent ending is not the session's agent ending, so a tab's watch drops no session state.
    pub(crate) fn for_terminal(mut self, terminal_id: &str) -> Self {
        self.terminal_id = terminal_id.to_string();
        self
    }

    /// Watch the tmux session `session` of `os_user`, which holds `session_id`'s agent, until it is
    /// gone or the terminal is registered for the session again. When it is gone a main's managed
    /// workflow (its toolcall socket) and exposure are dropped — the cleanup a main exiting with its
    /// agent runs. A watcher already running for the terminal is replaced. Nothing starts once the
    /// manager has shut down.
    pub(crate) async fn start(
        self,
        session_id: String,
        session: String,
        location: SharedTmuxLocation,
        os_user: String,
    ) {
        self.start_holding(
            FirstHold::Unreachable,
            session_id,
            session,
            location,
            os_user,
        )
        .await;
    }

    /// [`Self::start`], holding the session as `first` says until the watcher's first probe.
    async fn start_holding(
        self,
        first: FirstHold,
        session_id: String,
        session: String,
        location: SharedTmuxLocation,
        os_user: String,
    ) {
        let key = session_id.clone();
        let terminal_id = self.terminal_id.clone();
        let watchers = Arc::clone(&self.watchers);
        // Held across the spawn, so a concurrent `close` either sees this watcher or stops it first.
        let mut registry = watchers.write().await;
        if registry.closed || registry.unheld.contains(&key) {
            return;
        }
        registry.stop(&key, &terminal_id);
        // A watcher handed an agent nothing has answered for begins unable to say whether it
        // lives: until its first probe answers, the session is unreachable, never live
        // (`#live-truth` 3/5). One handed an agent that was just found alive holds it live from
        // the start, so no listing between the two finds it otherwise.
        let holds = match first {
            FirstHold::Live => &mut registry.held,
            FirstHold::Unreachable => &mut registry.unreachable,
        };
        holds.insert((key.clone(), terminal_id.clone()));
        let watcher = tokio::spawn(self.watch_until_gone(session_id, session, location, os_user));
        registry
            .by_session
            .entry(key)
            .or_default()
            .insert(terminal_id, watcher.abort_handle());
    }

    /// The watcher [`Self::start`] spawns: probe `session` at the backoff's cadence until it is
    /// gone — and clean up — or the terminal is registered again. A location that cannot be
    /// asked tears nothing down and releases nothing: the session stays unreachable for as long
    /// as the unreachability lasts, however long that is (`#live-truth` 3/5 — "cannot be asked"
    /// is never live), and keeps probing, so a target that answers alive moves the session to
    /// live within one probe.
    async fn watch_until_gone(
        self,
        session_id: String,
        session: String,
        location: SharedTmuxLocation,
        os_user: String,
    ) {
        let mut backoff = WatchBackoff::with_limits(self.interval, self.watch_cap);
        let mut last_logged_reason: Option<String> = None;
        loop {
            tokio::time::sleep(backoff.delay()).await;
            if self.terminal_is_registered(&session_id).await {
                let mut registry = self.watchers.write().await;
                registry
                    .held
                    .remove(&(session_id.clone(), self.terminal_id.clone()));
                registry
                    .unreachable
                    .remove(&(session_id.clone(), self.terminal_id.clone()));
                return;
            }
            match location.session_lives(&session).await {
                Ok(true) => {
                    last_logged_reason = None;
                    backoff.on_alive();
                    let mut registry = self.watchers.write().await;
                    registry
                        .unreachable
                        .remove(&(session_id.clone(), self.terminal_id.clone()));
                    registry
                        .held
                        .insert((session_id.clone(), self.terminal_id.clone()));
                }
                Ok(false) => {
                    log::info!(
                        target: "tddy_daemon::claude_cli_session",
                        "the agent of detached session {session_id} ended (tmux session {session:?} is gone): cleaning up"
                    );
                    self.detached_agent_ended(&session_id, &os_user).await;
                    let mut registry = self.watchers.write().await;
                    registry
                        .held
                        .remove(&(session_id.clone(), self.terminal_id.clone()));
                    registry
                        .unreachable
                        .remove(&(session_id.clone(), self.terminal_id.clone()));
                    return;
                }
                Err(error) => {
                    if last_logged_reason.as_deref() != Some(error.reason.as_str()) {
                        log::warn!(
                            target: "tddy_daemon::claude_cli_session",
                            "could not tell whether tmux session {session:?} is alive at {}: {error}",
                            location.describe()
                        );
                        last_logged_reason = Some(error.reason.clone());
                    }
                    if error.terminal {
                        backoff.on_terminal_unreachable();
                    } else {
                        backoff.on_unreachable();
                    }
                    let mut registry = self.watchers.write().await;
                    registry
                        .held
                        .remove(&(session_id.clone(), self.terminal_id.clone()));
                    registry
                        .unreachable
                        .insert((session_id.clone(), self.terminal_id.clone()));
                }
            }
        }
    }

    /// Whether this watch's terminal is registered for `session_id` again.
    async fn terminal_is_registered(&self, session_id: &str) -> bool {
        self.terminals
            .read()
            .await
            .get(session_id)
            .is_some_and(|tools| tools.contains_key(&self.terminal_id))
    }

    /// What a detached agent's tmux session going away leaves. Only the main's agent is the
    /// session's: a tab's ending leaves the main's workflow and exposure, and announces nothing.
    async fn detached_agent_ended(&self, session_id: &str, os_user: &str) {
        if self.terminal_id != MAIN_TERMINAL_ID {
            return;
        }
        let seq = self.agent_seq.next();
        self.drop_agent_state(session_id).await;
        // Nothing saw the agent's process exit, so its end has no code.
        let _ = self.agent_ends.send(super::AgentEnd {
            seq,
            session_id: session_id.to_string(),
            os_user: Some(os_user.to_string()),
            outcome: "exit code unknown".to_string(),
            exit_code: None,
            cause: super::AgentEndCause::Exited,
        });
    }

    /// What a main terminal's end leaves of its session, by how it ended.
    ///
    /// The agent ending ends the session: its managed workflow is dropped so the per-session
    /// toolcall listener socket is cleaned up, and its exposure to LiveKit is forgotten — there is
    /// no terminal left to bridge, and an entry nobody removes would keep a dead session's block
    /// waiting for a consumer that could only find an empty PTY. A tmux client that ended while its
    /// agent lives keeps both, since its agent still serves them; nothing else will notice when that
    /// agent ends, so a watcher does, and runs the same cleanup then. An agent that ended is
    /// announced (`end`, built by the caller from the main's status) once the cleanup has run.
    pub(crate) async fn main_ended(
        self,
        session_id: String,
        exit: MainExit,
        end: Option<super::AgentEnd>,
    ) {
        match exit {
            MainExit::AgentEnded => {
                self.drop_agent_state(&session_id).await;
                if let Some(end) = end {
                    let _ = self.agent_ends.send(end);
                }
            }
            // The watcher took the session over before the terminal left the index
            // ([`Self::hold_detached_agent`]).
            MainExit::ClientOnly => {}
        }
    }

    /// Hold `session_id` from the moment its tmux client ended until [`Self::settled`]: whether the
    /// agent ended with its client is only known after a probe, and the session stays live until
    /// then. A session being stopped without a hold — a close — is held by nothing, not even for
    /// the probe (`#live-truth` 1/5).
    pub(crate) async fn settling(&self, session_id: &str) {
        if self.watchers.read().await.unheld.contains(session_id) {
            return;
        }
        log::debug!(
            target: "tddy_cli_sessions::reattach",
            "{session_id}: tmux client ended; holding the session while its agent is probed"
        );
        self.watchers
            .write()
            .await
            .settling
            .insert((session_id.to_string(), self.terminal_id.clone()));
    }

    /// Release the hold [`Self::settling`] took: the session is held by a watcher or not at all.
    pub(crate) async fn settled(&self, session_id: &str, main_exit: Option<MainExit>) {
        self.watchers
            .write()
            .await
            .settling
            .remove(&(session_id.to_string(), self.terminal_id.clone()));
        log::debug!(
            target: "tddy_cli_sessions::reattach",
            "{session_id}: settled as {main_exit:?}"
        );
    }

    /// Hand a session whose tmux client ended while its agent lives to a detach watcher. Called
    /// **before** the client's terminal leaves the index, so the session is held by the terminal or
    /// by the watcher at every moment — a listing never finds it held by neither.
    pub(crate) async fn hold_detached_agent(
        self,
        session_id: String,
        tmux_run: TmuxRun,
        first: FirstHold,
    ) {
        match (tmux_run.session, tmux_run.location, tmux_run.os_user) {
            (Some(session), Some(location), Some(os_user)) => {
                log::debug!(
                    target: "tddy_cli_sessions::reattach",
                    "{session_id}: client ended, agent alive in tmux session {session}; watcher takes over"
                );
                self.start_holding(first, session_id, session, location, os_user)
                    .await;
            }
            _ => log::debug!(
                target: "tddy_cli_sessions::reattach",
                "{session_id}: client ended but the run names no tmux session or location; no watcher"
            ),
        }
    }

    /// The cleanup of a session whose agent ended: its managed workflow, its exposure and its
    /// control lease.
    async fn drop_agent_state(&self, session_id: &str) {
        self.managed_workflows.write().await.remove(session_id);
        self.exposed_terminals.write().await.remove(session_id);
        self.control.write().await.remove(session_id);
    }
}

/// The tmux session a terminal is a client of, where it lives, and the OS user it runs as — all
/// `None` for a terminal that is not a tmux client.
#[derive(Clone)]
pub struct TmuxRun {
    session: Option<String>,
    os_user: Option<String>,
    location: Option<SharedTmuxLocation>,
}

pub use crate::cli_session_manager::tmux_reattach::main_exit::MainExit;

impl CliSessionManager {
    /// The same manager, checking a detached tmux-run agent for being gone every `interval` instead
    /// of [`DETACH_WATCH_INTERVAL`].
    #[must_use]
    pub fn with_detach_watch_interval(mut self, interval: Duration) -> Self {
        self.detach_watch_interval = interval;
        self
    }

    /// The same manager, with the detach watcher's backoff cap and unreachable grace (D4). The
    /// grace is accepted and unused since `#live-truth` 3/5: an unreachable hold is never
    /// released back into live, so there is no grace to spend.
    #[must_use]
    pub fn with_detach_watch_backoff(
        mut self,
        interval: Duration,
        cap: Duration,
        _grace: Duration,
    ) -> Self {
        self.detach_watch_interval = interval;
        self.detach_watch_cap = cap;
        self
    }

    /// Hold `session_id`'s terminal `terminal_id` live with a detach watcher probing
    /// `tmux_session` at `location`, in its unreachable state from the start: the startup
    /// re-attach hands a target it could not reach to this watcher (`#target-reconnect` 3/3,
    /// D5), which keeps probing on its backoff cadence without ending the agent.
    pub async fn watch_detached(
        &self,
        session_id: &str,
        terminal_id: &str,
        tmux_session: &str,
        location: SharedTmuxLocation,
        os_user: &str,
    ) {
        self.detach_watch()
            .for_terminal(terminal_id)
            .start(
                session_id.to_string(),
                tmux_session.to_string(),
                location,
                os_user.to_string(),
            )
            .await;
    }

    pub(crate) fn detach_watch(&self) -> DetachWatch {
        DetachWatch {
            terminals: Arc::clone(&self.terminals),
            managed_workflows: Arc::clone(&self.managed_workflows),
            exposed_terminals: Arc::clone(&self.exposed_terminals),
            watchers: Arc::clone(&self.detached_watchers),
            terminal_id: MAIN_TERMINAL_ID.to_string(),
            interval: self.detach_watch_interval,
            watch_cap: self.detach_watch_cap,
            agent_ends: self.agent_end_tx.clone(),
            agent_seq: self.agent_seq.clone(),
            control: Arc::clone(&self.control),
        }
    }

    /// Whether `session_id` has a managed workflow registered with this manager: its toolcall
    /// socket is bound by this daemon.
    pub async fn has_managed_workflow(&self, session_id: &str) -> bool {
        self.managed_workflows.read().await.contains_key(session_id)
    }

    /// Re-attach `session_id`'s main terminal to the live tmux session `name`: what
    /// [`attach_main_to_tmux`](Self::attach_main_to_tmux) does. Returns the main handle.
    ///
    /// A main already attached to `name` is returned as it is, so a second resume of a live session
    /// does not add a second client. The agent is not touched.
    ///
    /// The caller registers the main recording, as it does after a start (the recording path is the
    /// caller's to name, not this manager's). The exposure record is not re-registered here: a
    /// client's exit in this daemon keeps it (see [`classify_main_exit`]), and a restarted daemon has
    /// no record to re-register from.
    pub async fn reattach_main(
        &self,
        session_id: &str,
        os_user: &str,
        name: &str,
        worktree: PathBuf,
        kind: &str,
    ) -> anyhow::Result<Arc<pty_handle::PtyHandle>> {
        self.reattach_terminal(session_id, MAIN_TERMINAL_ID, kind, worktree, os_user, name)
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_manager_that_shut_down_starts_no_watcher_for_a_detached_agent() {
        // Given a manager that has shut down
        let manager = CliSessionManager::new(tddy_fs_testing::disk_fs());
        manager.kill_all().await;

        // When a main cancelled by that shutdown exits as a client only
        manager
            .detach_watch()
            .start(
                "session-1".into(),
                "tddy-session".into(),
                Arc::new(HostTmux::new("user")),
                "user".into(),
            )
            .await;

        // Then no watcher outlives the shutdown
        assert!(manager.detached_watchers.read().await.by_session.is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn a_location_reporting_gone_ends_the_detached_agent() {
        use crate::tmux_location::FakeTmuxLocation;
        // Given a watcher over a location whose tmux session is gone
        let manager = CliSessionManager::new(tddy_fs_testing::disk_fs())
            .with_detach_watch_interval(Duration::from_millis(10));
        let mut ends = manager.agent_ends();
        let fake = std::sync::Arc::new(FakeTmuxLocation::new(&[]));
        manager
            .detach_watch()
            .start(
                "session-1".into(),
                "tddy-session".into(),
                fake,
                "user".into(),
            )
            .await;

        // Then the watcher announces the agent end with no exit code
        let end = tokio::time::timeout(Duration::from_secs(5), ends.recv())
            .await
            .expect("the detached agent's end was announced")
            .expect("channel open");
        assert_eq!(end.session_id, "session-1");
        assert_eq!(end.os_user.as_deref(), Some("user"));
        assert_eq!(end.exit_code, None);

        // And the watcher no longer holds the session live
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(!manager
            .detached_watchers
            .read()
            .await
            .watched_sessions()
            .contains(&"session-1".to_string()));
    }

    #[tokio::test(start_paused = true)]
    async fn unreachability_never_releases_into_live() {
        use crate::tmux_location::FakeTmuxLocation;
        // Given a watcher whose location cannot be asked
        let manager = CliSessionManager::new(tddy_fs_testing::disk_fs()).with_detach_watch_backoff(
            Duration::from_millis(10),
            Duration::from_millis(20),
            Duration::from_millis(60),
        );
        let mut ends = manager.agent_ends();
        let fake = std::sync::Arc::new(FakeTmuxLocation::new(&["tddy-session"]));
        fake.set_reachable(false);
        manager
            .detach_watch()
            .start(
                "session-1".into(),
                "tddy-session".into(),
                fake.clone(),
                "user".into(),
            )
            .await;

        // When the unreachability lasts far past any grace
        tokio::time::sleep(Duration::from_millis(300)).await;

        // Then the session is still held — unreachable, never live — no agent end is announced,
        // and probing continues
        assert!(manager
            .detached_watchers
            .read()
            .await
            .unreachable_sessions()
            .contains(&"session-1".to_string()));
        assert!(!manager
            .detached_watchers
            .read()
            .await
            .watched_sessions()
            .contains(&"session-1".to_string()));
        assert!(tokio::time::timeout(Duration::from_millis(50), ends.recv())
            .await
            .is_err());
        let probes = fake.probe_count();
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(fake.probe_count() > probes, "the watcher keeps probing");
    }

    #[tokio::test(start_paused = true)]
    async fn a_watcher_backs_off_while_its_location_is_unreachable() {
        use crate::tmux_location::FakeTmuxLocation;
        // Given a watcher whose location cannot be asked (base 20 ms, cap 50 ms)
        let manager = CliSessionManager::new(tddy_fs_testing::disk_fs()).with_detach_watch_backoff(
            Duration::from_millis(20),
            Duration::from_millis(50),
            Duration::from_secs(60),
        );
        let fake = std::sync::Arc::new(FakeTmuxLocation::new(&["tddy-session"]));
        fake.set_reachable(false);

        // When it is started and probes on tokio's paused clock, where the gaps are exact
        let started = tokio::time::Instant::now();
        manager
            .detach_watch()
            .start(
                "session-1".into(),
                "tddy-session".into(),
                fake.clone(),
                "user".into(),
            )
            .await;
        tokio::time::sleep(Duration::from_millis(400)).await;
        let instants = fake.probe_instants();
        assert!(instants.len() >= 4, "probes: {}", instants.len());
        let gaps: Vec<Duration> = instants.windows(2).map(|pair| pair[1] - pair[0]).collect();

        // Then the cadence is exactly the backoff's promise: the first probe one base interval
        // (20 ms) after the start, the next gap the doubled base (40 ms), then the 50 ms cap —
        // reached and held from the third gap on
        assert_eq!(
            instants[0] - started,
            Duration::from_millis(20),
            "the first probe is one base interval after the start"
        );
        assert_eq!(
            gaps.first(),
            Some(&Duration::from_millis(40)),
            "the first gap is the base interval doubled: {gaps:?}"
        );
        assert_eq!(
            gaps.get(1),
            Some(&Duration::from_millis(50)),
            "the second gap has reached the cap: {gaps:?}"
        );
        let cap_reached_and_held = gaps
            .iter()
            .skip(1)
            .all(|gap| *gap == Duration::from_millis(50));
        assert!(
            cap_reached_and_held,
            "the cap is reached and held: {gaps:?}"
        );
        manager.kill_all().await;
    }

    #[tokio::test]
    async fn a_client_that_ends_while_its_agent_lives_leaves_the_session_live_at_once() {
        use crate::cli_session_manager::tmux_reattach::main_exit::classify_ended_main;
        use crate::tmux_location::FakeTmuxLocation;
        // Given an ended tmux client whose agent answers alive, and a watcher whose first probe
        // is an hour away
        let manager = CliSessionManager::new(tddy_fs_testing::disk_fs())
            .with_detach_watch_interval(Duration::from_secs(3600));
        let fake = std::sync::Arc::new(FakeTmuxLocation::new(&["tddy-session"]));
        let run = TmuxRun::with_location(Some("tddy-session"), Some("user"), Some(fake));
        let (_, first) = classify_ended_main(run.clone()).await;

        // When the session is handed to a watcher
        manager
            .detach_watch()
            .hold_detached_agent("session-1".into(), run, first)
            .await;

        // Then it is live before the watcher has probed
        assert!(manager
            .detached_watchers
            .read()
            .await
            .watched_sessions()
            .contains(&"session-1".to_string()));
        manager.kill_all().await;
    }

    #[tokio::test]
    async fn a_running_manager_registers_a_watcher_for_a_detached_agent() {
        // Given a running manager
        let manager = CliSessionManager::new(tddy_fs_testing::disk_fs());

        // When a tmux-run main exits as a client only
        manager
            .detach_watch()
            .start(
                "session-1".into(),
                "tddy-session".into(),
                Arc::new(HostTmux::new("user")),
                "user".into(),
            )
            .await;

        // Then a watcher is registered for its session
        assert!(manager
            .detached_watchers
            .read()
            .await
            .by_session
            .contains_key("session-1"));
    }
}
