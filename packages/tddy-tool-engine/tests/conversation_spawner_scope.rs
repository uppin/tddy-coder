//! What a conversation spawner (a grill-me session) is offered for the sessions it started alone
//! (`#home-inbox` 11/11): `ReadSessionActivity`, so it can read the `request_id` its answer tools
//! need. The daemon's scope check — the target's changeset must name the spawner — is
//! `tddy-daemon-rpc`'s `spawner_read_scope_acceptance.rs`.

use pretty_assertions::assert_eq;
use tddy_tool_engine::project_home_tools::session_offered_catalog_for;
use tddy_tool_engine_api::api::session_tool_role::SessionToolRole;
use tddy_tool_engine_api::api::start_session_args::StartChoices;
use tddy_tool_engine_session_tools::tool_rules::{
    is_conversation_spawner_scoped_tool, is_conversation_spawner_tool,
};

#[test]
fn a_scoped_tool_is_one_the_spawner_is_offered_beside_its_six() {
    // Given a spawner's offered catalogue
    let offered: Vec<String> = session_offered_catalog_for(
        SessionToolRole::ConversationSpawner,
        &StartChoices {
            hosts: Vec::new(),
            recipes: Vec::new(),
            agents: Vec::new(),
            session_types: Vec::new(),
        },
    )
    .into_iter()
    .map(|tool| tool.name)
    .collect();

    // Then the scoped read is offered, as are the six it already had
    assert!(
        offered.iter().any(|tool| tool == "ReadSessionActivity"),
        "the spawner's tools: {offered:?}"
    );
    let six_and_the_read: Vec<&str> = [
        "StartSession",
        "GetSessionStart",
        "CancelSessionStart",
        "DescribeSessionStartOptions",
        "AnswerSessionPermission",
        "AnswerSessionQuestion",
        "ReadSessionActivity",
    ]
    .into_iter()
    .filter(|tool| is_conversation_spawner_tool(tool) || is_conversation_spawner_scoped_tool(tool))
    .collect();
    assert_eq!(six_and_the_read.len(), 7, "{six_and_the_read:?}");
}
