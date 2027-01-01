//! The changeset model and the session metadata stored beside it: `changeset.yaml`, the PR stack
//! an orchestrator session carries, the unified session directory, and each session's agents,
//! activity and labels.
//!
//! The records and their codecs are the format library (`tddy-changeset-format`) and the
//! interface beside this crate (`api/`); both are re-exported here, at every old module path.

pub use tddy_changeset_api::api;
pub use tddy_changeset_format::{
    activity_notice, agent_activity, agent_conversation, orchestration_mark, pending_question,
    session_agent, session_label, session_participant_metadata, session_target, session_work_queue,
    tab_roster, work_queue_store,
};

pub mod agent_run_record;
pub mod branch_worktree_intent;
pub mod changeset;
// The hook-status vocabulary moved to `tddy-session-activity`'s pure rules; re-exported here at
// the module's old path, so every status ask keeps its spelling.
pub use tddy_session_activity_rules::hook_status as session_activity;
pub mod session_context;
pub mod session_dir;
pub mod session_display_name;
pub mod session_github_source;
pub mod session_lifecycle;
pub mod session_metadata;
pub mod session_provider_account;
pub mod session_work_queue_files;
pub mod source_path;
#[cfg(feature = "testing")]
pub mod testing;

// The storage layer's interface these modules are built on, named at the `crate::` paths they
// used inside `tddy-core`; the session-directory creators are this crate's own now.
use tddy_session_store_api::api::error;
use tddy_session_store_api::api::error::WorkflowError;

pub use session_dir::{
    create_session_dir_in_on, create_session_dir_under_on, create_session_dir_with_id_on,
};

pub use crate::changeset::goal_model::resolve_model;
pub use crate::changeset::session_entries::append_session_and_update_state;
pub use agent_conversation::{
    record_agent_conversation, AgentConversation, AgentConversationReason,
};
pub use changeset::WorkQueueGraph;
pub use changeset::{
    get_session_for_tag, merge_persisted_workflow_into_context, read_changeset_on,
    resolve_agent_from_changeset, update_state, write_changeset_atomic_on, write_changeset_on,
    BranchWorktreeIntent, Changeset, ChangesetState, ChangesetWorkflow, ClarificationQa,
    ClarificationQuestionForQa, DiscoveryData, GithubPrStatus, QuestionOptionForQa, SessionEntry,
    StateTransition,
};
pub use changeset::{
    link_work_item_to_session, read_session_stack, sync_stack_node_from_child, update_stack_atomic,
    PrInternalStatus, WorkItem, WorkQueue,
};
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
