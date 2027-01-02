//! What a work queue decides without git, GitHub or a store: its lineage and waves, its schedules,
//! its groups and their stacks, its items' statuses, links, files and annotations, and its numbering.

pub mod group_session;
pub mod group_stack_sync;
pub mod groups;
pub mod internal_status;
pub mod item_annotations;
pub mod item_files;
pub mod item_links;
pub mod item_reports;
pub mod item_signals;
pub mod line_branches;
pub mod lineage;
pub mod node_views;
pub mod numbering;
pub mod op_journal;
pub mod operator_decisions;
pub mod pr_changes;
pub mod pull_numbers;
pub mod readiness_holds;
pub mod schedule;
mod schedule_trunk;
pub mod sync_retry;
pub mod sync_wire;
pub mod target_staleness;
pub mod trunk_state;
pub mod waves;
pub mod worktree_state;
