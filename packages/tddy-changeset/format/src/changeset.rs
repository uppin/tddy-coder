//! The `changeset.yaml` manifest ([`model`]) and the work queue it can carry ([`work_queue`]).
//!
//! The manifest's reads and writes through the filesystem port and the stack a session owns on
//! disk stay in `tddy-changeset`, which re-exports these modules at their old paths.

pub mod item_worktree;
pub mod model;
pub mod work_queue;

pub use item_worktree::*;
pub use model::*;
pub use work_queue::*;
