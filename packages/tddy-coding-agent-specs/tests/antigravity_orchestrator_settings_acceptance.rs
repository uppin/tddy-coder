//! Acceptance test: Antigravity `settings_permissions` tool slot renders fail-closed `--settings` JSON.

use pretty_assertions::assert_eq;
use tddy_coding_agent_specs::embedded_spec;
use tddy_coding_agent_specs::slots::{render, SlotInputs};

#[test]
fn antigravity_settings_permissions_slot_renders_fail_closed_orchestrator_policy() {
    // Given
    let spec = embedded_spec("antigravity").expect("antigravity.yaml is built in");
    let dir = tempfile::tempdir().expect("tempdir");
    let workdir = dir.path().join("worktree");
    let scratch_dir = dir.path().join("session");
    let inputs = SlotInputs {
        workdir: workdir.clone(),
        scratch_dir: scratch_dir.clone(),
        mcp_server: None,
        allowed_tools: vec!["mcp(tddy-tools/*)".to_string()],
        denied_tools: vec![
            "write_file(*)".to_string(),
            "command(*)".to_string(),
            "execute_url(*)".to_string(),
        ],
        permission_prompt_tool: None,
        preamble: None,
        append_system_prompt_file: None,
        hooks: None,
        home: None,
        session_id: Some("sess-orch-1".to_string()),
    };

    // When
    let rendered = render(&tddy_fs_testing::DiskFs, &spec, &inputs)
        .expect("antigravity orchestrator slots render");

    // Then `--settings <scratch_dir>/agy-settings.json` is passed on argv
    let settings_path = scratch_dir.join("agy-settings.json");
    let expected_flag = settings_path.to_string_lossy().into_owned();
    let pairs: Vec<(&str, &str)> = rendered
        .argv_extra
        .chunks(2)
        .filter_map(|chunk| Some((chunk.first()?.as_str(), chunk.get(1)?.as_str())))
        .collect();
    assert!(
        pairs.contains(&("--settings", expected_flag.as_str())),
        "expected `--settings {}` in argv_extra: {:?}",
        settings_path.display(),
        rendered.argv_extra
    );

    // And the rendered settings file enforces fail-closed deny rules and workspace trust
    let (_path, settings_bytes) = rendered
        .files
        .iter()
        .find(|(path, _)| *path == settings_path)
        .unwrap_or_else(|| {
            panic!(
                "expected {} in rendered files, got {:?}",
                settings_path.display(),
                rendered.files.iter().map(|(p, _)| p).collect::<Vec<_>>()
            )
        });
    let settings: serde_json::Value =
        serde_json::from_slice(settings_bytes).expect("agy-settings.json parses as JSON");
    assert_eq!(settings["altScreenMode"], serde_json::json!("always"));
    assert_eq!(
        settings["trustedWorkspaces"],
        serde_json::json!([workdir.to_string_lossy()])
    );
    assert_eq!(
        settings["permissions"]["deny"],
        serde_json::json!(["write_file(*)", "command(*)", "execute_url(*)"])
    );
    assert_eq!(
        settings["permissions"]["allow"],
        serde_json::json!(["mcp(tddy-tools/*)"])
    );
}
