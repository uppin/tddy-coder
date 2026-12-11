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
    let registry =
        CodingAgentRegistry::load(&home.path().join("tools")).expect("the built-ins load");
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
    let resume = spec
        .render_run_argv(binary, &[("permission_mode", "plan")], &["resume"])
        .expect("resume renders");

    // Then
    assert_eq!(bare_start, vec!["/usr/local/bin/agy"]);
    assert_eq!(
        full_start,
        vec![
            "/usr/local/bin/agy",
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
        vec!["/usr/local/bin/agy", "--dangerously-skip-permissions"]
    );
    assert_eq!(
        resume,
        vec!["/usr/local/bin/agy", "--continue", "--mode", "plan"]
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
