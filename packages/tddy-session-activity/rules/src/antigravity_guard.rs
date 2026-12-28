//! Pure `PreToolUse` orchestrator guard policy for Antigravity CLI (`agy`) sessions.
//!
//! Blocks native search, filesystem, subagent, swarm, and foreign MCP tools while allowing
//! `tddy-tools` MCP calls and read-only MCP schema-cache lookups under
//! `~/.gemini/antigravity-cli/mcp/tddy-tools/`.

use std::path::Path;

/// Outcome of evaluating an Antigravity `PreToolUse` payload in orchestrator mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AntigravityGuardDecision {
    Allow,
    Deny { reason: String },
}

/// Evaluate `stdin_json` against `agy`'s orchestrator guard policy.
#[must_use]
pub fn evaluate_antigravity_orchestrator_guard(
    stdin_json: &str,
    mcp_cache_dir: Option<&Path>,
) -> AntigravityGuardDecision {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(stdin_json) else {
        return deny("orchestrator guard: unparseable PreToolUse payload");
    };
    let event = str_field(&value, &["hookEventName", "hook_event_name"]).unwrap_or_default();
    if !event.is_empty() && event != "PreToolUse" {
        return AntigravityGuardDecision::Allow;
    }
    let Some(tool_call) = value.get("toolCall").or_else(|| value.get("tool_call")) else {
        // Claude-shaped payloads carry `tool_name` at the top level.
        let name = str_field(&value, &["tool_name", "toolName"]).unwrap_or_default();
        return decide(name, &value, mcp_cache_dir);
    };
    let name = str_field(tool_call, &["name", "tool_name", "toolName"]).unwrap_or_default();
    let args = tool_call
        .get("args")
        .or_else(|| tool_call.get("input"))
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    decide(name, &args, mcp_cache_dir)
}

fn deny(reason: &str) -> AntigravityGuardDecision {
    AntigravityGuardDecision::Deny {
        reason: reason.to_string(),
    }
}

fn str_field<'a>(value: &'a serde_json::Value, keys: &[&str]) -> Option<&'a str> {
    keys.iter()
        .find_map(|key| value.get(key).and_then(serde_json::Value::as_str))
}

fn decide(
    tool_name: &str,
    args: &serde_json::Value,
    mcp_cache_dir: Option<&Path>,
) -> AntigravityGuardDecision {
    match tool_name {
        "call_mcp_tool" => {
            let server = str_field(args, &["ServerName", "server_name", "serverName", "server"])
                .unwrap_or_default();
            if server == "tddy-tools" {
                AntigravityGuardDecision::Allow
            } else {
                deny(&format!(
                    "orchestrator guard: MCP calls are limited to tddy-tools, not `{server}`; use tddy-tools"
                ))
            }
        }
        "read_file" => {
            let path = str_field(args, &["Path", "path", "file_path", "filePath"])
                .unwrap_or_default();
            match mcp_cache_dir {
                Some(cache) if is_under(Path::new(path), cache) => {
                    AntigravityGuardDecision::Allow
                }
                _ => deny(
                    "orchestrator guard: native read_file is denied outside the tddy-tools MCP schema cache; use tddy-tools",
                ),
            }
        }
        "" => deny("orchestrator guard: PreToolUse without a tool name is denied"),
        other => deny(&format!(
            "orchestrator guard: native tool `{other}` is denied for an orchestrator; use tddy-tools"
        )),
    }
}

/// Whether `path` stays under `dir` after resolving `.` and `..` lexically.
fn is_under(path: &Path, dir: &Path) -> bool {
    let normalized = normalize(path);
    let base = normalize(dir);
    !base.as_os_str().is_empty() && normalized.starts_with(base)
}

fn normalize(path: &Path) -> std::path::PathBuf {
    use std::path::Component;
    let mut out = std::path::PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}
