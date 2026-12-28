//! What a caller of the project registry names.

mod handler;
mod project;
mod store;

pub use handler::ProjectHandler;
pub use project::{
    refuse_if_deleted, AccountAssignment, OrchestratorDefaults, ProjectData, ProjectLifecycle,
};
pub use store::{GitProgram, ProjectStore};
