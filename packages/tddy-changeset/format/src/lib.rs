//! The changeset record values and their file codecs: the `changeset.yaml` manifest and its
//! work queue, the work-queue records and their on-disk store, `.session.yaml`'s record, the
//! agent-activity records, the tab roster, the pending question, the participant metadata
//! block, the branch-intent validation, and the unified session directory's path layout.
//!
//! Every disk reach goes through the filesystem port (`tddy-fs`); the crate holds no domain
//! decision of its own. Extracted from `tddy-changeset`, which re-exports it through its `:api`
//! and at every old module path.

pub mod activity_notice;
pub mod agent_activity;
pub mod agent_conversation;
pub mod agent_run_record;
pub mod branch_worktree_intent;
pub mod changeset;
pub mod elapsed_format;
pub mod orchestration_mark;
pub mod pending_question;
pub mod queue_sync_outbox;
pub mod queue_sync_wire;
pub mod session_agent;
pub mod session_display_name;
pub mod session_entries;
pub mod session_label;
pub mod session_lifecycle;
pub mod session_metadata;
pub mod session_participant_metadata;
pub mod session_target;
pub mod session_work_queue;
pub mod session_work_queue_files;
pub mod tab_roster;
pub mod target_item_state;
pub mod work_queue_store;

pub use session_metadata::SessionMetadata;
