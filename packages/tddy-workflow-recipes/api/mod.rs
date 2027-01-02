//! What a caller of the workflow recipes needs without the recipes: the port that finds a recipe
//! by its name, the session-artifact manifest and the port that finds one by recipe name, the port
//! for the goal schemas, the port that reads the goal reports, and the demo plan with the port that
//! reads it.The supported recipe names
//! are `tddy-agent-skills-start-slash`'s.
//!
//! The recipes are in `tddy-workflow-recipes`, which implements the ports; the program's wiring
//! injects them.

pub mod artifact_manifest;
pub mod demo_plan;
pub mod goal_reports;
pub mod goal_schemas;
pub mod recipe_resolver;
