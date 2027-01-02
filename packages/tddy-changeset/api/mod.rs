//! What a caller of the changeset store needs without its deep behaviour: the changeset and
//! work-queue models, the agent-activity record types, `activity_notice`, `PendingQuestion`,
//! the participant metadata, the tab-roster types, the session path layout, the `.session.yaml`
//! record's reads and writes through the filesystem port, and the store itself — the changeset
//! and work-queue reads and writes, the session-directory creators, the work-queue graph
//! decisions and the lifecycle bootstrap (`store`).
//!
//! The values and codecs live in the format library (`tddy-changeset-format`), which this
//! interface re-exports; the graph methods of the work queue (`topo_order`,
//! `base_ref_for_spawn`) and the changeset file's I/O stay in the implementation.
//! `tddy-changeset` re-exports this interface at `tddy_changeset::api` and at every old module
//! path.

pub use tddy_changeset_format::{
    activity_notice, agent_activity, agent_conversation, branch_worktree_intent, changeset,
    orchestration_mark, pending_question, queue_sync_outbox, queue_sync_wire, session_agent,
    session_label, session_lifecycle, session_participant_metadata, session_target,
    session_work_queue, tab_roster, target_item_state, work_queue_store,
};

pub mod session_github_source;
pub mod session_metadata;
pub mod session_names;
pub mod store;
