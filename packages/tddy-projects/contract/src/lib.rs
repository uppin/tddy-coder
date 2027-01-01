//! What a project row is and the port its registry is reached through: the values and
//! [`ProjectStore`], with no storage behind them.

mod project;
mod store;

pub use project::{
    refuse_if_deleted, AccountAssignment, OrchestratorDefaults, ProjectData, ProjectLifecycle,
};
pub use store::{GitProgram, ProjectStore};
