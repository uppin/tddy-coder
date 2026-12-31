//! What the engine needs from the daemon.

use async_trait::async_trait;

use crate::api::model::{Automation, ProjectScope};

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

    /// Stop `session_id` as `TerminateSession` does (`#automations` 3/4).
    async fn stop_session(&self, automation: &Automation, session_id: &str) -> Result<(), String>;

    /// Resume `session_id` as `ResumeSession` does, then give it `text` as its first turn when
    /// named (`#automations` 3/4).
    async fn resume_session(
        &self,
        automation: &Automation,
        session_id: &str,
        text: Option<&str>,
    ) -> Result<(), String>;
}
