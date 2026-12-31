//! The world the automations suites share: a data directory, the store opened over it, the
//! automations they create, and a recording double of the daemon's ports.
#![allow(dead_code)] // each suite uses its own part of the world

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use tddy_automations::api::ports::{AutomationPorts, TargetState};
use tddy_automations::{Action, Automation, AutomationStore, NewAutomation, ProjectScope, Trigger};

pub const PROJECT: &str = "project-a";
pub const OTHER_PROJECT: &str = "project-b";
pub const ADA: &str = "ada";
pub const GRACE: &str = "grace";
pub const MAIN: &str = "01900000-0000-7000-8000-AABB00000901";
pub const ORCHESTRATOR: &str = "01900000-0000-7000-8000-AABB00000902";
pub const CHILD: &str = "01900000-0000-7000-8000-AABB00000903";

/// A fixed "now" every suite counts from.
pub const NOW: u64 = 1_796_200_000_000;
pub const MINUTE_MS: u64 = 60_000;

pub fn ada_in_project_a() -> ProjectScope {
    ProjectScope {
        project_id: PROJECT.to_string(),
        os_user: ADA.to_string(),
    }
}

pub fn grace_in_project_a() -> ProjectScope {
    ProjectScope {
        project_id: PROJECT.to_string(),
        os_user: GRACE.to_string(),
    }
}

pub fn ada_in_project_b() -> ProjectScope {
    ProjectScope {
        project_id: OTHER_PROJECT.to_string(),
        os_user: ADA.to_string(),
    }
}

/// The store over `data_dir`, opened at `now`.
pub fn the_store_over(data_dir: &Path, now: u64) -> Arc<AutomationStore> {
    Arc::new(AutomationStore::open(data_dir, now).expect("the store opens over the data dir"))
}

/// Builds what `CreateAutomation` asks for. Bare: main, every half hour, sends itself
/// "review open PRs", created by main.
pub struct AutomationBuilder {
    new: NewAutomation,
}

pub fn an_automation() -> AutomationBuilder {
    AutomationBuilder {
        new: NewAutomation {
            name: "review PRs".to_string(),
            trigger: Trigger::Interval { every_secs: 1_800 },
            action: Action::SendTurn {
                session_id: MAIN.to_string(),
                text: "review open PRs".to_string(),
            },
            enabled: true,
            created_by_session_id: MAIN.to_string(),
        },
    }
}

impl AutomationBuilder {
    pub fn named(mut self, name: &str) -> Self {
        self.new.name = name.to_string();
        self
    }

    pub fn every(mut self, every_secs: u64) -> Self {
        self.new.trigger = Trigger::Interval { every_secs };
        self
    }

    pub fn on_cron(mut self, expression: &str) -> Self {
        self.new.trigger = Trigger::Cron {
            expression: expression.to_string(),
        };
        self
    }

    pub fn sending_a_turn_to(mut self, session_id: &str, text: &str) -> Self {
        self.new.action = Action::SendTurn {
            session_id: session_id.to_string(),
            text: text.to_string(),
        };
        self
    }

    pub fn posting_a_message_to(mut self, session_id: &str, text: &str) -> Self {
        self.new.action = Action::PostMessage {
            session_id: session_id.to_string(),
            text: text.to_string(),
        };
        self
    }

    pub fn created_by(mut self, session_id: &str) -> Self {
        self.new.created_by_session_id = session_id.to_string();
        self
    }

    pub fn disabled(mut self) -> Self {
        self.new.enabled = false;
        self
    }

    pub fn build(self) -> NewAutomation {
        self.new
    }

    /// Create it in `scope` at `now`.
    pub fn created_in(self, store: &AutomationStore, scope: &ProjectScope, now: u64) -> Automation {
        store
            .create(scope, self.new, now)
            .expect("the automation is created")
    }
}

/// One thing the engine asked the daemon to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Delivered {
    Turn {
        session_id: String,
        text: String,
    },
    Message {
        from_session_id: String,
        session_id: String,
        text: String,
    },
}

/// The daemon's ports as a double: each session's state is set by the test, every delivery is
/// recorded, and a session can be made to refuse deliveries.
#[derive(Default)]
pub struct RecordingPorts {
    states: Mutex<HashMap<String, TargetState>>,
    refusals: Mutex<HashMap<String, String>>,
    delivered: Mutex<Vec<Delivered>>,
}

impl RecordingPorts {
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

    /// Every delivery to `session_id` is refused with `refusal`.
    pub fn refusing(self, session_id: &str, refusal: &str) -> Self {
        self.refusals
            .lock()
            .unwrap()
            .insert(session_id.to_string(), refusal.to_string());
        self
    }

    pub fn delivered(&self) -> Vec<Delivered> {
        self.delivered.lock().unwrap().clone()
    }

    fn deliver(&self, session_id: &str, delivery: Delivered) -> Result<(), String> {
        if let Some(refusal) = self.refusals.lock().unwrap().get(session_id) {
            return Err(refusal.clone());
        }
        self.delivered.lock().unwrap().push(delivery);
        Ok(())
    }
}

#[async_trait]
impl AutomationPorts for RecordingPorts {
    async fn target_state(&self, _scope: &ProjectScope, session_id: &str) -> TargetState {
        *self
            .states
            .lock()
            .unwrap()
            .get(session_id)
            .unwrap_or_else(|| panic!("the test set no state for {session_id}"))
    }

    async fn send_turn(
        &self,
        _automation: &Automation,
        session_id: &str,
        text: &str,
    ) -> Result<(), String> {
        self.deliver(
            session_id,
            Delivered::Turn {
                session_id: session_id.to_string(),
                text: text.to_string(),
            },
        )
    }

    async fn post_message(
        &self,
        automation: &Automation,
        session_id: &str,
        text: &str,
    ) -> Result<(), String> {
        self.deliver(
            session_id,
            Delivered::Message {
                from_session_id: automation.created_by_session_id.clone(),
                session_id: session_id.to_string(),
                text: text.to_string(),
            },
        )
    }

    async fn stop_session(&self, _: &Automation, session_id: &str) -> Result<(), String> {
        panic!("no test over these ports stops a session, but {session_id} was stopped")
    }

    async fn resume_session(
        &self,
        _: &Automation,
        session_id: &str,
        _text: Option<&str>,
    ) -> Result<(), String> {
        panic!("no test over these ports resumes a session, but {session_id} was resumed")
    }
}

pub fn a_turn(session_id: &str, text: &str) -> Delivered {
    Delivered::Turn {
        session_id: session_id.to_string(),
        text: text.to_string(),
    }
}

pub fn a_message(from: &str, to: &str, text: &str) -> Delivered {
    Delivered::Message {
        from_session_id: from.to_string(),
        session_id: to.to_string(),
        text: text.to_string(),
    }
}
