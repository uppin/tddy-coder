//! The Connect JSON each `tddy-tools remote` command prints.

use super::*;

// ── Connect JSON of a decoded response ───────────────────────────────────────────────────────────
//
// What each command prints, and the field it reads, is the JSON encoding of its response. That
// encoding is the canonical proto3 mapping: a field is written under its camelCase name only when
// it is not the proto3 default. The builders below write the same keys and leave out the same
// defaults, so the output is what the CLI printed before its requests and responses were protobuf.

/// One Connect-JSON object, built field by field.
#[derive(Default)]
struct ConnectJson(serde_json::Map<String, serde_json::Value>);

impl ConnectJson {
    /// A string field, written only when non-empty.
    fn text(mut self, name: &str, value: &str) -> Self {
        if !value.is_empty() {
            self.0.insert(name.to_string(), value.into());
        }
        self
    }

    /// A bool field, written only when true.
    fn flag(mut self, name: &str, value: bool) -> Self {
        if value {
            self.0.insert(name.to_string(), value.into());
        }
        self
    }

    /// A message field, written only when present.
    fn message(mut self, name: &str, value: Option<serde_json::Value>) -> Self {
        if let Some(value) = value {
            self.0.insert(name.to_string(), value);
        }
        self
    }

    /// A repeated field, written only when non-empty.
    fn repeated(mut self, name: &str, values: Vec<serde_json::Value>) -> Self {
        if !values.is_empty() {
            self.0
                .insert(name.to_string(), serde_json::Value::Array(values));
        }
        self
    }

    fn into_value(self) -> serde_json::Value {
        serde_json::Value::Object(self.0)
    }
}

pub(super) fn list_tools_json(response: &ListExecToolsResponse) -> serde_json::Value {
    let tools = response.tools.iter().map(tool_def_json).collect();
    ConnectJson::default().repeated("tools", tools).into_value()
}

fn tool_def_json(tool: &ToolDef) -> serde_json::Value {
    ConnectJson::default()
        .text("name", &tool.name)
        .text("description", &tool.description)
        .text("inputSchemaJson", &tool.input_schema_json)
        .into_value()
}

pub(super) fn start_session_json(response: &StartSessionResponse) -> serde_json::Value {
    ConnectJson::default()
        .text("sessionId", &response.session_id)
        .text("livekitRoom", &response.livekit_room)
        .text("livekitUrl", &response.livekit_url)
        .text("livekitServerIdentity", &response.livekit_server_identity)
        .message(
            "branchConflict",
            response.branch_conflict.as_ref().map(branch_conflict_json),
        )
        .into_value()
}

fn branch_conflict_json(conflict: &BranchConflict) -> serde_json::Value {
    ConnectJson::default()
        .text("branch", &conflict.branch)
        .message("owner", conflict.owner.as_ref().map(branch_session_json))
        .text("suggestedBranchName", &conflict.suggested_branch_name)
        .into_value()
}

fn branch_session_json(owner: &BranchSession) -> serde_json::Value {
    ConnectJson::default()
        .flag("exists", owner.exists)
        .text("sessionId", &owner.session_id)
        .flag("isActive", owner.is_active)
        .text("status", &owner.status)
        .into_value()
}

pub(super) fn connect_session_json(response: &ConnectSessionResponse) -> serde_json::Value {
    ConnectJson::default()
        .text("livekitRoom", &response.livekit_room)
        .text("livekitUrl", &response.livekit_url)
        .text("livekitServerIdentity", &response.livekit_server_identity)
        .into_value()
}

pub(super) fn execute_tool_json(response: &ExecuteToolResponse) -> serde_json::Value {
    ConnectJson::default()
        .text("resultJson", &response.result_json)
        .flag("isError", response.is_error)
        .text("errorMessage", &response.error_message)
        .text("jobId", &response.job_id)
        .flag("jobRunning", response.job_running)
        .into_value()
}
