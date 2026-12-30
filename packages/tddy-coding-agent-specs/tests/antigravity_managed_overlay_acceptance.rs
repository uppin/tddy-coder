//! Acceptance test: Antigravity managed overlay renders mcp_config.json, AGENTS.md, and hooks.json with a single deduplicated `--add-dir`.

use std::collections::BTreeMap;

use pretty_assertions::assert_eq;
use tddy_agent_backend_hooks::claude_hooks::HookCommandParams;
use tddy_coding_agent_specs::embedded_spec;
use tddy_coding_agent_specs::slots::{render, McpServerCommand, SlotInputs};

#[test]
fn antigravity_overlay_renders_mcp_instructions_and_hooks_with_one_add_dir() {
    // Given the built-in antigravity spec, an appended prompt file, an MCP server with TDDY_* env, and hooks
    let spec = embedded_spec("antigravity").expect("antigravity.yaml is built in");
    let dir = tempfile::tempdir().expect("tempdir");
    let workdir = dir.path().join("worktree");
    let scratch_dir = dir.path().join("scratch");
    let prompt_file = dir.path().join("managed-prompt.md");
    let prompt_text = "# Managed workflow guidance\nUse TDD workflow tools.\n";
    std::fs::write(&prompt_file, prompt_text).expect("write prompt_file");

    let overlay_dir = workdir.join(".tddy/agy/sess-managed-1");
    let inputs = SlotInputs {
        workdir: workdir.clone(),
        scratch_dir,
        mcp_server: Some(McpServerCommand {
            name: "tddy-tools".to_string(),
            command: "/opt/tddy/tddy-tools".into(),
            args: vec!["--mcp".to_string()],
            env: BTreeMap::from([
                ("TDDY_SESSION_ID".to_string(), "sess-managed-1".to_string()),
                ("TDDY_SOCKET".to_string(), "/tmp/tddy-mcp.sock".to_string()),
            ]),
            cwd: None,
        }),
        allowed_tools: Vec::new(),
        denied_tools: Vec::new(),
        permission_prompt_tool: None,
        preamble: None,
        append_system_prompt_file: Some(prompt_file),
        hooks: Some(HookCommandParams {
            tddy_tools_path: "/opt/tddy/tddy-tools",
            daemon_url: "http://127.0.0.1:8899",
            session_id: "sess-managed-1",
            os_user: "ada",
            hook_token: "tok-agy",
            daemon_socket: None,
            answer_wait_secs: 120,
            remote_log: None,
            route_env: &[],
            orchestrator_guard: false,
        }),
        home: None,
        session_id: Some("sess-managed-1".to_string()),
    };

    // When slots are rendered for Antigravity
    let rendered = render(&tddy_fs_testing::DiskFs, &spec, &inputs)
        .expect("antigravity managed overlay slots render");

    // Then `--add-dir <overlay_dir>` appears once (deduplicated across hooks, MCP, and instructions)
    assert_eq!(
        rendered.argv_extra,
        vec![
            "--add-dir".to_string(),
            overlay_dir.to_string_lossy().into_owned(),
        ]
    );

    // And `.agents/mcp_config.json` configures tddy-tools with no timeout and background wait tools
    let mcp_path = overlay_dir.join(".agents/mcp_config.json");
    let (_path, mcp_bytes) = rendered
        .files
        .iter()
        .find(|(path, _)| *path == mcp_path)
        .unwrap_or_else(|| {
            panic!(
                "expected {} in rendered files, got {:?}",
                mcp_path.display(),
                rendered.files.iter().map(|(p, _)| p).collect::<Vec<_>>()
            )
        });
    let mcp_json: serde_json::Value =
        serde_json::from_slice(mcp_bytes).expect("mcp_config.json parses as JSON");
    let server = &mcp_json["mcpServers"]["tddy-tools"];
    assert_eq!(server["command"], serde_json::json!("/opt/tddy/tddy-tools"));
    assert_eq!(server["args"], serde_json::json!(["--mcp"]));
    assert_eq!(
        server["env"]["TDDY_SESSION_ID"],
        serde_json::json!("sess-managed-1")
    );
    assert_eq!(
        server["env"]["TDDY_SOCKET"],
        serde_json::json!("/tmp/tddy-mcp.sock")
    );
    assert_eq!(server["timeoutSeconds"], serde_json::json!(-1));
    for tool_name in [
        "WaitSessionWatchEvents",
        "WaitProjectNotifications",
        "WaitForTask",
    ] {
        assert_eq!(
            server["tools"][tool_name]["background"],
            serde_json::json!("always"),
            "expected background: always on {tool_name} in {mcp_json}"
        );
    }

    // And `AGENTS.md` in the overlay carries the managed prompt text
    let agents_md_path = overlay_dir.join("AGENTS.md");
    let (_path, agents_bytes) = rendered
        .files
        .iter()
        .find(|(path, _)| *path == agents_md_path)
        .unwrap_or_else(|| {
            panic!(
                "expected {} in rendered files, got {:?}",
                agents_md_path.display(),
                rendered.files.iter().map(|(p, _)| p).collect::<Vec<_>>()
            )
        });
    assert_eq!(String::from_utf8_lossy(agents_bytes), prompt_text);
}
