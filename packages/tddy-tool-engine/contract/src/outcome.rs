//! What a tool call answers.

/// Outcome of a tool execution.
pub struct ToolOutcome {
    pub result_json: String,
    pub is_error: bool,
    pub error_message: String,
    /// The task ID for this invocation (equals `job_id` when `job_running`, otherwise the
    /// task_id of the completed task).
    pub job_id: String,
    /// True immediately after a background shell job is launched.
    pub job_running: bool,
}

impl ToolOutcome {
    /// A successful call answering `result_json`.
    pub fn ok(result_json: impl Into<String>) -> Self {
        Self {
            result_json: result_json.into(),
            is_error: false,
            error_message: String::new(),
            job_id: String::new(),
            job_running: false,
        }
    }

    /// A failed call, its result `{ "error": msg }`.
    pub fn err(msg: impl Into<String>) -> Self {
        let m = msg.into();
        Self {
            result_json: serde_json::json!({ "error": m }).to_string(),
            is_error: true,
            error_message: m,
            job_id: String::new(),
            job_running: false,
        }
    }

    /// Like [`Self::err`], but the result JSON is already built — the caller pinned a shape the
    /// plain `{ "error": msg }` wrapper cannot carry (e.g. an occurrence count beside the
    /// error). The message still comes from the JSON's `"error"` key, so `error_message` says
    /// what the result says.
    pub fn err_json(result: serde_json::Value) -> Self {
        let msg = result
            .get("error")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string();
        Self {
            result_json: result.to_string(),
            is_error: true,
            error_message: msg,
            job_id: String::new(),
            job_running: false,
        }
    }
}
