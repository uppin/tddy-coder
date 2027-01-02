//! The work-item link tools (`#workqueue` 6/14). What a link means for access is pinned in
//! `whole/wiring-tests/tests/work_item_link_access.rs`, which links through the queue crate.

use pretty_assertions::assert_eq;
use serde_json::Value;
use tddy_tool_engine_session_tools::work_item_link_tools::{
    work_item_link_tool_defs, WORK_ITEM_ASSIGN_PR, WORK_ITEM_LINK_SESSION,
    WORK_ITEM_LINK_TOOL_NAMES, WORK_ITEM_UNASSIGN_PR, WORK_ITEM_UNLINK_SESSION,
};

fn required_of(name: &str) -> Vec<String> {
    let def = work_item_link_tool_defs()
        .into_iter()
        .find(|def| def.name == name)
        .unwrap_or_else(|| panic!("{name} is defined"));
    let schema: Value = serde_json::from_str(&def.input_schema_json).expect("a JSON schema");
    let mut required: Vec<String> =
        serde_json::from_value(schema["required"].clone()).unwrap_or_default();
    required.sort();
    required
}

#[test]
fn the_link_tools_are_defined_in_order() {
    // When
    let names: Vec<String> = work_item_link_tool_defs()
        .into_iter()
        .map(|def| def.name)
        .collect();

    // Then
    assert_eq!(names, WORK_ITEM_LINK_TOOL_NAMES.map(String::from).to_vec());
}

#[test]
fn the_link_tools_take_an_item_and_a_pr_or_a_session() {
    assert_eq!(
        [
            required_of(WORK_ITEM_ASSIGN_PR),
            required_of(WORK_ITEM_UNASSIGN_PR),
            required_of(WORK_ITEM_LINK_SESSION),
            required_of(WORK_ITEM_UNLINK_SESSION),
        ],
        [
            vec!["item_id".to_string(), "pull_number".to_string()],
            vec!["item_id".to_string()],
            vec!["item_id".to_string(), "session_id".to_string()],
            vec!["item_id".to_string(), "session_id".to_string()],
        ]
    );
}
