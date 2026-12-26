//! What an automation is: a trigger, an action, who made it, and what it last did.

use serde::{Deserialize, Serialize};

/// Which project and operating-system user an automation belongs to. Every store call is scoped to
/// one: an orchestrator sees and manages its project's automations, as its OS user, on this host.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ProjectScope {
    pub project_id: String,
    pub os_user: String,
}

/// The watch kind of a session going from working to idle.
pub const BECAME_IDLE: &str = "became_idle";
/// The watch kind of a session starting a turn.
pub const BECAME_ACTIVE: &str = "became_active";

/// When an automation runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Trigger {
    /// A standard 5-field cron expression, evaluated in the daemon host's local time zone.
    Cron { expression: String },
    /// Every `every_secs`, counted from when the trigger was set.
    Interval { every_secs: u64 },
    /// A session event of one of `kinds` (watch kinds: `became_idle`, `turn_finished`, …) of one of
    /// `session_ids` (`#automations` 3/4). With `delay_secs`, the event arms a run that long after
    /// it — re-armed by a further matching event of the same session, disarmed by an event of a
    /// `cancel_on` kind of that session. `cancel_on` absent: `["became_active"]` when `kinds` is
    /// exactly `["became_idle"]`, else none ([`Trigger::cancel_on_kinds`]).
    Event {
        kinds: Vec<String>,
        session_ids: Vec<String>,
        #[serde(default)]
        delay_secs: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cancel_on: Option<Vec<String>>,
    },
}

impl Trigger {
    /// The kinds that disarm an armed run of an event trigger: `cancel_on` as given, or its
    /// default. Empty for a time trigger.
    pub fn cancel_on_kinds(&self) -> Vec<String> {
        match self {
            Trigger::Event {
                kinds, cancel_on, ..
            } => match cancel_on {
                Some(kinds) => kinds.clone(),
                None if kinds.as_slice() == [BECAME_IDLE] => vec![BECAME_ACTIVE.to_string()],
                None => Vec::new(),
            },
            Trigger::Cron { .. } | Trigger::Interval { .. } => Vec::new(),
        }
    }
}

/// What an automation does when it runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    /// Give `session_id`'s agent `text` as one new turn, as `SendSessionMessage` does.
    SendTurn { session_id: String, text: String },
    /// Post `text` to `session_id`'s inbox, as `PostSessionMessage` does, from the automation's
    /// creator session.
    PostMessage { session_id: String, text: String },
    /// Stop `session_id` as `TerminateSession` does (`#automations` 3/4). Runs when due, whatever
    /// the target's activity.
    StopSession { session_id: String },
    /// Resume `session_id` as `ResumeSession` does, giving it `text` as its first turn when named
    /// (`#automations` 3/4). Runs when due, whatever the target's activity.
    ResumeSession {
        session_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        text: Option<String>,
    },
}

impl Action {
    /// The session the action acts on.
    pub fn target_session_id(&self) -> &str {
        match self {
            Action::SendTurn { session_id, .. }
            | Action::PostMessage { session_id, .. }
            | Action::StopSession { session_id }
            | Action::ResumeSession { session_id, .. } => session_id,
        }
    }
}

/// Why a run did nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkipReason {
    /// The target session is stopped.
    TargetStopped,
    /// A `resume_session` found its target already running (`#automations` 3/4).
    AlreadyRunning,
}

/// A run an event armed for one session, due at `due_at_unix_ms` (`#automations` 3/4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArmedRun {
    pub session_id: String,
    pub due_at_unix_ms: u64,
}

/// What a run did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum RunOutcome {
    /// The action ran.
    Delivered,
    /// The action was refused; `error` is the refusal, verbatim.
    Failed { error: String },
    /// Nothing ran.
    Skipped { reason: SkipReason },
    /// The run came due while an earlier one was still pending; the pending one stands for both.
    Coalesced,
}

/// One run: when, and what it did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunRecord {
    pub at_unix_ms: u64,
    #[serde(flatten)]
    pub outcome: RunOutcome,
}

/// A run held until its target becomes idle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingRun {
    /// When the run came due.
    pub since_unix_ms: u64,
}

/// What an automation will do next and what it did last.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunState {
    /// When it is next due; `None` for a disabled automation.
    pub next_run_at_unix_ms: Option<u64>,
    pub last_run: Option<RunRecord>,
    pub pending: Option<PendingRun>,
}

/// One automation of one project on this host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Automation {
    /// A UUID v7.
    pub automation_id: String,
    pub scope: ProjectScope,
    pub name: String,
    pub enabled: bool,
    pub trigger: Trigger,
    pub action: Action,
    /// The orchestrator session that created it; a `post_message` is sent from it.
    pub created_by_session_id: String,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
    /// When the current trigger was set — what an interval counts from.
    pub trigger_set_at_unix_ms: u64,
    pub state: RunState,
    /// The runs its event trigger armed and that are not yet due, one per session
    /// (`#automations` 3/4). Empty for a time trigger; absent from a file written before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub armed: Vec<ArmedRun>,
}

/// What `CreateAutomation` asks for, once its arguments are read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewAutomation {
    pub name: String,
    pub trigger: Trigger,
    pub action: Action,
    pub enabled: bool,
    pub created_by_session_id: String,
}

/// What `UpdateAutomation` changes; `None` keeps the field.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AutomationPatch {
    pub name: Option<String>,
    pub trigger: Option<Trigger>,
    pub action: Option<Action>,
    pub enabled: Option<bool>,
}
