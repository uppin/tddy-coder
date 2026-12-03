//! Parsing the group tools' arguments (`#pr-groups` 1/5).

use pretty_assertions::assert_eq;
use serde_json::json;

use super::{
    work_group_op_of, GroupSlot, MemberSource, WorkGroupOp, WORK_GROUP_ADD_MEMBER,
    WORK_GROUP_CREATE, WORK_GROUP_MOVE_MEMBER,
};
use crate::work_queue_tools::args::StackToolArgs;

fn args(value: serde_json::Value) -> StackToolArgs {
    serde_json::from_value(value).expect("the arguments deserialise")
}

#[test]
fn add_member_takes_exactly_one_of_item_pull_or_stack() {
    // Given
    let by_pull = args(json!({ "group_id": "n9", "pull_number": 1097 }));
    let by_stack = args(json!({ "group_id": "n9", "stack_number": 1100 }));
    let by_two = args(json!({ "group_id": "n9", "item_id": "n2", "pull_number": 1097 }));
    let by_none = args(json!({ "group_id": "n9" }));

    // When
    let parsed = [by_pull, by_stack, by_two, by_none].map(|a| {
        work_group_op_of(WORK_GROUP_ADD_MEMBER, &a).map_err(|e| e.contains("exactly one"))
    });

    // Then
    assert_eq!(
        parsed,
        [
            Ok(WorkGroupOp::AddMember {
                group_id: "n9".to_string(),
                member: MemberSource::Pull(1097),
                into: GroupSlot::Free,
                position: None,
            }),
            Ok(WorkGroupOp::AddMember {
                group_id: "n9".to_string(),
                member: MemberSource::Stack(1100),
                into: GroupSlot::Free,
                position: None,
            }),
            Err(true),
            Err(true),
        ]
    );
}

#[test]
fn into_is_free_or_a_stack_index() {
    // Given
    let into_stack = args(json!({ "group_id": "n9", "item_id": "n2", "into": 1, "position": 0 }));
    let into_free = args(json!({ "group_id": "n9", "item_id": "n2", "into": "free" }));
    let into_nonsense = args(json!({ "group_id": "n9", "item_id": "n2", "into": "top" }));

    // When
    let parsed = [into_stack, into_free, into_nonsense]
        .map(|a| work_group_op_of(WORK_GROUP_MOVE_MEMBER, &a).map_err(|e| e.contains("into")));

    // Then
    assert_eq!(
        parsed,
        [
            Ok(WorkGroupOp::MoveMember {
                group_id: "n9".to_string(),
                item_id: "n2".to_string(),
                into: GroupSlot::Stack(1),
                position: Some(0),
            }),
            Ok(WorkGroupOp::MoveMember {
                group_id: "n9".to_string(),
                item_id: "n2".to_string(),
                into: GroupSlot::Free,
                position: None,
            }),
            Err(true),
        ]
    );
}

#[test]
fn create_needs_a_title_unless_it_turns_an_item_into_the_group() {
    // Given
    let from_item = args(json!({ "item_id": "n33", "stack_numbers": [1100] }));
    let fresh = args(json!({ "title": "#automations", "pull_numbers": [1099] }));
    let untitled = args(json!({ "pull_numbers": [1099] }));

    // When
    let parsed = [from_item, fresh, untitled]
        .map(|a| work_group_op_of(WORK_GROUP_CREATE, &a).map_err(|e| e.contains("title")));

    // Then
    assert_eq!(
        parsed,
        [
            Ok(WorkGroupOp::Create {
                title: String::new(),
                description: String::new(),
                item_id: Some("n33".to_string()),
                stack_numbers: vec![1100],
                pull_numbers: vec![],
            }),
            Ok(WorkGroupOp::Create {
                title: "#automations".to_string(),
                description: String::new(),
                item_id: None,
                stack_numbers: vec![],
                pull_numbers: vec![1099],
            }),
            Err(true),
        ]
    );
}
