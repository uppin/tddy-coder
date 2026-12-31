//! What the event-trigger and lifecycle-action suites share (`#automations` 3/4): builders for
//! event-triggered automations and stop/resume actions, and a ports double that records stops and
//! resumes as well as deliveries. The store, scopes and constants are the shared `support` world's.
#![allow(dead_code)] // each suite uses its own part of the world

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use tddy_automations::api::ports::{AutomationPorts, SessionEvent, TargetState};
use tddy_automations::{
    Action, Automation, AutomationEngine, AutomationStore, NewAutomation, ProjectScope, Trigger,
};

use super::support::{ada_in_project_a, MAIN};

/// Ten minutes, the retired reaper's default.
pub const TEN_MINUTES_SECS: u64 = 600;

/// "Stop main ten minutes after it goes idle" — the retired reaper, as an automation.
pub fn stop_main_ten_minutes_after_it_goes_idle() -> NewAutomation {
    NewAutomation {
        name: "stop idle main".to_string(),
        trigger: Trigger::Event {
            kinds: vec!["became_idle".to_string()],
            session_ids: vec![MAIN.to_string()],
            delay_secs: TEN_MINUTES_SECS,
            cancel_on: None,
        },
        action: Action::StopSession {
            session_id: MAIN.to_string(),
        },
        enabled: true,
        created_by_session_id: MAIN.to_string(),
    }
}

/// An automation of `kinds` events of `session_ids`, with `delay_secs`, doing `action`.
pub fn on_event(
    kinds: &[&str],
    session_ids: &[&str],
    delay_secs: u64,
    action: Action,
) -> NewAutomation {
    NewAutomation {
        name: "on event".to_string(),
        trigger: Trigger::Event {
            kinds: kinds.iter().map(|k| k.to_string()).collect(),
            session_ids: session_ids.iter().map(|s| s.to_string()).collect(),
            delay_secs,
            cancel_on: None,
        },
        action,
        enabled: true,
        created_by_session_id: MAIN.to_string(),
    }
}

/// `kind` happened to `session_id` of project A, as `ada`.
pub fn an_event(session_id: &str, kind: &str) -> SessionEvent {
    SessionEvent {
        scope: ada_in_project_a(),
        session_id: session_id.to_string(),
        kind: kind.to_string(),
    }
}

/// One thing the engine asked the daemon to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Done {
    Stopped(String),
    Resumed {
        session_id: String,
        text: Option<String>,
    },
    Turn {
        session_id: String,
        text: String,
    },
    Message {
        session_id: String,
        text: String,
    },
}

/// The daemon's ports as a double: each session's state is set by the test, and every stop,
/// resume and delivery is recorded.
#[derive(Default)]
pub struct LifecyclePorts {
    states: Mutex<HashMap<String, TargetState>>,
    done: Mutex<Vec<Done>>,
}

impl LifecyclePorts {
    pub fn with_session(self, session_id: &str, state: TargetState) -> Self {
        self.set(session_id, state);
        self
    }

    pub fn set(&self, session_id: &str, state: TargetState) {
        self.states
            .lock()
            .unwrap()
            .insert(session_id.to_string(), state);
    }

    pub fn done(&self) -> Vec<Done> {
        self.done.lock().unwrap().clone()
    }

    fn record(&self, done: Done) -> Result<(), String> {
        self.done.lock().unwrap().push(done);
        Ok(())
    }
}

#[async_trait]
impl AutomationPorts for LifecyclePorts {
    async fn target_state(&self, _scope: &ProjectScope, session_id: &str) -> TargetState {
        *self
            .states
            .lock()
            .unwrap()
            .get(session_id)
            .unwrap_or_else(|| panic!("the test set no state for {session_id}"))
    }

    async fn send_turn(&self, _: &Automation, session_id: &str, text: &str) -> Result<(), String> {
        self.record(Done::Turn {
            session_id: session_id.to_string(),
            text: text.to_string(),
        })
    }

    async fn post_message(
        &self,
        _: &Automation,
        session_id: &str,
        text: &str,
    ) -> Result<(), String> {
        self.record(Done::Message {
            session_id: session_id.to_string(),
            text: text.to_string(),
        })
    }

    async fn stop_session(&self, _: &Automation, session_id: &str) -> Result<(), String> {
        self.record(Done::Stopped(session_id.to_string()))
    }

    async fn resume_session(
        &self,
        _: &Automation,
        session_id: &str,
        text: Option<&str>,
    ) -> Result<(), String> {
        self.record(Done::Resumed {
            session_id: session_id.to_string(),
            text: text.map(str::to_string),
        })
    }
}

pub fn an_engine(store: &Arc<AutomationStore>, ports: &Arc<LifecyclePorts>) -> AutomationEngine {
    AutomationEngine::new(Arc::clone(store), Arc::clone(ports) as _)
}
