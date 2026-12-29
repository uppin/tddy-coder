//! The git plumbing port and the pure ref-name rule of a git caller.

mod plumbing;
mod refs;

pub use plumbing::GitPlumbing;
pub use refs::local_branch_name_for_remote;
