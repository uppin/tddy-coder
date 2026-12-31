//! Why an automation was refused or could not be kept.

/// Why a store or engine call was refused. Each message names what was wrong, so a tool answer can
/// carry it verbatim.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AutomationError {
    #[error("invalid name: {0}")]
    InvalidName(String),
    #[error("invalid trigger: {0}")]
    InvalidTrigger(String),
    #[error("invalid action: {0}")]
    InvalidAction(String),
    #[error("a project keeps at most {limit} automations on this host")]
    TooMany { limit: usize },
    #[error("no automation {0} in this project")]
    NotFound(String),
    #[error("the automations store failed: {0}")]
    Store(String),
}
