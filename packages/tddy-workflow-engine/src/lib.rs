//! The workflow engine: runs a recipe's goal graph against a coding backend, drives agent-led
//! transitions through the controller, caches actions, and chooses the goal a continuing session
//! resumes at.
//!
//! Extracted from `tddy-core`, which re-exports the module and its root items at their old paths.

pub mod workflow;

pub use tddy_workflow_engine_api::api;

// The backend, changeset, storage layer and tool-call channels the engine runs over, named at the
// `crate::` paths these modules used inside `tddy-core`.
use backend::SharedBackend;
use tddy_agent_backend_api::api::backend;
use tddy_changeset_api::api::{changeset, session_lifecycle, store};
use tddy_session_store_api::api::error;
use tddy_session_store_api::api::error::{ParseError, WorkflowError};
use tddy_toolcall_api::api as toolcall;

pub use crate::workflow::session_dir_relocation::find_git_root;
pub use workflow::{
    engine::WorkflowEngine,
    engines::RecipeEngines,
    graph::{ElicitationEvent, ExecutionResult, ExecutionStatus},
    ids::{GoalId, WorkflowState},
    recipe::{GoalHints, PermissionHint, WorkflowRecipe},
    session::{workflow_engine_storage_dir, WORKFLOW_ENGINE_STORAGE_SUBDIR},
    start_goal_for_session_continue, GoalOptions,
};
