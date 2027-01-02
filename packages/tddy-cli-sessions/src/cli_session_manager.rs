//! CLI session manager — spawns agent CLIs (`claude`, Cursor `agent`) in PTYs and plumbs I/O via
//! tokio channels. Shared by `claude-cli` and `cursor-cli` session types (`CliSessionManager`).
//!
//! Uses `portable-pty` so TUI agents see a controlling terminal (TTY). Without a PTY, the child
//! detects no TTY and exits immediately.
//!
//! Historical import path `claude_cli_session` re-exports this module for compatibility.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

use tddy_spawn_api::api::user_terminals::UserTerminals;
use tddy_task_api::api::{TaskId, Tasks};
use tokio::sync::{broadcast, RwLock};

use tddy_pty_api::api::{PtyRegistry, PtySpawner};

/// Reserved terminal id for the original `claude` terminal of a session.
///
/// Every terminal in a session is identified; the `claude` terminal spawned at session start is
/// always addressable under this id, while started shell terminals receive fresh unique ids.
pub const MAIN_TERMINAL_ID: &str = "main";

pub mod pty_handle;
pub use pty_handle::*;

/// The outcome of a [`CliSessionManager::claim_control`] call.
///
/// `tddy-terminal-rpc`'s own type: it is what the `ClaimTerminalControl` handler answers with, and
/// two structurally identical enums would need a converter between them that could only ever get
/// the mapping wrong in one direction.
pub use tddy_terminal_rpc_api::api::ControlClaim as ClaimOutcome;

/// Per-session control lease snapshot.
#[derive(Debug, Clone)]
pub struct ControlLeaseInfo {
    pub control_token: String,
    pub holder_screen_id: String,
}

/// Broadcast payload emitted when a session's control lease changes.
///
/// `tddy-terminal-rpc`'s own type, for the same reason as [`ClaimOutcome`] — and here it also means
/// the lease broadcast can be handed straight to that crate's `TerminalControl` port, rather than
/// through a relay task that re-broadcasts every event into a second channel of the same shape.
pub use tddy_terminal_rpc_api::api::ControlChange as ControlChangeEvent;

/// Per-terminal metadata: maps a terminal id to its backing task.
#[derive(Debug, Clone)]
struct TerminalEntry {
    task_id: TaskId,
    worktree_path: PathBuf,
    model: String,
    tmux_session: Option<String>,
    /// Supervisor socket when this terminal's child was spawned via `tddy-supervisor` (`SpawnPty`),
    /// so signals route through `SupervisorClient::signal_session` instead of in-process `kill(2)`.
    supervisor_socket: Option<PathBuf>,
}

/// `session_id → (terminal_id → TerminalEntry)`.
type TerminalIndex = Arc<RwLock<HashMap<String, HashMap<String, TerminalEntry>>>>;

/// The exit hooks not yet finished: `(session_id, terminal_id) → (task, settled)`, where `settled`
/// turns `true` once the hook of that task's run has finished.
type ExitSettlements =
    Arc<RwLock<HashMap<(String, String), (TaskId, tokio::sync::watch::Receiver<bool>)>>>;

/// Per-session control leases: `session_id → ControlLeaseInfo`.
pub(crate) type ControlRegistry = Arc<RwLock<HashMap<String, ControlLeaseInfo>>>;

/// Per-session managed-workflow wiring (kept alive for the session's lifetime): `session_id → ManagedWorkflow`.
type ManagedWorkflowRegistry =
    Arc<RwLock<HashMap<String, crate::session_toolcall::ManagedWorkflow>>>;

/// Per-session exposure of the terminal: `session_id → ExposedTerminalRecord`.
type ExposedTerminalRegistry = Arc<RwLock<HashMap<String, ExposedTerminalRecord>>>;

/// A session's terminal as remote participants see it: what it publishes about itself, and the
/// exposure serving it once one has been started.
struct ExposedTerminalRecord {
    /// The `session` block this session publishes about itself. Spawn-time knowledge — nothing on
    /// disk records which planned stack node a child materialized — so it is kept from the start
    /// rather than re-derived when the exposure is finally wanted.
    metadata: tddy_core::session_participant_metadata::SessionParticipantMetadata,
    /// The exposure, once a consumer has arrived. It ends when the room or the PTY does, so a
    /// finished one is an exposure that is no longer there.
    exposure: Option<tddy_daemon_extensions::ExposedTerminal>,
    /// Held for the whole of one reach's exposure, so reaches to **this** session queue behind
    /// each other and reaches to another session do not. The registry's own lock is held only to
    /// read and to write the record, never across the join.
    flight: Arc<tokio::sync::Mutex<()>>,
}

/// Manages PTY session tools over the [`Tasks`] port and per-session control leases.
pub struct CliSessionManager {
    /// The filesystem sessions, their terminals and their rosters go through.
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    /// The task source every terminal of every session spawns and registers on — the port the
    /// wiring hands in (the daemon's one shared registry).
    tasks: Arc<dyn Tasks>,
    pty_registry: PtyRegistry,
    /// Maps `(session_id, terminal_id)` to the backing task.
    terminals: TerminalIndex,
    /// Exclusive control lease per session.
    control: ControlRegistry,
    /// Fan-out channel for control-change events. Subscribers call [`Self::subscribe_control`].
    control_tx: broadcast::Sender<ControlChangeEvent>,
    /// Managed-workflow wiring per session — its toolcall listener + controller must outlive the
    /// spawned process, so the manager owns it and drops it when the main terminal exits.
    managed_workflows: ManagedWorkflowRegistry,
    /// What each session publishes about itself when its terminal is exposed to remote
    /// participants, and the exposure doing it once one has been started.
    ///
    /// An entry is written when a session that is *meant* to be drivable from another host starts;
    /// the exposure is added when a consumer first arrives. A session with no entry is one that is
    /// not exposed at all — which is why the entry, and not the presence
    /// of a PTY, is what decides whether anything is bridged.
    exposed_terminals: ExposedTerminalRegistry,
    /// The exit hooks of terminals spawned with one, until each has finished — what
    /// [`Self::exit_hook_settled`] waits on.
    exit_settlements: ExitSettlements,
    /// The sessions whose `main` terminal is recorded to disk, and where.
    main_recordings: capture_recorder::MainRecordings,
    /// How often a running `main` terminal is rewritten to its recording.
    recording_interval: Duration,
    /// How often a detached tmux-run agent (its client ended, its tmux session alive) is checked
    /// for being gone.
    detach_watch_interval: Duration,
    detach_watch_cap: Duration,
    /// The watchers of detached tmux-run agents: `session_id → watcher`, stopped by a re-attach.
    detached_watchers: tmux_reattach::DetachedWatchers,
    /// The exit-hook watchers of tmux-run agents. Kept apart from `detached_watchers`, which a
    /// re-attach aborts; a shutdown closes both.
    exit_hook_watched: tmux_exit_hook::ExitHookWatched,
    /// Where agent ends are announced — [`Self::agent_ends`].
    agent_end_tx: agent_end::AgentEndSender,
    /// Where main agent starts are announced — [`Self::agent_starts`].
    agent_start_tx: agent_end::AgentStartSender,
    /// The order starts and ends are announced in — [`Self::next_agent_seq`].
    agent_seq: agent_end::AgentSequence,
    /// Whether the daemon's own shutdown has cancelled its agents ([`Self::kill_all`]): the ends
    /// it causes announce [`AgentEndCause::Shutdown`], which is not the run's end.
    shutting_down: Arc<AtomicBool>,
    /// Where finished re-attach attempts are announced — [`Self::reattach_finished`].
    reattach_tx: reattach_outcome::ReattachSender,
    /// The one writer of every session's `tabs.yaml` — [`Self::tab_rosters`].
    tab_rosters: crate::tab_roster_store::TabRosterStore,
    /// The PTY-less `main` tab of each tool session — [`Self::register_process_tab`].
    process_tabs: process_tab::ProcessTabs,
    /// The sessions whose `main` is being (re)launched — [`Self::claim_main_launch`].
    main_launches: main_launch_claim::MainLaunches,
    /// The sessions the daemon is ending — [`Self::mark_main_stopping`]: each one's main exit
    /// is logged as stopped by the daemon whatever its exit status (`#hard-stop` 1/5).
    mains_stopping: MainsStopping,
    /// What opens terminals as other OS users, wired once at daemon startup: a supervised manager
    /// spawns cross-user PTYs through it instead of refusing with `CannotBecomeUser`.
    user_terminals: std::sync::RwLock<Option<Arc<dyn UserTerminals>>>,
    /// What opens this manager's own terminals — [`Self::set_pty_spawner`]. A manager with none
    /// refuses a spawn.
    ptys: std::sync::RwLock<Option<Arc<dyn PtySpawner>>>,
}

/// The sessions the daemon is ending: [`CliSessionManager::mark_main_stopping`] inserts, the
/// main's exit log takes out.
type MainsStopping = Arc<RwLock<HashSet<String>>>;

impl CliSessionManager {
    /// A standalone manager: its terminals spawn on the [`Tasks`] port's in-memory fake, which
    /// runs spawned bodies but keeps nothing across a restart. A daemon wires the shared
    /// registry with [`Self::with_tasks`] — the only production construction.
    pub fn new(fs: std::sync::Arc<dyn tddy_fs_contract::Fs>) -> Self {
        Self::with_tasks(fs, Arc::new(tddy_task_contract::MemTasks::new()))
    }

    /// Create a manager spawning on `tasks` — the task source the wiring hands in (the daemon
    /// passes its one shared registry, which the session host then takes from this manager).
    pub fn with_tasks(fs: std::sync::Arc<dyn tddy_fs_contract::Fs>, tasks: Arc<dyn Tasks>) -> Self {
        let (control_tx, _) = broadcast::channel(64);
        Self {
            fs: fs.clone(),
            tasks,
            pty_registry: PtyRegistry::new(),
            terminals: Arc::new(RwLock::new(HashMap::new())),
            control: Arc::new(RwLock::new(HashMap::new())),
            control_tx,
            managed_workflows: Arc::new(RwLock::new(HashMap::new())),
            exposed_terminals: Arc::new(RwLock::new(HashMap::new())),
            exit_settlements: Arc::new(RwLock::new(HashMap::new())),
            main_recordings: Arc::new(RwLock::new(HashMap::new())),
            recording_interval: RECORDING_INTERVAL,
            detach_watch_interval: tmux_reattach::DETACH_WATCH_INTERVAL,
            detach_watch_cap: tmux_reattach::DETACH_WATCH_MAX_INTERVAL,
            detached_watchers: tmux_reattach::DetachedWatchers::default(),
            exit_hook_watched: tmux_exit_hook::ExitHookWatched::default(),
            agent_end_tx: agent_end::agent_end_channel(),
            agent_start_tx: agent_end::agent_start_channel(),
            agent_seq: agent_end::AgentSequence::default(),
            shutting_down: Arc::new(AtomicBool::new(false)),
            reattach_tx: reattach_outcome::reattach_channel(),
            tab_rosters: crate::tab_roster_store::TabRosterStore::new(fs),
            process_tabs: process_tab::ProcessTabs::default(),
            main_launches: main_launch_claim::MainLaunches::default(),
            mains_stopping: Arc::new(RwLock::new(HashSet::new())),
            user_terminals: std::sync::RwLock::new(None),
            ptys: std::sync::RwLock::new(None),
        }
    }

    /// Wire what opens this manager's terminals, before anything is spawned on it.
    pub fn set_pty_spawner(&self, ptys: Arc<dyn PtySpawner>) {
        if let Ok(mut slot) = self.ptys.write() {
            *slot = Some(ptys);
        }
    }

    /// [`Self::set_pty_spawner`], for a manager no session host is built over.
    pub fn with_pty_spawner(self, ptys: Arc<dyn PtySpawner>) -> Self {
        self.set_pty_spawner(ptys);
        self
    }

    /// What opens this manager's terminals; a manager that was given nothing cannot spawn.
    fn pty_spawner(&self) -> anyhow::Result<Arc<dyn PtySpawner>> {
        self.ptys
            .read()
            .ok()
            .and_then(|slot| slot.clone())
            .ok_or_else(|| anyhow::anyhow!("no PTY spawner is installed in this session manager"))
    }

    /// Shared task source — PTY tools and fast tools use the same instance.
    pub fn tasks(&self) -> Arc<dyn Tasks> {
        Arc::clone(&self.tasks)
    }

    /// Wire what opens terminals as other OS users, once at daemon startup. Until then (and on
    /// unsupervised hosts) every spawn is local.
    pub fn set_user_terminals(&self, terminals: Arc<dyn UserTerminals>) {
        if let Ok(mut slot) = self.user_terminals.write() {
            *slot = Some(terminals);
        }
    }

    /// What to open `os_user`'s PTY through, and its supervisor's socket, when this manager is
    /// supervised and `os_user` differs from the daemon's own user: a same-user spawn stays local,
    /// which is also what an unwired manager does for every user.
    pub(crate) fn supervised_pty_backend_for(
        &self,
        os_user: Option<&str>,
    ) -> Option<(Arc<dyn UserTerminals>, PathBuf)> {
        let user = os_user?;
        let terminals = self.user_terminals.read().ok()?.clone()?;
        let socket = terminals.supervisor_socket()?;
        let current = tddy_daemon_kernel_privilege::EffectiveIdentity::current();
        (user != current.name).then_some((terminals, socket))
    }

    // --- terminal control lease (single-screen mutex) ---
}

mod agent_end;
pub use agent_end::{AgentEnd, AgentEndCause, AgentStart, AGENT_END_CAPACITY};

mod reattach_outcome;
pub use reattach_outcome::{ReattachFinished, ReattachOutcome, ReattachSkip, REATTACH_CAPACITY};

mod exposed_terminals;

mod control_lease;

mod terminals;

mod recorded_terminals;
pub use recorded_terminals::RecordedTerminal;

#[cfg(test)]
mod recorded_terminals_tests;

#[cfg(test)]
mod kill_all_tests;

#[cfg(test)]
mod live_agent_sessions_tests;

mod process_tab;
pub use process_tab::{ProcessTab, ProcessTabHolder, SignalRefused, TDDY_CODER_KIND};

#[cfg(test)]
mod process_tab_tests;

mod main_launch_claim;
pub use main_launch_claim::{MainLaunchClaim, MainLaunchRefusal};

mod tmux_main;

mod tmux_terminal;

pub(crate) mod tmux_reattach;
pub use crate::cli_session_manager::tmux_reattach::main_exit::classify_main_exit;
pub use crate::cli_session_manager::tmux_reattach::main_exit::MainExit;
pub use crate::tmux_location::WatchBackoff;
pub use tmux_reattach::TmuxRun;

mod tmux_exit_hook;
pub use tmux_exit_hook::exit_hook_capture;

mod relaunch;

mod launch;
pub use launch::{ClientMain, ClientTab, HarnessLaunchExtras};

mod argv;

mod pty_spawn;
pub use pty_spawn::ExitHook;

mod main_exit;

mod capture_recorder;
pub use capture_recorder::{
    main_capture_recording_path, MAIN_CAPTURE_RECORDING, RECORDING_INTERVAL,
};

// ---------------------------------------------------------------------------
// Resize escape parsing
// ---------------------------------------------------------------------------

mod pty_terminal_service;
pub use pty_terminal_service::*;

#[cfg(test)]
mod tests {
    use super::*;

    fn pid_is_alive(pid: u32) -> bool {
        // kill -0 checks existence without sending a signal; ESRCH means dead
        let ret = unsafe { libc::kill(pid as i32, 0) };
        ret == 0
    }

    fn wait_for_pid_to_die(pid: u32, timeout: std::time::Duration) -> bool {
        let start = std::time::Instant::now();
        while start.elapsed() < timeout {
            if !pid_is_alive(pid) {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        !pid_is_alive(pid)
    }

    #[tokio::test]
    #[cfg(unix)]
    async fn kill_all_terminates_registered_pty_processes() {
        let manager = CliSessionManager::new(tddy_fs_testing::disk_fs())
            .with_pty_spawner(tddy_pty_testing::a_pty_spawner());
        let worktree = tempfile::tempdir().expect("temp dir");

        let handle = manager
            .start_terminal(
                "kill-all-test-session-1",
                worktree.path().to_path_buf(),
                "/bin/sh",
                None,
            )
            .await
            .expect("start_terminal should spawn a PTY process");
        let pid = handle.pid;

        assert!(pid_is_alive(pid), "process should be alive before kill_all");

        manager.kill_all().await;

        assert!(
            wait_for_pid_to_die(pid, std::time::Duration::from_secs(5)),
            "process pid={pid} should be dead after kill_all"
        );
    }

    /// kill_all kills all sessions when multiple are tracked simultaneously.
    ///
    /// AC: Every PID in every registered session is dead after kill_all().
    #[tokio::test]
    #[cfg(unix)]
    async fn kill_all_terminates_all_sessions() {
        let manager = CliSessionManager::new(tddy_fs_testing::disk_fs())
            .with_pty_spawner(tddy_pty_testing::a_pty_spawner());
        let worktree = tempfile::tempdir().expect("temp dir");
        let mut pids = Vec::new();

        for i in 0..3 {
            let session_id = format!("kill-all-multi-{i}");
            let handle = manager
                .start_terminal(&session_id, worktree.path().to_path_buf(), "/bin/sh", None)
                .await
                .expect("start_terminal should succeed");
            pids.push(handle.pid);
        }

        for &pid in &pids {
            assert!(
                pid_is_alive(pid),
                "pid {pid} should be alive before kill_all"
            );
        }

        manager.kill_all().await;

        for &pid in &pids {
            assert!(
                wait_for_pid_to_die(pid, std::time::Duration::from_secs(5)),
                "pid {pid} should be dead after kill_all"
            );
        }
    }

    /// kill_all empties the registry so subsequent lookups return nothing.
    ///
    /// AC: list_terminals returns empty for all sessions after kill_all().
    #[tokio::test]
    #[cfg(unix)]
    async fn kill_all_clears_the_registry() {
        let manager = CliSessionManager::new(tddy_fs_testing::disk_fs())
            .with_pty_spawner(tddy_pty_testing::a_pty_spawner());
        let worktree = tempfile::tempdir().expect("temp dir");

        manager
            .start_terminal(
                "registry-clear-a",
                worktree.path().to_path_buf(),
                "/bin/sh",
                None,
            )
            .await
            .expect("start session a");
        manager
            .start_terminal(
                "registry-clear-b",
                worktree.path().to_path_buf(),
                "/bin/sh",
                None,
            )
            .await
            .expect("start session b");

        assert!(
            !manager.list_terminals("registry-clear-a").await.is_empty(),
            "session-a should have terminals before kill_all"
        );

        manager.kill_all().await;

        assert!(
            manager.list_terminals("registry-clear-a").await.is_empty(),
            "session-a should have no terminals after kill_all"
        );
        assert!(
            manager.list_terminals("registry-clear-b").await.is_empty(),
            "session-b should have no terminals after kill_all"
        );
    }

    /// kill_all on an empty manager is safe and does not panic.
    ///
    /// AC: No panic or error on a freshly constructed manager.
    #[tokio::test]
    async fn kill_all_is_safe_on_empty_manager() {
        let manager = CliSessionManager::new(tddy_fs_testing::disk_fs())
            .with_pty_spawner(tddy_pty_testing::a_pty_spawner());
        manager.kill_all().await; // must not panic
    }

    /// When the tool binary cannot be spawned, the caller must see the real reason (e.g. the
    /// `spawn failed: …` from portable_pty), not a generic PTY-plumbing message. Regression for
    /// the masked "PTY runtime did not signal ready" error that hid a missing-binary failure.
    #[tokio::test]
    #[cfg(unix)]
    async fn surfaces_the_underlying_reason_when_the_binary_cannot_be_spawned() {
        // Given
        let manager = CliSessionManager::new(tddy_fs_testing::disk_fs())
            .with_pty_spawner(tddy_pty_testing::a_pty_spawner());
        let worktree = tempfile::tempdir().expect("temp dir");

        // When
        let result = manager
            .start_terminal(
                "spawn-failure-session",
                worktree.path().to_path_buf(),
                "/nonexistent/definitely-not-a-real-binary",
                None,
            )
            .await;

        // Then
        let message = result
            .err()
            .map(|e| e.to_string())
            .expect("spawning a missing binary must fail");
        assert!(
            message.contains("spawn failed"),
            "error should surface the real spawn failure, was: {message}"
        );
    }

    /// A session pinned to an OS user that cannot be resolved must fail loudly, naming the user —
    /// never silently spawn under the daemon's own identity (which would defeat multi-user
    /// isolation on a root daemon).
    #[tokio::test]
    #[cfg(unix)]
    async fn fails_to_start_when_the_os_user_cannot_be_resolved() {
        // Given a manager and a session pinned to a user that does not exist on this host
        let manager = CliSessionManager::new(tddy_fs_testing::disk_fs())
            .with_pty_spawner(tddy_pty_testing::a_pty_spawner());
        let worktree = tempfile::tempdir().expect("temp dir");

        // When starting the session as that unresolvable user
        let result = manager
            .start_with_options(
                "unknown-os-user-session",
                worktree.path().to_path_buf(),
                "some-model",
                vec!["/bin/sh".to_string()],
                "agent-cli",
                None,
                None,
                Vec::new(),
                Vec::new(),
                Some("nyxzzz-nonexistent-user"),
            )
            .await;

        // Then the start fails and the error names the unresolvable user
        let message = result
            .err()
            .map(|e| e.to_string())
            .expect("start must fail for an unresolvable os_user");
        assert!(
            message.contains("nyxzzz-nonexistent-user"),
            "error should name the unresolvable os_user, was: {message}"
        );
    }

    /// The generic "did not signal ready" plumbing message must never stand in for a concrete
    /// spawn failure — otherwise operators cannot tell a missing binary from a hung runtime.
    #[tokio::test]
    #[cfg(unix)]
    async fn does_not_mask_a_spawn_failure_as_a_ready_timeout() {
        // Given
        let manager = CliSessionManager::new(tddy_fs_testing::disk_fs())
            .with_pty_spawner(tddy_pty_testing::a_pty_spawner());
        let worktree = tempfile::tempdir().expect("temp dir");

        // When
        let result = manager
            .start_terminal(
                "spawn-mask-session",
                worktree.path().to_path_buf(),
                "/nonexistent/definitely-not-a-real-binary",
                None,
            )
            .await;

        // Then
        let message = result
            .err()
            .map(|e| e.to_string())
            .expect("spawning a missing binary must fail");
        assert!(
            !message.contains("did not signal ready"),
            "a spawn failure must not be reported as a ready-signal timeout, was: {message}"
        );
    }
}
