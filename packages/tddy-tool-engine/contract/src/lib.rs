//! The values every tool family of `tddy-tool-engine` answers with.
//!
//! A contract part: a tool's definition as it is listed, and the outcome of a call of one.

mod outcome;

pub use outcome::ToolOutcome;

/// A tool exposed by `ListExecTools` and dispatched by the engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolDef {
    pub name: String,
    pub description: String,
    pub input_schema_json: String,
}
