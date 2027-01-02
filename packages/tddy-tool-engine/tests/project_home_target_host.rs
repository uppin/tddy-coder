//! Every project-home tool that acts on a target session can name the host that session runs on,
//! and says so in its schema (`#start-parity` 1/9).
//!
//! Feature doc: docs/ft/daemon/project-concept.md § Project-home tools.

use serde_json::Value;
use tddy_tool_engine::project_home_git_tools::project_home_git_tool_defs;
use tddy_tool_engine::project_home_tools::project_home_tool_defs;
use tddy_tool_engine_session_tools::target_host::TARGET_DAEMON_INSTANCE_ID;
use tddy_tool_engine_session_tools::tool_names::{
    CLAIM_SESSION_TERMINAL, DELETE_SESSION, DESCRIBE_SESSION_START_OPTIONS, DIFF_SESSION_WORKTREE,
    GET_WORKTREE, LIST_WORKTREES, READ_SESSION_ACTIVITY, READ_SESSION_TERMINAL,
    READ_SESSION_TRANSCRIPT, READ_SESSION_WORKTREE, REFRESH_WORKTREE_DISK_USAGE,
    RELEASE_SESSION_TERMINAL, RESTORE_WORKTREE, RESUME_SESSION, SEND_SESSION_KEYS,
    SEND_SESSION_MESSAGE, SET_SESSION_MARK, TERMINATE_SESSION,
};
use tddy_tool_engine_session_tools::tool_rules::is_worktree_target_tool;

/// The tools that act on a target session: read, diff, the two worktree tools, the two follow
/// tools, the four terminal tools, terminate, refresh, the seven git tools, and the start-options describe,
/// which names the host it describes.
fn target_tool_schemas() -> Vec<(String, Value)> {
    project_home_tool_defs()
        .into_iter()
        .filter(|tool| {
            [
                READ_SESSION_WORKTREE,
                DIFF_SESSION_WORKTREE,
                LIST_WORKTREES,
                GET_WORKTREE,
                DESCRIBE_SESSION_START_OPTIONS,
                READ_SESSION_ACTIVITY,
                READ_SESSION_TRANSCRIPT,
                READ_SESSION_TERMINAL,
                CLAIM_SESSION_TERMINAL,
                SEND_SESSION_KEYS,
                RELEASE_SESSION_TERMINAL,
                TERMINATE_SESSION,
                REFRESH_WORKTREE_DISK_USAGE,
            ]
            .contains(&tool.name.as_str())
        })
        .chain(project_home_git_tool_defs())
        .map(|tool| {
            let schema = serde_json::from_str(&tool.input_schema_json).expect("the schema is JSON");
            (tool.name, schema)
        })
        .collect()
}

#[test]
fn every_target_tool_offers_the_targets_host_as_an_optional_described_string() {
    // Given
    let schemas = target_tool_schemas();
    assert_eq!(
        schemas.len(),
        20,
        "read, diff, the two worktree tools, the two follow tools, the four terminal tools, terminate, refresh, the seven git tools and the start-options describe"
    );

    for (name, schema) in schemas {
        // When
        let property = &schema["properties"][TARGET_DAEMON_INSTANCE_ID];

        // Then
        assert_eq!(
            property["type"], "string",
            "{name} offers no {TARGET_DAEMON_INSTANCE_ID}"
        );
        assert!(
            !property["description"]
                .as_str()
                .unwrap_or_default()
                .is_empty(),
            "{name}'s {TARGET_DAEMON_INSTANCE_ID} is not described"
        );
        let required: Vec<&str> = schema["required"]
            .as_array()
            .map(|r| r.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        assert!(
            !required.contains(&TARGET_DAEMON_INSTANCE_ID),
            "{name} must not require a host: empty is this host"
        );
    }
}

#[test]
fn worktree_tools_are_the_ones_that_need_a_checkout() {
    // Given every tool that reads, diffs, restores or runs git in a checkout, and the tools that act
    // on a session's agent instead
    let mut need_a_checkout: Vec<String> = [READ_SESSION_WORKTREE, DIFF_SESSION_WORKTREE]
        .map(str::to_string)
        .to_vec();
    need_a_checkout.push(RESTORE_WORKTREE.to_string());
    need_a_checkout.extend(
        project_home_git_tool_defs()
            .into_iter()
            .map(|tool| tool.name),
    );
    let act_on_the_agent = [
        READ_SESSION_TERMINAL,
        CLAIM_SESSION_TERMINAL,
        SEND_SESSION_KEYS,
        RELEASE_SESSION_TERMINAL,
        READ_SESSION_ACTIVITY,
        READ_SESSION_TRANSCRIPT,
        TERMINATE_SESSION,
        DELETE_SESSION,
        SET_SESSION_MARK,
        SEND_SESSION_MESSAGE,
        RESUME_SESSION,
    ];

    // When each is classified
    let misclassified: Vec<String> = need_a_checkout
        .iter()
        .filter(|name| !is_worktree_target_tool(name))
        .cloned()
        .chain(
            act_on_the_agent
                .iter()
                .filter(|name| is_worktree_target_tool(name))
                .map(|name| name.to_string()),
        )
        .collect();

    // Then the checkout tools are worktree tools and the agent tools are not
    assert_eq!(misclassified, Vec::<String>::new());
}
