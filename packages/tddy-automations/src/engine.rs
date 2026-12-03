//! Runs what is due, and holds a delivery for a busy target until it becomes idle.
//!
//! When a run comes due the engine asks the target's state: **idle** → the action runs;
//! **busy** (mid-turn, or waiting on a question) → the run is pending until the target's next
//! `became_idle` event, a later due run meanwhile being coalesced into it; **stopped** → skipped.
//! `now` is always the caller's, so the engine reads no clock.

use std::sync::Arc;

use async_trait::async_trait;

use crate::model::{
    Action, ArmedRun, Automation, PendingRun, ProjectScope, RunOutcome, RunRecord, RunState,
    SkipReason, Trigger, BECAME_IDLE,
};
use crate::schedule::next_run;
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

    /// Run every enabled automation due at `now_unix_ms`, and compute its next run; fire the armed
    /// runs of event triggers that are due.
    pub async fn tick(&self, now_unix_ms: u64) {
        self.store.advance_clock(now_unix_ms);
        for automation in self.store.all() {
            if !automation.enabled {
                continue;
            }
            let mut progress = Progress::of(&automation);
            self.run_scheduled(&automation, &mut progress, now_unix_ms)
                .await;
            self.fire_armed(&automation, &mut progress, now_unix_ms)
                .await;
            self.keep(&automation, progress);
        }
    }

    /// React to one project-log record: a `became_idle` of a pending run's target releases it; an
    /// event trigger matching it arms (or re-arms) its delayed run, or runs at once without a delay;
    /// a `cancel_on` kind disarms that session's armed run (`#automations` 3/4).
    pub async fn on_session_event(&self, event: &SessionEvent, now_unix_ms: u64) {
        self.store.advance_clock(now_unix_ms);
        for automation in self.store.all() {
            if !automation.enabled || automation.scope != event.scope {
                continue;
            }
            let mut progress = Progress::of(&automation);
            self.release_pending(&automation, &mut progress, event, now_unix_ms)
                .await;
            self.apply_event_trigger(&automation, &mut progress, event, now_unix_ms)
                .await;
            self.keep(&automation, progress);
        }
    }

    /// A time trigger's run, when it is due.
    async fn run_scheduled(
        &self,
        automation: &Automation,
        progress: &mut Progress,
        now_unix_ms: u64,
    ) {
        let due = automation
            .state
            .next_run_at_unix_ms
            .is_some_and(|next| next <= now_unix_ms);
        if !due {
            return;
        }
        progress.state.next_run_at_unix_ms = match next_run(
            &automation.trigger,
            now_unix_ms,
            automation.trigger_set_at_unix_ms,
        ) {
            Ok(next) => next,
            Err(e) => {
                log::error!(
                    "automation {} no longer schedules, it will not run again: {e}",
                    automation.automation_id
                );
                None
            }
        };
        self.attempt(automation, &mut progress.state, now_unix_ms)
            .await;
        progress.changed = true;
    }

    /// The armed runs of an event trigger that are due.
    async fn fire_armed(&self, automation: &Automation, progress: &mut Progress, now_unix_ms: u64) {
        let (due, waiting): (Vec<ArmedRun>, Vec<ArmedRun>) = progress
            .armed
            .drain(..)
            .partition(|run| run.due_at_unix_ms <= now_unix_ms);
        progress.armed = waiting;
        for _ in &due {
            self.attempt(automation, &mut progress.state, now_unix_ms)
                .await;
            progress.changed = true;
        }
    }

    /// A `became_idle` of a pending run's target releases the run.
    async fn release_pending(
        &self,
        automation: &Automation,
        progress: &mut Progress,
        event: &SessionEvent,
        now_unix_ms: u64,
    ) {
        let released = event.kind == BECAME_IDLE
            && progress.state.pending.is_some()
            && automation.action.target_session_id() == event.session_id;
        if !released {
            return;
        }
        let outcome = self.run_action(automation).await;
        progress.state.pending = None;
        progress.state.last_run = Some(RunRecord {
            at_unix_ms: now_unix_ms,
            outcome,
        });
        progress.changed = true;
    }

    /// An event trigger's reaction to `event`: a `cancel_on` kind disarms the session's armed run;
    /// a matching kind runs at once, or arms (re-arms) the run `delay_secs` ahead.
    async fn apply_event_trigger(
        &self,
        automation: &Automation,
        progress: &mut Progress,
        event: &SessionEvent,
        now_unix_ms: u64,
    ) {
        let Trigger::Event {
            kinds,
            session_ids,
            delay_secs,
            ..
        } = &automation.trigger
        else {
            return;
        };
        if !session_ids.contains(&event.session_id) {
            return;
        }
        if automation.trigger.cancel_on_kinds().contains(&event.kind) {
            let before = progress.armed.len();
            progress
                .armed
                .retain(|run| run.session_id != event.session_id);
            progress.changed |= progress.armed.len() != before;
        }
        if !kinds.contains(&event.kind) {
            return;
        }
        if *delay_secs == 0 {
            self.attempt(automation, &mut progress.state, now_unix_ms)
                .await;
        } else {
            progress
                .armed
                .retain(|run| run.session_id != event.session_id);
            progress.armed.push(ArmedRun {
                session_id: event.session_id.clone(),
                due_at_unix_ms: now_unix_ms + delay_secs * 1_000,
            });
        }
        progress.changed = true;
    }

    /// One run that is due: what it does depends on what its target is doing. Delivery waits for
    /// an idle target (one run pending, later ones coalesced into it); stop and resume run now.
    async fn attempt(&self, automation: &Automation, state: &mut RunState, now_unix_ms: u64) {
        let target = automation.action.target_session_id();
        let target_state = self.ports.target_state(&automation.scope, target).await;
        let outcome = match (&automation.action, target_state) {
            (Action::StopSession { .. }, TargetState::Stopped) => Some(RunOutcome::Skipped {
                reason: SkipReason::TargetStopped,
            }),
            (Action::StopSession { .. }, _) => Some(self.run_action(automation).await),
            (Action::ResumeSession { .. }, TargetState::Stopped) => {
                Some(self.run_action(automation).await)
            }
            (Action::ResumeSession { .. }, _) => Some(RunOutcome::Skipped {
                reason: SkipReason::AlreadyRunning,
            }),
            (_, TargetState::Idle) => Some(self.run_action(automation).await),
            (_, TargetState::Stopped) => Some(RunOutcome::Skipped {
                reason: SkipReason::TargetStopped,
            }),
            (_, TargetState::Busy) if state.pending.is_some() => Some(RunOutcome::Coalesced),
            (_, TargetState::Busy) => None,
        };
        match outcome {
            Some(outcome) => {
                // A coalesced run stands behind the pending one; any other outcome settles it.
                if outcome != RunOutcome::Coalesced {
                    state.pending = None;
                }
                state.last_run = Some(RunRecord {
                    at_unix_ms: now_unix_ms,
                    outcome,
                });
            }
            None => {
                state.pending = Some(PendingRun {
                    since_unix_ms: now_unix_ms,
                });
            }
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
            Action::StopSession { session_id } => {
                self.ports.stop_session(automation, session_id).await
            }
            Action::ResumeSession { session_id, text } => {
                self.ports
                    .resume_session(automation, session_id, text.as_deref())
                    .await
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

    /// Write `progress` back when it changed.
    fn keep(&self, automation: &Automation, progress: Progress) {
        if !progress.changed {
            return;
        }
        if let Err(e) = self.store.put_progress(
            &automation.scope,
            &automation.automation_id,
            progress.state,
            progress.armed,
        ) {
            log::error!(
                "automation {} ran but its state was not kept: {e}",
                automation.automation_id
            );
        }
    }
}

/// An automation's run state and armed runs as one engine step changes them, and whether it did.
struct Progress {
    state: RunState,
    armed: Vec<ArmedRun>,
    changed: bool,
}

impl Progress {
    fn of(automation: &Automation) -> Self {
        Self {
            state: automation.state.clone(),
            armed: automation.armed.clone(),
            changed: false,
        }
    }
}
