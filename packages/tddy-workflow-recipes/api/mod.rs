//! What a caller of the workflow recipes needs without the recipes: the supported recipe names, the
//! session-artifact manifest and the port that finds one by recipe name, the port for the goal
//! schemas, and the demo plan with the port that reads it.
//!
//! The recipes are in `tddy-workflow-recipes`, which implements the ports; the program's wiring
//! injects them.

pub mod artifact_manifest;
pub mod demo_plan;
pub mod goal_schemas;
pub mod recipe_names;
