//! Listing the operations of a plan file, without the plan's codec.

/// One operation of a plan file, as the plan spells it. Text a plan leaves out is empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedOperation {
    pub id: String,
    pub kind: String,
    pub item: String,
    pub file: String,
    pub group: String,
}

/// Why a plan file's operations could not be listed.
#[derive(Debug, thiserror::Error)]
pub enum PlanListingError {
    #[error("not a restructure plan: {0}")]
    NotAPlan(String),
    #[error("an operation kind has no name")]
    UnnamedKind,
}

/// Lists the operations of a plan file's text, in plan order, with the ids the plan store gives
/// those that have none.
pub trait PlanListing: Send + Sync {
    fn operations(&self, jsonl: &str) -> Result<Vec<PlannedOperation>, PlanListingError>;
}
