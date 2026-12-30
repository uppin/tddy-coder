//! Pluggable workflow definitions (`WorkflowRecipe`). The port is the interface's
//! ([`crate::api::recipe`]); this module keeps it at the path the engine's callers name.

pub use crate::api::{WorkflowEventSender, WorkflowRecipe};

/// The per-goal hints a recipe hands a backend. Defined in [`tddy_workflow::hints`]; republished
/// here for the callers that named this path.
pub use tddy_workflow::{GoalHints, PermissionHint};
