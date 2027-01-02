//! How a tool's definition is written down.

use serde_json::Value;
use tddy_tool_engine_contract::ToolDef;

/// The tool `name`, described by `description` and taking arguments of `schema`.
pub fn tool_def(name: &str, description: &str, schema: Value) -> ToolDef {
    ToolDef {
        name: name.to_string(),
        description: description.to_string(),
        input_schema_json: schema.to_string(),
    }
}
