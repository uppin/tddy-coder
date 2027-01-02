//! The work item group tools (`#pr-groups` 1/5): advertised in order, taking a group and naming a
//! member by exactly one of item, PR or stack.

use pretty_assertions::assert_eq;
use serde_json::Value;
use tddy_tool_engine_session_tools::work_group_tools::{
    is_work_group_read_tool, work_group_tool_defs, WORK_GROUP_ADD_MEMBER, WORK_GROUP_MOVE_MEMBER,
    WORK_GROUP_REMOVE_MEMBER, WORK_GROUP_STATUS, WORK_GROUP_TOOL_NAMES,
};

fn required_of(name: &str) -> Vec<String> {
    let def = work_group_tool_defs()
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
fn the_five_group_tools_are_advertised_in_order() {
    // When
    let names: Vec<String> = work_group_tool_defs()
        .into_iter()
        .map(|def| def.name)
        .collect();

    // Then
    assert_eq!(names, WORK_GROUP_TOOL_NAMES.map(String::from).to_vec());
}

#[test]
fn every_group_tool_but_create_names_its_group() {
    // When
    let required = [
        WORK_GROUP_ADD_MEMBER,
        WORK_GROUP_REMOVE_MEMBER,
        WORK_GROUP_MOVE_MEMBER,
        WORK_GROUP_STATUS,
    ]
    .map(required_of);

    // Then
    assert_eq!(
        required,
        [
            vec!["group_id".to_string()],
            vec!["group_id".to_string(), "item_id".to_string()],
            vec![
                "group_id".to_string(),
                "into".to_string(),
                "item_id".to_string()
            ],
            vec!["group_id".to_string()],
        ]
    );
}

#[test]
fn only_the_group_status_is_a_read() {
    // When
    let reads: Vec<&str> = WORK_GROUP_TOOL_NAMES
        .into_iter()
        .filter(|name| is_work_group_read_tool(name))
        .collect();

    // Then
    assert_eq!(reads, vec![WORK_GROUP_STATUS]);
}
