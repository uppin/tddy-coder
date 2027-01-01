//! The `changeset.yaml` manifest and the work queue it can carry.
//!
//! The manifest's values and the work-queue records are the format library's
//! (`tddy_changeset_format::changeset`), re-exported here where the module has always lived; the
//! reads and writes through the filesystem port are the `:api`'s store
//! (`tddy_changeset_api::api::store`), re-exported here at the old paths, and the merge into the
//! graph context ([`merge`]) is this crate's. The work queue's graph decisions are the
//! [`WorkQueueGraph`] trait of the `:api`'s store; this module holds the trait's implementation
//! over the format library's `WorkQueue`.

pub use tddy_changeset_format::changeset::{model, work_queue};

mod io;
mod merge;

pub use io::*;
pub use merge::*;
pub use model::*;
pub use tddy_changeset_api::api::store::{
    link_work_item_to_session, read_session_stack, read_stack_with_resolved_branches,
    resolve_stack_node_branch, sync_stack_node_from_child, update_stack_atomic,
};
pub use work_queue::*;

pub use tddy_changeset_api::api::store::WorkQueueGraph;

pub(crate) mod goal_model;
pub(crate) mod session_entries;
#[cfg(test)]
mod stack_tests;
