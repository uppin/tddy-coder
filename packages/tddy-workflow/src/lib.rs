//! Workflow layer: the vocabulary a workflow is described in, plus session artifact layout.
//!
//! The shared data types every layer names — goal and state ids, the questions a backend asks, the
//! progress a run reports, the events a workflow sends — live here rather than inside whichever
//! behaviour module happened to define them. That is what lets `tddy-core`'s modules name a DTO
//! without naming each other.

pub mod artifact_paths;
pub mod context_keys;
pub mod events;
pub mod hints;
pub mod ids;
pub mod pr_docs;
pub mod progress;
pub mod questions;
pub mod session_type;
pub mod sinks;

pub use artifact_paths::{
    canonical_artifact_write_path, canonical_attachment_write_path, session_artifact_candidates,
    session_artifacts_root, session_attachments_from, session_attachments_root,
    work_queue_files_root, SessionAttachmentFile, SESSION_ARTIFACT_READ_PLACEHOLDER,
    SESSION_ATTACHMENTS_SUBDIR, WORK_QUEUE_FILES_SUBDIR,
};

/// Where a target session's hook log lives, relative to the session's worktree on the target.
pub const REMOTE_HOOK_LOG: &str = ".tddy/hooks.log";

pub use events::{WorkflowCompletePayload, WorkflowEvent};
pub use hints::{GoalHints, PermissionHint};
pub use ids::{GoalId, WorkflowState};
pub use progress::ProgressEvent;
pub use questions::{ClarificationQuestion, QuestionOption};
pub use session_type::{
    context_globs, is_no_agent_session_type, NO_AGENT_SESSION_TYPE, SHARED_CONTEXT_GLOBS,
};
