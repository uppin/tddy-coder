//! Acceptance tests: the server-side enforcement of subagent tool replacement, with the session
//! tool client the program installs.

use std::sync::Arc;

use serial_test::serial;
use tddy_session_tool_client::SessionToolFacilitatingDaemon;
use tddy_tools::server::PermissionServer;
use tddy_tools::session_ports::install_session_tool_client;

// ─── server-side enforcement of subagent tool replacement ───────────────────────
//
// Claude's --allowedTools/--disallowedTools gate the main agent, but the MCP server itself
// still advertised the full exec catalog. A tool a subagent `replaces` must be unreachable at
// the server too: the server must not advertise it, so no client can invoke it directly.

const IPC_SOCKET_ENV: &str = "TDDY_SANDBOX_TOOL_IPC";

/// Set the env that makes the server advertise exec tools (a session-tool transport) and wire a
/// single subagent whose `replaces` set is `replaced`, run `f`, then restore the env. Serial
/// tests only — these vars are process-global.
fn with_subagent_replacing<R>(replaced: &[&str], f: impl FnOnce() -> R) -> R {
    // As `tddy-tools` installs it at startup; a second install in this process is no error here.
    let _ = install_session_tool_client(Arc::new(SessionToolFacilitatingDaemon));
    let defs = format!(
        r#"[{{"name":"explorer","model":"m","base_url":"http://127.0.0.1:1","replaces":[{}]}}]"#,
        replaced
            .iter()
            .map(|t| format!("\"{t}\""))
            .collect::<Vec<_>>()
            .join(",")
    );
    std::env::set_var(IPC_SOCKET_ENV, "/tmp/tddy-test-ipc.sock");
    std::env::set_var("TDDY_SUBAGENT", "explorer");
    std::env::set_var("TDDY_SUBAGENTS_JSON", defs);
    let result = f();
    std::env::remove_var(IPC_SOCKET_ENV);
    std::env::remove_var("TDDY_SUBAGENT");
    std::env::remove_var("TDDY_SUBAGENTS_JSON");
    result
}

/// A tool a subagent declares it `replaces` must not appear in the MCP server's advertised tool
/// list — the server refuses to serve it, so a direct call is impossible regardless of Claude's
/// own allow/disallow lists.
#[test]
#[serial]
fn mcp_server_omits_replaced_exec_tools_from_its_advertised_catalog() {
    // Given / When
    let tools = with_subagent_replacing(&["Grep", "Glob", "SemanticSearch"], || {
        PermissionServer::new(tddy_fs_testing::disk_fs(), Default::default()).tool_names()
    });

    // Then
    for replaced in ["Grep", "Glob", "SemanticSearch"] {
        assert!(
            !tools.contains(&replaced.to_string()),
            "replaced tool {replaced} must not be advertised by the MCP server; got: {tools:?}"
        );
    }
}

/// Replacement removes only the replaced tools — every other exec tool the subagent did not
/// claim stays advertised.
#[test]
#[serial]
fn mcp_server_keeps_advertising_exec_tools_a_subagent_did_not_replace() {
    // Given / When
    let tools = with_subagent_replacing(&["Grep", "Glob", "SemanticSearch"], || {
        PermissionServer::new(tddy_fs_testing::disk_fs(), Default::default()).tool_names()
    });

    // Then
    for kept in ["Read", "Write", "Shell"] {
        assert!(
            tools.contains(&kept.to_string()),
            "non-replaced tool {kept} must still be advertised; got: {tools:?}"
        );
    }
}

/// With a subagent that replaces nothing, the full exec catalog stays advertised — enforcement
/// must not gratuitously drop tools.
#[test]
#[serial]
fn mcp_server_advertises_the_full_exec_catalog_when_nothing_is_replaced() {
    // Given / When
    let tools = with_subagent_replacing(&[], || {
        PermissionServer::new(tddy_fs_testing::disk_fs(), Default::default()).tool_names()
    });

    // Then
    assert!(
        tools.contains(&"Grep".to_string()),
        "Grep must be advertised when nothing is replaced; got: {tools:?}"
    );
}
