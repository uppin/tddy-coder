//! The interface of `tddy-workflow-engine`: the `WorkflowRecipe` port and the engine ports.
//!
//! The graph controller, the resume rule, the composed prompts and the thread-local sinks stay in
//! the implementation.
//!
//! This file is the crate root of the `tddy_workflow_engine_api` crate: `mod.rs` beside it holds
//! the interface, and the implementation re-exports the crate.

#[path = "mod.rs"]
pub mod api;
