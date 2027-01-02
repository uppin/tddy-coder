//! Acceptance tests: tddy-tools relay dispatch — Phase 4 (PRD: docs/ft/daemon/remote-codebase-mode.md).
//!
//! AC15/AC18/AC19: when TDDY_REMOTE_* env vars are set and a relay is reachable,
//! `dispatch_dynamic_tool` must forward the call to the relay's ExecuteTool RPC and return
//! the relay's response — not the "relay not yet implemented" stub error.
//!
//! AC (hard-deny): when TDDY_REMOTE_SESSION_ID is set, native fs/shell tools (Write, Edit,
//! NotebookEdit) must be hard-denied even if they are not in the allowlist, so an agent in remote
//! mode cannot accidentally write local files. The predicate that classifies them moved to
//! `tddy_tool_engine::dynamic_proxy` with the rest of the remote-codebase tool surface, and is
//! covered there.

use serde_json::{json, Value};
use std::collections::HashSet;

/// Verify that `dispatch_dynamic_tool` does NOT return the stub "not yet implemented" message
/// when `TDDY_REMOTE_SESSION_ID` and `TDDY_REMOTE_DAEMON_URL` are set.
///
/// The stub currently always returns `{"error": "tool '...' relay not yet implemented"}`.
/// After Phase 4, when env vars are set it must attempt an actual HTTP call to the relay.
/// (The call will fail if no relay is listening, but it must fail with a connection/RPC error —
/// not the hardcoded "not yet implemented" string.)
#[tokio::test]
async fn dispatch_dynamic_tool_does_not_return_stub_error_when_env_set() {
    // Given — use a port that is very unlikely to have a listener; expect connection error,
    // NOT the hardcoded "relay not yet implemented" stub.
    // As `tddy-tools` installs it at startup.
    let _ = tddy_tools::session_ports::install_session_tool_client(std::sync::Arc::new(
        tddy_session_tool_client::SessionToolFacilitatingDaemon,
    ));
    std::env::set_var("TDDY_REMOTE_SESSION_ID", "test-session-dispatch-123");
    std::env::set_var("TDDY_REMOTE_DAEMON_URL", "http://127.0.0.1:19731");

    // When
    let result =
        tddy_tools::server::dispatch_dynamic_tool("Read", json!({"path": "src/main.rs"})).await;

    std::env::remove_var("TDDY_REMOTE_SESSION_ID");
    std::env::remove_var("TDDY_REMOTE_DAEMON_URL");

    // Then
    let parsed: Value =
        serde_json::from_str(&result).expect("dispatch_dynamic_tool must return valid JSON");

    // The stub returns this exact string — after Phase 4, this message must NOT appear.
    let error_msg = parsed.get("error").and_then(|v| v.as_str()).unwrap_or("");
    assert!(
        !error_msg.contains("relay not yet implemented"),
        "dispatch_dynamic_tool must attempt a real relay call when env vars are set; \
         got stub error: {}",
        result
    );
}

/// Verify `build_dynamic_tool_list` does NOT include any native fs/shell tools by default —
/// the names must come exclusively from the daemon catalog passed in.
#[tokio::test]
async fn build_dynamic_tool_list_does_not_inject_native_tools() {
    // Given
    let catalog = vec![tddy_tools::mcp_primitives::RemoteToolDef {
        name: "Read".to_string(),
        description: "Remote read".to_string(),
        input_schema_json: r#"{"type":"object"}"#.to_string(),
    }];

    // When
    let tools = tddy_tools::server::build_dynamic_tool_list(&catalog)
        .await
        .expect("build must not fail");

    // Then
    let names: HashSet<String> = tools.iter().map(|t| t.name.to_string()).collect();

    // These native tool names must NOT appear unless explicitly in the catalog.
    let forbidden_native = ["Bash", "Edit", "NotebookEdit", "WebFetch", "WebSearch"];
    for native in &forbidden_native {
        assert!(
            !names.contains(*native),
            "native tool '{}' must not appear in dynamic tool list; got names: {:?}",
            native,
            names
        );
    }
}
