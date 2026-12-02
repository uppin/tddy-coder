//! Runs what is due, and holds a delivery for a busy target until it becomes idle.
//!
//! When a run comes due the engine asks the target's state: **idle** → the action runs;
//! **busy** (mid-turn, or waiting on a question) → the run is pending until the target's next
//! `became_idle` event, a later due run meanwhile being coalesced into it; **stopped** → skipped.
//! `now` is always the caller's, so the engine reads no clock.

use std::sync::Arc;

use async_trait::async_trait;

use crate::model::{Automation, ProjectScope};
use crate::store::AutomationStore;

/// What an action's target is doing, as the daemon sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetState {
    /// Its agent is live and not mid-turn, and waits on no question.
    Idle,
    /// Its agent is mid-turn, or waits on a question or a permission.
    Busy,
    /// No agent is held for it.
    Stopped,
}

/// One record of the project log, as the engine is told it: whose, and of which watch kind
/// (`became_idle`, …).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionEvent {
    pub scope: ProjectScope,
    pub session_id: String,
    pub kind: String,
}

/// What the engine needs from the daemon. An `Err` is the daemon's refusal, recorded verbatim.
#[async_trait]
pub trait AutomationPorts: Send + Sync {
    /// What `session_id` of `scope` is doing now.
    async fn target_state(&self, scope: &ProjectScope, session_id: &str) -> TargetState;

    /// Give `session_id`'s agent `text` as one new turn.
    async fn send_turn(
        &self,
        automation: &Automation,
        session_id: &str,
        text: &str,
    ) -> Result<(), String>;

    /// Post `text` to `session_id`'s inbox from `automation`'s creator session.
    async fn post_message(
        &self,
        automation: &Automation,
        session_id: &str,
        text: &str,
    ) -> Result<(), String>;
}

/// The engine over one host's store.
pub struct AutomationEngine {
    store: Arc<AutomationStore>,
    ports: Arc<dyn AutomationPorts>,
}

impl AutomationEngine {
    pub fn new(store: Arc<AutomationStore>, ports: Arc<dyn AutomationPorts>) -> Self {
        Self { store, ports }
    }

    /// The store the engine runs over.
    pub fn store(&self) -> &Arc<AutomationStore> {
        &self.store
    }

    /// Run every enabled automation due at `now_unix_ms`, and compute its next run.
    pub async fn tick(&self, now_unix_ms: u64) {
        let _ = (&self.ports, now_unix_ms);
        // TODO(engine): implement
        todo!("AutomationEngine::tick")
    }

    /// React to one project-log record: a `became_idle` of a pending run's target releases it.
    pub async fn on_session_event(&self, event: &SessionEvent, now_unix_ms: u64) {
        let _ = (event, now_unix_ms);
        // TODO(engine): implement
        todo!("AutomationEngine::on_session_event")
    }
}
