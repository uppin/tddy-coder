//! Acceptance: `specs/antigravity.yaml` is a built-in coding agent for the Antigravity CLI (`agy`)
//! declaring the `antigravity-cli` session type, argv template, effort levels, permission modes,
//! `antigravity-models` listing command, `.gemini` home dir, terminal-paste turn input, and host placement.

use std::path::Path;

use pretty_assertions::assert_eq;
use tddy_coding_agent_specs::{
    CodingAgentRegistry, EffortCarry, EffortSlot, LaunchKind, Placement, PlacementError,
    TurnInputSlot,
};

fn the_builtin_registry() -> (tempfile::TempDir, CodingAgentRegistry) {
    let home = tempfile::tempdir().unwrap();
    let registry = CodingAgentRegistry::load(&tddy_fs_testing::DiskFs, &home.path().join("tools"))
        .expect("the built-ins load");
    (home, registry)
}

#[test]
fn antigravity_yaml_loads_with_its_session_type_and_product() {
    // Given
    let (_home, registry) = the_builtin_registry();

    // When
    let spec = registry
        .get("antigravity")
        .expect("antigravity is built in");
    let session = registry
        .session_type("antigravity-cli")
        .expect("antigravity-cli is declared");

    // Then
    assert_eq!(session.label, "Antigravity");
    assert_eq!(session.launch, LaunchKind::AgentCli);
    assert_eq!(session.tool_id, "antigravity");
    assert_eq!(spec.product(), "Antigravity");
    assert_eq!(
        registry
            .for_session_type("antigravity-cli")
            .map(|s| s.id.as_str()),
        Some("antigravity")
    );
}

#[test]
fn antigravity_yaml_renders_start_and_resume_argv() {
    // Given
    let (_home, registry) = the_builtin_registry();
    let spec = registry
        .get("antigravity")
        .expect("antigravity is built in");
    let binary = Path::new("/usr/local/bin/agy");

    // When
    let bare_start = spec
        .render_run_argv(binary, &[], &[])
        .expect("bare start renders");
    let full_start = spec
        .render_run_argv(
            binary,
            &[
                ("model", "gemini-4-neon-high"),
                ("prompt", "fix bug"),
                ("permission_mode", "accept-edits"),
            ],
            &[],
        )
        .expect("full start renders");
    let skip_permissions_start = spec
        .render_run_argv(
            binary,
            &[("permission_mode", "accept-edits")],
            &["dangerously_skip_permissions"],
        )
        .expect("dangerously_skip_permissions start renders");
    let resume_with_conversation = spec
        .render_run_argv(
            binary,
            &[("conversation_id", "conv-123"), ("permission_mode", "plan")],
            &["resume"],
        )
        .expect("resume with conversation_id renders");
    let resume_fallback = spec
        .render_run_argv(binary, &[("permission_mode", "plan")], &["resume"])
        .expect("fallback resume renders");

    // Then
    assert_eq!(
        bare_start,
        vec![
            "/usr/local/bin/agy",
            "--settings",
            ".agents/permissions/antigravity.json"
        ]
    );
    assert_eq!(
        full_start,
        vec![
            "/usr/local/bin/agy",
            "--settings",
            ".agents/permissions/antigravity.json",
            "--model",
            "gemini-4-neon-high",
            "--prompt-interactive",
            "fix bug",
            "--mode",
            "accept-edits",
        ]
    );
    assert_eq!(
        skip_permissions_start,
        vec![
            "/usr/local/bin/agy",
            "--settings",
            ".agents/permissions/antigravity.json",
            "--dangerously-skip-permissions"
        ]
    );
    assert_eq!(
        resume_with_conversation,
        vec![
            "/usr/local/bin/agy",
            "--settings",
            ".agents/permissions/antigravity.json",
            "--conversation",
            "conv-123",
            "--mode",
            "plan",
        ]
    );
    assert_eq!(
        resume_fallback,
        vec![
            "/usr/local/bin/agy",
            "--settings",
            ".agents/permissions/antigravity.json",
            "--continue",
            "--mode",
            "plan"
        ]
    );
}

#[test]
fn antigravity_yaml_declares_effort_permission_modes_models_home_dirs_turn_input_and_host_placement(
) {
    // Given
    let (_home, registry) = the_builtin_registry();
    let spec = registry
        .get("antigravity")
        .expect("antigravity is built in");

    // When / Then
    assert_eq!(
        spec.effort(),
        Some(&EffortSlot {
            levels: vec![
                "none".to_string(),
                "low".to_string(),
                "medium".to_string(),
                "high".to_string(),
                "xhigh".to_string(),
                "max".to_string(),
            ],
            default: None,
            carry: EffortCarry::Flag("--effort".to_string()),
        })
    );
    assert_eq!(
        spec.agent.permission_modes,
        vec![
            "auto".to_string(),
            "accept-edits".to_string(),
            "plan".to_string(),
        ]
    );
    assert_eq!(
        spec.model_listing_argv(Path::new("/usr/local/bin/agy")),
        Some(Ok((
            vec!["/usr/local/bin/agy".to_string(), "models".to_string()],
            "antigravity-models".to_string(),
        )))
    );
    assert_eq!(spec.home_dirs(), &[".gemini".to_string()]);
    assert_eq!(
        spec.turn_input(),
        Some(&TurnInputSlot::TerminalPaste {
            submit_key: "Enter".to_string(),
        })
    );
    assert_eq!(spec.require_placement(Placement::Host), Ok(()));
    assert_eq!(
        spec.require_placement(Placement::Jail),
        Err(PlacementError::NotPlaced {
            tool: "antigravity".to_string(),
            placement: Placement::Jail,
            placements: vec![Placement::Host],
        })
    );
}

#[test]
fn antigravity_hooks_slot_renders_overlay_hooks_json_and_add_dir_args() {
    // Given
    let (_home, registry) = the_builtin_registry();
    let spec = registry
        .get("antigravity")
        .expect("antigravity is built in");
    let dir = tempfile::tempdir().expect("tempdir");
    let workdir = dir.path().join("worktree");
    let scratch_dir = dir.path().join("scratch");
    let overlay_dir = workdir.join(".tddy/agy/sess-agy-1");
    let inputs = tddy_coding_agent_specs::slots::SlotInputs {
        workdir: workdir.clone(),
        scratch_dir,
        mcp_server: None,
        allowed_tools: Vec::new(),
        denied_tools: Vec::new(),
        permission_prompt_tool: None,
        preamble: None,
        append_system_prompt_file: None,
        hooks: Some(tddy_agent_backend_hooks::claude_hooks::HookCommandParams {
            tddy_tools_path: "/usr/local/bin/tddy-tools",
            daemon_url: "http://127.0.0.1:8899",
            session_id: "sess-agy-1",
            os_user: "ada",
            hook_token: "tok-agy",
            daemon_socket: None,
            answer_wait_secs: 120,
            remote_log: None,
            route_env: &[],
            orchestrator_guard: false,
        }),
        home: None,
        session_id: None,
    };

    // When
    let rendered = tddy_coding_agent_specs::slots::render(&tddy_fs_testing::DiskFs, spec, &inputs)
        .expect("antigravity slots render");

    // Then
    pretty_assertions::assert_eq!(
        rendered.argv_extra,
        vec![
            "--add-dir".to_string(),
            overlay_dir.to_string_lossy().into_owned(),
        ]
    );
    let expected_path = overlay_dir.join(".agents/hooks.json");
    let (_path, hooks_bytes) = rendered
        .files
        .iter()
        .find(|(path, _)| *path == expected_path)
        .unwrap_or_else(|| {
            panic!(
                "expected rendered file at {}; got {:?}",
                expected_path.display(),
                rendered
                    .files
                    .iter()
                    .map(|(p, _)| p.clone())
                    .collect::<Vec<_>>()
            )
        });
    let hooks_json: serde_json::Value =
        serde_json::from_slice(hooks_bytes).expect("hooks.json parses as JSON");
    for event in ["SessionStart", "PreToolUse", "PostToolUse", "Stop"] {
        let command = hooks_json["hooks"][event][0]["hooks"][0]["command"]
            .as_str()
            .unwrap_or_else(|| panic!("missing command for {event} in hooks.json: {hooks_json}"));
        assert!(
            command.contains("/usr/local/bin/tddy-tools session-hook"),
            "{event} command missing binary+subcommand: {command}"
        );
        for required_flag in [
            "--protocol antigravity",
            "--session sess-agy-1",
            "--daemon http://127.0.0.1:8899",
            "--os-user ada",
            "--hook-token tok-agy",
            &format!("--event {event}"),
        ] {
            assert!(
                command.contains(required_flag),
                "{event} command missing {required_flag:?}: {command}"
            );
        }
    }
}
