//! A target child's reporting guidance (#host-launch 4/5): it names the target's
//! `tddy-tools send`, as a local child's does — the hook-log append is the shim's
//! business, not the agent's. Feature:
//! docs/dev/1-WIP/2026-12-13-host-launch-tools-shim-prd.md

use tddy_agent_launch::back_channel::{
    back_channel_for, BackChannel, BackChannelInputs, ChildPlacement,
};
use tddy_coding_agent_specs::CodingAgentSpec;

fn an_agent() -> CodingAgentSpec {
    // A built-in spec; the channel choice under test is the placement's, not its.
    let tools = tempfile::tempdir().expect("a tools directory");
    let registry =
        tddy_coding_agent_specs::load_agent_registry(&tddy_fs_testing::DiskFs, tools.path())
            .expect("the built-in agents load");
    tddy_coding_agent_specs::coding_agent_spec_of(registry.get("opencode").expect("registered"))
        .expect("a coding agent")
}

#[test]
fn a_target_child_is_told_to_report_with_tddy_tools_send() {
    // Given a child on a target, with its hook token and worktree
    let agent = an_agent();
    let placement = ChildPlacement::of(Some(std::path::Path::new("/home/coder/tree")), Some("tok"))
        .expect("a target placement");

    // When its back channel is chosen
    let channel = back_channel_for(&BackChannelInputs {
        orchestrator_session_id: "orchestrator-1",
        orchestrator_agent: &agent,
        child_agent: &agent,
        placement,
    });

    // Then it is the tddy-tools channel, not the hook-log append
    assert_eq!(channel, BackChannel::ToolsSend);
}

#[test]
fn the_target_guidance_names_tddy_tools_and_never_says_the_machine_has_none() {
    // Given the guidance for a target child
    let agent = an_agent();
    let reports = tddy_agent_launch::back_channel::ReportsTo {
        orchestrator_session_id: "orchestrator-1".to_string(),
        orchestrator_agent: Some(&agent),
    };

    // When it is rendered
    let guidance = reports
        .guidance_at(
            &agent,
            Some(std::path::Path::new("/home/coder/tree")),
            Some("tok"),
        )
        .expect("guidance is rendered");

    // Then it sends with tddy-tools, and the old no-tddy-tools wording is gone
    assert!(
        guidance.contains("tddy-tools send --to orchestrator-1"),
        "{guidance}"
    );
    assert!(!guidance.contains("has no `tddy-tools`"), "{guidance}");
}
