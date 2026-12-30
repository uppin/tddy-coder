//! The port for the goal schemas: structured agent output is validated against them.

use std::path::Path;

use tddy_fs_contract::Fs;

/// A single validation error with instance path and message.
#[derive(Debug, Clone)]
pub struct SchemaError {
    pub instance_path: String,
    pub schema_path: String,
    pub message: String,
}

#[derive(Debug)]
pub enum SchemaManifestError {
    Parse(String),
}

impl std::fmt::Display for SchemaManifestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SchemaManifestError::Parse(s) => write!(f, "schema manifest: {}", s),
        }
    }
}

impl std::error::Error for SchemaManifestError {}

/// The JSON Schemas of the workflow goals.
pub trait GoalSchemas: Send + Sync {
    /// The raw JSON Schema of a goal, or `None` if the goal has none.
    fn schema(&self, goal: &str) -> Option<&'static str>;

    /// Validates a JSON string against the goal's schema.
    fn validate_output(&self, goal: &str, json_str: &str) -> Result<(), Vec<SchemaError>>;

    /// The tip to show with validation errors.
    fn validation_error_tip(&self, goal: &str) -> String;

    /// Writes the goal schema and all common schemas to `out_path`.
    fn write_schema_to_path(&self, fs: &dyn Fs, goal: &str, out_path: &Path)
        -> std::io::Result<()>;

    /// The goal names the schema manifest registers.
    fn registered_goals(&self) -> Result<Vec<String>, SchemaManifestError>;
}
