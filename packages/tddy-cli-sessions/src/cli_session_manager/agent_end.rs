//! The end of a session's agent, announced to whoever subscribed (`#activity-wake` 1/3).
//!
//! A main terminal ending is not always its agent ending: a tmux client can end while its agent
//! lives on in the tmux session. So the announcement is made where the manager *knows* the agent
//! is gone — a main classified [`MainExit::AgentEnded`](super::MainExit::AgentEnded), and a
//! detached agent whose tmux session the watcher found gone — and nowhere else. A tab never
//! announces.
//!
//! The daemon turns each [`AgentEnd`] into a session notification; this crate knows nothing of
//! notifications.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use tddy_task_api::api::TaskStatus;
use tokio::sync::broadcast;

use super::tmux_reattach::TmuxRun;
use super::CliSessionManager;

/// How many unread ends a subscriber may fall behind by before it misses some. Agent ends are rare
/// — one per session stop — so this is far past any burst a host produces; a subscriber that lags
/// anyway is told how many it missed (`RecvError::Lagged`).
pub const AGENT_END_CAPACITY: usize = 256;

/// One session's agent having ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentEnd {
    pub session_id: String,
    /// The OS user the agent ran as; `None` when it ran as the daemon's own user.
    pub os_user: Option<String>,
    /// How it ended, worded as the `main exited` log line words it: `exit code 3`, `exit code
    /// unknown`, `stopped by the daemon`, or a failure's message.
    pub outcome: String,
    /// The agent's exit code, when one was seen. `None` for a failure, a stop, or an agent whose
    /// end only the detach watcher saw.
    pub exit_code: Option<i32>,
    /// What ended it — the agent itself, a person's stop, or the daemon's own shutdown, which is
    /// not the run's end (`#live-truth` 1/5).
    pub cause: AgentEndCause,
    /// Where this end falls in the manager's announcement order ([`AgentSequence`]), taken when
    /// the end was observed.
    pub seq: u64,
}

/// What ended a session's agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentEndCause {
    /// The agent's process exited, or its tmux session went away, on its own.
    Exited,
    /// The daemon stopped it on someone's ask: a stop, a delete, a close.
    Stopped,
    /// The daemon's own shutdown cancelled it ([`CliSessionManager::kill_all`]): the agent did not
    /// end its run, and a restarted daemon may reactivate it.
    Shutdown,
}

/// One session's main agent having started — spawned, resumed or re-attached — announced to
/// whoever subscribed ([`CliSessionManager::agent_starts`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentStart {
    pub session_id: String,
    /// The OS user the main runs as; `None` when it runs as the daemon's own user.
    pub os_user: Option<String>,
    /// Where this start falls in the manager's announcement order ([`AgentSequence`]). Reserved
    /// before the main's process exists, though announced after it registers, so every end of
    /// this run has a greater one.
    pub seq: u64,
}

/// The order of a manager's agent starts and ends: each number is greater than the one before.
/// Starts and ends travel on two channels and are sent by different tasks, so a subscriber orders
/// them by this, not by arrival. Not a clock, and not kept across a daemon restart.
#[derive(Debug, Clone, Default)]
pub(crate) struct AgentSequence(Arc<AtomicU64>);

impl AgentSequence {
    pub(crate) fn next(&self) -> u64 {
        self.0.fetch_add(1, Ordering::SeqCst)
    }
}

impl AgentEnd {
    /// The end of a main classified `AgentEnded`, from its task `status`. A PTY-run main's
    /// status is its agent's own, so it words the end and carries the exit code; a tmux-run
    /// main's status is its client's — nothing saw the agent exit — so its end reads
    /// `exit code unknown` with no code, as the detach watcher's does.
    pub(crate) fn for_ended_main(
        session_id: String,
        tmux_run: &TmuxRun,
        status: &TaskStatus,
        cause: AgentEndCause,
        seq: u64,
    ) -> Self {
        let is_tmux_run = tmux_run.is_tmux_run();
        Self {
            seq,
            session_id,
            os_user: tmux_run.os_user().map(str::to_string),
            outcome: if is_tmux_run {
                "exit code unknown".to_string()
            } else {
                super::main_exit::outcome_of(status)
            },
            exit_code: if is_tmux_run {
                None
            } else {
                super::main_exit::exit_code_of(status)
            },
            cause,
        }
    }
}

/// The sending half every announcing site holds a clone of.
pub(crate) type AgentEndSender = broadcast::Sender<AgentEnd>;

pub(crate) type AgentStartSender = broadcast::Sender<AgentStart>;

pub(crate) fn agent_start_channel() -> AgentStartSender {
    let (tx, _) = broadcast::channel(AGENT_END_CAPACITY);
    tx
}

/// A fresh channel for a new manager. The initial receiver is dropped: an end nobody subscribed to
/// yet is not kept.
pub(crate) fn agent_end_channel() -> AgentEndSender {
    let (tx, _) = broadcast::channel(AGENT_END_CAPACITY);
    tx
}

impl CliSessionManager {
    /// Every agent end from now on: one [`AgentEnd`] per session whose agent ended, announced
    /// after its exit hook ran and its terminal was deregistered.
    pub fn agent_ends(&self) -> broadcast::Receiver<AgentEnd> {
        self.agent_end_tx.subscribe()
    }

    /// Every session's main agent starting — spawned, resumed or re-attached — from now on.
    pub fn agent_starts(&self) -> broadcast::Receiver<AgentStart> {
        self.agent_start_tx.subscribe()
    }

    /// Take the next number of the announcement order [`AgentStart::seq`] and [`AgentEnd::seq`]
    /// share.
    pub fn next_agent_seq(&self) -> u64 {
        self.agent_seq.next()
    }
}
