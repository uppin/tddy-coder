//! The sessions this daemon holds a live agent for, at one moment — the value and the port a
//! daemon-side surface reads. The holders (the terminal manager, the sandbox manager) implement
//! the port in the kernel; the value is a snapshot either takes.

use std::collections::HashSet;

/// A snapshot of the session ids with at least one live agent tab on this daemon.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LiveSessions {
    ids: HashSet<String>,
    /// Sessions a detach watcher holds while it cannot ask their location (`#live-truth` 3/5):
    /// never live, but possibly running.
    unreachable: HashSet<String>,
}

impl LiveSessions {
    /// No session is live — what a freshly started daemon holds.
    pub fn none() -> Self {
        Self::default()
    }

    /// Exactly `ids` are live.
    pub fn of<I, S>(ids: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            ids: ids.into_iter().map(Into::into).collect(),
            unreachable: HashSet::new(),
        }
    }

    /// The same snapshot, with `ids` held while their location cannot be asked.
    pub fn with_unreachable<I, S>(mut self, ids: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.unreachable.extend(ids.into_iter().map(Into::into));
        self
    }

    /// Whether a detach watcher holds `session_id` while it cannot ask its location.
    pub fn is_unreachable(&self, session_id: &str) -> bool {
        self.unreachable.contains(session_id)
    }

    /// Whether `session_id`'s agent may be running: live, or held while unreachable. What a surface
    /// that must not act on a possibly-running agent reads (branch ownership, project soft delete).
    pub fn may_be_running(&self, session_id: &str) -> bool {
        self.ids.contains(session_id) || self.unreachable.contains(session_id)
    }

    /// Whether `session_id` has a live agent tab.
    pub fn contains(&self, session_id: &str) -> bool {
        self.ids.contains(session_id)
    }

    /// The sessions live in either snapshot.
    pub fn union(mut self, other: LiveSessions) -> Self {
        self.ids.extend(other.ids);
        self.unreachable.extend(other.unreachable);
        self
    }

    /// The live session ids, in no order.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.ids.iter().map(String::as_str)
    }
}

/// What a daemon-side surface that is handed the daemon's processes — the Telegram controller —
/// reads and acts through: which sessions hold a live agent, and stopping one's processes.
#[async_trait::async_trait]
pub trait HeldSessions: Send + Sync {
    /// The sessions with at least one live agent tab right now.
    async fn live_sessions(&self) -> LiveSessions;

    /// Stop every process the daemon holds for `session_id`, whose directory the caller is about to
    /// delete: its main agent and its tabs. Once this returns, no recording of its terminal is
    /// written into that directory.
    async fn stop_session(&self, session_id: &str);
}

/// A holder that holds no processes: nothing is live and there is nothing to stop. What a surface
/// built without the daemon's managers — every test fixture, and a service the wiring has not
/// bound yet — is given instead of the kernel's implementation.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoHeldSessions;

#[async_trait::async_trait]
impl HeldSessions for NoHeldSessions {
    async fn live_sessions(&self) -> LiveSessions {
        LiveSessions::none()
    }

    async fn stop_session(&self, _session_id: &str) {}
}
