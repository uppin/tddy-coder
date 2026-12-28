//! The changeset model and the session metadata stored beside it: `changeset.yaml`, the PR stack
//! an orchestrator session carries, the unified session directory, and each session's agents,
//! activity and labels.
//!
//! Extracted from `tddy-core`, which re-exports every module and root item at its old path.

pub mod activity_notice;
pub mod agent_activity;
pub mod agent_conversation;
pub mod agent_run_record;
pub mod branch_worktree_intent;
pub mod changeset;
pub mod elapsed_format;
pub mod orchestration_mark;
pub mod pending_question;
pub mod session_activity;
pub mod session_agent;
pub mod session_context;
pub mod session_dir;
pub mod session_display_name;
pub mod session_github_source;
pub mod session_label;
pub mod session_lifecycle;
pub mod session_metadata;
pub mod session_participant_metadata;
pub mod session_provider_account;
pub mod session_target;
pub mod session_work_queue;
pub mod session_work_queue_files;
pub mod source_path;
pub mod tab_roster;
#[cfg(feature = "testing")]
pub mod testing;
#[cfg(any(test, feature = "test-support"))]
pub mod work_queue_fixtures;
pub mod work_queue_store;

// The storage layer's interface these modules are built on, named at the `crate::` paths they
// used inside `tddy-core`; the session-directory creators are this crate's own now.
use tddy_session_store_api::api::error;
use tddy_session_store_api::api::error::WorkflowError;

pub use session_dir::{
    create_session_dir_in_on, create_session_dir_under_on, create_session_dir_with_id_on,
};

pub use agent_conversation::{
    record_agent_conversation, AgentConversation, AgentConversationReason,
};
pub use changeset::{
    append_session_and_update_state, get_session_for_tag, merge_persisted_workflow_into_context,
    read_changeset_on, resolve_agent_from_changeset, resolve_model, update_state,
    write_changeset_atomic_on, write_changeset_on, BranchWorktreeIntent, Changeset, ChangesetState,
    ChangesetWorkflow, ClarificationQa, ClarificationQuestionForQa, DiscoveryData, GithubPrStatus,
    QuestionOptionForQa, SessionEntry, StateTransition,
};
pub use changeset::{
    link_work_item_to_session, read_session_stack, sync_stack_node_from_child, update_stack_atomic,
    PrInternalStatus, WorkItem, WorkQueue,
};
pub use elapsed_format::format_elapsed_compact;
pub use orchestration_mark::{clear_a_paused_mark, OrchestrationMark, OrchestrationMarkKind};
pub use session_activity::{
    activity_status_from_hook, activity_status_from_hook_with_tool, hook_event_asks_a_question,
    hook_event_fields, parse_hook_event, HookEvent, SessionActivityStatus, ASK_USER_QUESTION_TOOL,
    REQUEST_USER_INPUT_TOOL,
};
pub use session_agent::{
    AgentId, AgentIdError, AgentKindRecord, AgentPlacementRecord, SessionAgentRecord,
};
pub use session_github_source::{
    read_session_github_source_on, write_session_github_source_on, SessionGithubSource,
    SESSION_GITHUB_SOURCE_FILENAME,
};
pub use session_lifecycle::{
    materialize_unified_session_directory, resolve_effective_session_id, unified_session_dir_path,
    validate_session_id_segment, SessionIdValidationError, SessionLifecycleBootstrap,
    UnifiedSessionTreeBootstrap,
};
pub use session_metadata::{
    paired_agent, read_session_metadata_on, reads_host_paths, repo_root_for_session,
    set_pending_elicitation_on, update_activity_status_on, write_initial_tool_session_metadata_on,
    write_session_metadata_on, InitialToolSessionMetadataOpts, SessionMetadata,
    SESSION_METADATA_FILENAME,
};
pub use session_provider_account::{
    read_session_provider_account_on, write_session_provider_account_on, SessionProviderAccount,
    SESSION_PROVIDER_ACCOUNT_FILENAME,
};
pub use session_target::SessionTarget;
pub use source_path::{classify_rust_source_path, RustSourcePathKind};
