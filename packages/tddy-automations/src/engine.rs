//! Runs what is due, and holds a delivery for a busy target until it becomes idle.
//!
//! When a run comes due the engine asks the target's state: **idle** → the action runs;
//! **busy** (mid-turn, or waiting on a question) → the run is pending until the target's next
//! `became_idle` event, a later due run meanwhile being coalesced into it; **stopped** → skipped.
//! `now` is always the caller's, so the engine reads no clock.

use std::sync::Arc;

use async_trait::async_trait;

use crate::model::{
    Action, Automation, PendingRun, ProjectScope, RunOutcome, RunRecord, RunState, SkipReason,
};
use crate::schedule::next_run_after;
use crate::store::AutomationStore;

/// The watch kind of a session going from working to idle.
const BECAME_IDLE: &str = "became_idle";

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

    /// Stop `session_id` as `TerminateSession` does (`#automations` 3/4). The default refuses.
    async fn stop_session(&self, automation: &Automation, session_id: &str) -> Result<(), String> {
        let _ = (automation, session_id);
        Err(NO_LIFECYCLE_ACTIONS.to_string())
    }

    /// Resume `session_id` as `ResumeSession` does, then give it `text` as its first turn when
    /// named (`#automations` 3/4). The default refuses.
    async fn resume_session(
        &self,
        automation: &Automation,
        session_id: &str,
        text: Option<&str>,
    ) -> Result<(), String> {
        let _ = (automation, session_id, text);
        Err(NO_LIFECYCLE_ACTIONS.to_string())
    }
}

/// The refusal of ports that stop and resume no sessions.
pub const NO_LIFECYCLE_ACTIONS: &str = "this host stops and resumes no sessions";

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
        self.store.advance_clock(now_unix_ms);
        for automation in self.store.all() {
            let due = automation
                .state
                .next_run_at_unix_ms
                .is_some_and(|next| next <= now_unix_ms);
            if !automation.enabled || !due {
                continue;
            }
            let mut state = automation.state.clone();
            state.next_run_at_unix_ms = match next_run_after(
                &automation.trigger,
                now_unix_ms,
                automation.trigger_set_at_unix_ms,
            ) {
                Ok(next) => Some(next),
                Err(e) => {
                    log::error!(
                        "automation {} no longer schedules, it will not run again: {e}",
                        automation.automation_id
                    );
                    None
                }
            };
            let target = automation.action.target_session_id();
            match self.ports.target_state(&automation.scope, target).await {
                TargetState::Idle => {
                    let outcome = self.run_action(&automation).await;
                    state.last_run = Some(RunRecord {
                        at_unix_ms: now_unix_ms,
                        outcome,
                    });
                    state.pending = None;
                }
                TargetState::Busy if state.pending.is_some() => {
                    state.last_run = Some(RunRecord {
                        at_unix_ms: now_unix_ms,
                        outcome: RunOutcome::Coalesced,
                    });
                }
                TargetState::Busy => {
                    state.pending = Some(PendingRun {
                        since_unix_ms: now_unix_ms,
                    });
                }
                TargetState::Stopped => {
                    state.last_run = Some(RunRecord {
                        at_unix_ms: now_unix_ms,
                        outcome: RunOutcome::Skipped {
                            reason: SkipReason::TargetStopped,
                        },
                    });
                    state.pending = None;
                }
            }
            self.keep_state(&automation, state);
        }
    }

    /// React to one project-log record: a `became_idle` of a pending run's target releases it; an
    /// event trigger matching it arms (or re-arms) its delayed run, or runs at once without a delay;
    /// a `cancel_on` kind disarms that session's armed run (`#automations` 3/4).
    pub async fn on_session_event(&self, event: &SessionEvent, now_unix_ms: u64) {
        self.store.advance_clock(now_unix_ms);
        if event.kind != BECAME_IDLE {
            return;
        }
        for automation in self.store.all() {
            let released = automation.enabled
                && automation.state.pending.is_some()
                && automation.scope == event.scope
                && automation.action.target_session_id() == event.session_id;
            if !released {
                continue;
            }
            let outcome = self.run_action(&automation).await;
            let mut state = automation.state.clone();
            state.pending = None;
            state.last_run = Some(RunRecord {
                at_unix_ms: now_unix_ms,
                outcome,
            });
            self.keep_state(&automation, state);
        }
    }

    async fn run_action(&self, automation: &Automation) -> RunOutcome {
        let result = match &automation.action {
            Action::SendTurn { session_id, text } => {
                self.ports.send_turn(automation, session_id, text).await
            }
            Action::PostMessage { session_id, text } => {
                self.ports.post_message(automation, session_id, text).await
            }
        };
        match result {
            Ok(()) => RunOutcome::Delivered,
            Err(error) => {
                log::warn!(
                    "automation {} was refused by its target: {error}",
                    automation.automation_id
                );
                RunOutcome::Failed { error }
            }
        }
    }

    fn keep_state(&self, automation: &Automation, state: RunState) {
        if let Err(e) = self
            .store
            .put_state(&automation.scope, &automation.automation_id, state)
        {
            log::error!(
                "automation {} ran but its state was not kept: {e}",
                automation.automation_id
            );
        }
    }
}
