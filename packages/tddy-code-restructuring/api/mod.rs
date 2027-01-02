//! The interface of `tddy-code-restructuring`: what a caller that only reads a plan file, or relays
//! a run's account, needs.

pub mod plan_listing;

/// What a run that failed says in its account once every file it wrote is back to what it held before
/// the run. Until it is said, an operation the account reported as applied is still in the tree.
pub const RUN_UNDONE: &str =
    "the run failed: every file it wrote is back to what it held before the run";
