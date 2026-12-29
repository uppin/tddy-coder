//! The presenter: application state and workflow orchestration behind every view (MVP), the
//! post-workflow elicitation that follows a run.
//!
//! Extracted from `tddy-core`, which re-exports every module and root item at its old path.

pub mod post_workflow;
pub mod presenter;
#[cfg(test)]
pub(crate) mod test_support;

// Every layer the presenter orchestrates, named at the `crate::` paths these modules used inside
// `tddy-core`.
#[cfg(test)]
use tddy_workflow::questions::QuestionOption;
// The changeset record values and the store's reads and writes, through the changeset `:api` —
// the store's surface (the changeset.yaml and work-queue I/O over the filesystem port, the
// session-directory creators) is the interface's `store` module.
use backend::SharedBackend;
use tddy_agent_backend_api::api::backend;
use tddy_agent_skills::feature_start_slash;
use tddy_changeset_api::api::changeset::get_session_for_tag;
use tddy_changeset_api::api::changeset::GithubPrStatus;
use tddy_changeset_api::api::store::{
    create_session_dir_in_on, create_session_dir_with_id_on, ensure_changeset_recipe_on,
    read_changeset_on, write_changeset_atomic_on, write_changeset_on,
};
use tddy_changeset_api::api::{agent_activity, changeset, session_metadata};
use tddy_log::{redirect_debug_output, resolve_log_defaults};
use tddy_session_store_api::api::output;
use tddy_session_worktree::git_head;
use tddy_toolcall_api::api as toolcall;
use tddy_workflow::progress::ProgressEvent;
use tddy_workflow::questions::ClarificationQuestion;
use tddy_workflow_engine::{workflow, WorkflowEngine, WorkflowRecipe};

pub use post_workflow::{
    github_pr_operator_question, post_workflow_elicitation_step_order,
    post_workflow_github_pr_operator_elicitation_pending, post_workflow_pr_status_display_line,
    post_workflow_session_worktree_elicitation_pending, session_worktree_removal_question,
    should_prompt_session_worktree_removal, should_reprompt_github_pr_on_resume,
    GITHUB_PR_OPERATOR_LABEL_YES, SESSION_WORKTREE_LABEL_YES,
};
pub use presenter::{
    format_worktree_for_status_bar, ActivityEntry, ActivityKind, AgentOutputActivityLogMerge,
    AppMode, CriticalPresenterState, ExitAction, ModeChangedDetails, PendingWorkflowStart,
    Presenter, PresenterEvent, PresenterHandle, PresenterState, PresenterView, UserIntent,
    ViewConnection, WorkflowCompletePayload, WorkflowEvent,
};
