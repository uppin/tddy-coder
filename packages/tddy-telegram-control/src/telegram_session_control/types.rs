use serde::Deserialize;
use tddy_changeset_api::api::changeset::BranchWorktreeIntent;

pub use crate::api::{
    CapturedTelegramMessage, ChainWorkflowCommand, DeleteSessionOutcome, EnterSessionOutcome,
    PresenterInputPayload, SessionListPage, StartAgentCommand, StartAgentOutcome,
    StartClaudeCommand, StartClaudeOutcome, StartCursorCommand, StartCursorOutcome,
    StartWorkflowCommand, StartWorkflowOutcome, TelegramCallback, TelegramSessionEntry,
    WorkflowTransitionKind,
};

/// Parsed `changeset.yaml` fields relevant to Telegram-driven routing (subset).
#[derive(Debug, Default, Deserialize, PartialEq)]
pub struct ChangesetRoutingSnapshot {
    pub recipe: Option<String>,
    #[serde(default)]
    pub initial_prompt: Option<String>,
    #[serde(default)]
    pub demo_options: Option<serde_yaml::Value>,
    #[serde(default)]
    pub run_optional_step_x: Option<bool>,
    #[serde(default)]
    pub workflow: Option<WorkflowRoutingSnapshot>,
    /// Set to `"claude-cli"` by [`TelegramSessionControlHarness::handle_start_claude`] so the
    /// branch → model callbacks can route to the claude-cli spawn path instead of tddy-coder.
    #[serde(default)]
    pub session_type: Option<String>,
    /// Chosen Claude model for claude-cli sessions, written by the model-picker callback.
    #[serde(default)]
    pub model: Option<String>,
}

/// Subset of `workflow` from `changeset.yaml` for tests and snapshots.
#[derive(Debug, Deserialize, PartialEq)]
pub struct WorkflowRoutingSnapshot {
    #[serde(default)]
    pub branch_worktree_intent: Option<BranchWorktreeIntent>,
}
