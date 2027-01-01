//! What a caller of the project registry names.

mod handler;

pub use handler::ProjectHandler;
// The values and the store port are a contract, so the registry, a library, can implement it.
pub use tddy_projects_contract::{
    refuse_if_deleted, AccountAssignment, GitProgram, OrchestratorDefaults, ProjectData,
    ProjectLifecycle, ProjectStore,
};
