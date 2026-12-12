//! Acceptance test: Antigravity PreToolUse orchestrator guard allows `tddy-tools` MCP calls and
//! MCP schema-cache reads, and denies native workspace read/search/subagent/foreign-MCP calls.

use std::path::Path;

use pretty_assertions::assert_eq;
use tddy_session_activity::antigravity_guard::{
    evaluate_antigravity_orchestrator_guard, AntigravityGuardDecision,
};

#[test]
fn orchestrator_guard_allows_tddy_tools_and_schema_cache_and_denies_native_tools() {
    // Given
    let cache_dir = Path::new("/home/ada/.gemini/antigravity-cli/mcp/tddy-tools");
    let allow_mcp = r#"{"hookEventName":"PreToolUse","toolCall":{"id":"c1","name":"call_mcp_tool","args":{"ServerName":"tddy-tools","ToolName":"ListSessions","Arguments":{}}}}"#;
    let allow_cache_read = r#"{"hookEventName":"PreToolUse","toolCall":{"id":"c2","name":"read_file","args":{"Path":"/home/ada/.gemini/antigravity-cli/mcp/tddy-tools/ListSessions.json"}}}"#;
    let deny_workspace_read = r#"{"hookEventName":"PreToolUse","toolCall":{"id":"c3","name":"read_file","args":{"Path":"/repo/src/lib.rs"}}}"#;
    let deny_traversal_read = r#"{"hookEventName":"PreToolUse","toolCall":{"id":"c4","name":"read_file","args":{"Path":"/home/ada/.gemini/antigravity-cli/mcp/tddy-tools/../../secret"}}}"#;
    let deny_grep = r#"{"hookEventName":"PreToolUse","toolCall":{"id":"c5","name":"grep_search","args":{"Query":"foo"}}}"#;
    let deny_find = r#"{"hookEventName":"PreToolUse","toolCall":{"id":"c6","name":"find_by_name","args":{"Pattern":"*"}}}"#;
    let deny_subagent = r#"{"hookEventName":"PreToolUse","toolCall":{"id":"c7","name":"invoke_subagent","args":{}}}"#;
    let deny_swarm =
        r#"{"hookEventName":"PreToolUse","toolCall":{"id":"c8","name":"swarm","args":{}}}"#;
    let deny_workflow =
        r#"{"hookEventName":"PreToolUse","toolCall":{"id":"c9","name":"run_workflow","args":{}}}"#;
    let deny_foreign_mcp = r#"{"hookEventName":"PreToolUse","toolCall":{"id":"c10","name":"call_mcp_tool","args":{"ServerName":"other-server","ToolName":"exec"}}}"#;

    // When / Then
    assert_eq!(
        evaluate_antigravity_orchestrator_guard(allow_mcp, Some(cache_dir)),
        AntigravityGuardDecision::Allow
    );
    assert_eq!(
        evaluate_antigravity_orchestrator_guard(allow_cache_read, Some(cache_dir)),
        AntigravityGuardDecision::Allow
    );

    for (label, payload) in [
        ("workspace read_file", deny_workspace_read),
        ("traversal read_file", deny_traversal_read),
        ("grep_search", deny_grep),
        ("find_by_name", deny_find),
        ("invoke_subagent", deny_subagent),
        ("swarm", deny_swarm),
        ("run_workflow", deny_workflow),
        ("foreign call_mcp_tool", deny_foreign_mcp),
    ] {
        assert!(
            matches!(
                evaluate_antigravity_orchestrator_guard(payload, Some(cache_dir)),
                AntigravityGuardDecision::Deny { .. }
            ),
            "expected Deny for {label}"
        );
    }
}
