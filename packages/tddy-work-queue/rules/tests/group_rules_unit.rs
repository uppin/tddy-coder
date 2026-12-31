//! How dependencies, waves and schedules treat a group (`#pr-groups` 1/5): its members are the
//! units; the group carries no needs and no schedule of its own.

use pretty_assertions::assert_eq;
use tddy_changeset_format::changeset::{ScheduleKind, WorkItem, WorkQueue};
use tddy_work_queue_rules::groups::{add_member, create_group, MemberPlacement};
use tddy_work_queue_rules::lineage::{dependencies_of, set_dependencies, LineageError};
use tddy_work_queue_rules::schedule::{arm, arm_group, ScheduleError};
use tddy_work_queue_rules::waves::{group_waves, queue_waves, wave_items};

fn an_item(id: &str) -> WorkItem {
    WorkItem {
        node_id: id.to_string(),
        title: format!("item {id}"),
        ..WorkItem::default()
    }
}

/// `n1`, `n2`, `n3`, `n4` and a group holding `n1` under `n2` in a stack and `n3` free; `n4` is a
/// plain item outside the group. Returns the queue and the group's id.
fn a_queue_with_a_grouped_stack() -> (WorkQueue, String) {
    let mut queue = WorkQueue {
        version: 1,
        nodes: ["n1", "n2", "n3", "n4"].into_iter().map(an_item).collect(),
        ..Default::default()
    };
    let group = create_group(&mut queue, "#automations", "");
    add_member(
        &mut queue,
        &group,
        "n1",
        MemberPlacement::NewStack { number: Some(1100) },
    )
    .expect("n1 joins");
    add_member(
        &mut queue,
        &group,
        "n2",
        MemberPlacement::Stack {
            index: 0,
            position: None,
        },
    )
    .expect("n2 joins");
    add_member(
        &mut queue,
        &group,
        "n3",
        MemberPlacement::Free { position: None },
    )
    .expect("n3 joins");
    (queue, group)
}

fn merge() -> ScheduleKind {
    ScheduleKind::Merge { skip_review: false }
}

#[test]
fn dependencies_on_a_group_are_refused() {
    // Given
    let (mut queue, group) = a_queue_with_a_grouped_stack();

    // When
    let refused = set_dependencies(&mut queue, &group, vec!["n4".to_string()]);

    // Then
    assert_eq!(refused, Err(LineageError::Group(group)));
}

#[test]
fn a_need_naming_a_group_is_refused() {
    // Given
    let (mut queue, group) = a_queue_with_a_grouped_stack();

    // When
    let refused = set_dependencies(&mut queue, "n4", vec![group.clone()]);

    // Then
    assert_eq!(refused, Err(LineageError::Group(group)));
    assert_eq!(dependencies_of(&queue), vec![]);
}

#[test]
fn waves_are_derived_over_the_items_with_groups_left_out() {
    // Given
    let (queue, _group) = a_queue_with_a_grouped_stack();

    // When
    let items = wave_items(&queue);

    // Then
    assert_eq!(items, vec!["n1", "n2", "n3", "n4"]);
}

#[test]
fn a_groups_wave_is_the_highest_wave_of_its_members() {
    // Given — n2 needs n4, so n2 is wave 2 and the group's members span waves 1 and 2
    let (mut queue, group) = a_queue_with_a_grouped_stack();
    set_dependencies(&mut queue, "n2", vec!["n4".to_string()]).expect("n2 needs n4");
    let items = wave_items(&queue);
    let derived = queue_waves(&items, &dependencies_of(&queue), &[]).expect("acyclic");

    // When
    let group_wave = group_waves(&queue, &derived.waves);

    // Then
    assert_eq!(group_wave, vec![(group, 2)]);
}

#[test]
fn a_group_without_members_is_wave_zero() {
    // Given
    let mut queue = WorkQueue::default();
    let group = create_group(&mut queue, "empty", "");

    // When
    let group_wave = group_waves(&queue, &[]);

    // Then
    assert_eq!(group_wave, vec![(group, 0)]);
}

#[test]
fn arming_a_merge_on_a_group_arms_each_open_member_in_group_order() {
    // Given — n1 and n3 have open PRs; n2 does not
    let (mut queue, group) = a_queue_with_a_grouped_stack();

    // When
    let armed = arm_group(
        &mut queue,
        &group,
        merge(),
        |item| item == "n1" || item == "n3",
        "2026-12-03T10:00:00Z",
        "orchestrator",
    )
    .expect("a merge is armed on the members");

    // Then
    assert_eq!(
        armed.iter().map(|s| s.item_id.as_str()).collect::<Vec<_>>(),
        vec!["n1", "n3"]
    );
    assert!(
        queue.schedules.iter().all(|s| s.item_id != group),
        "the group itself carries no schedule: {:?}",
        queue.schedules
    );
}

#[test]
fn arming_a_propagation_on_a_group_is_refused_naming_its_members() {
    // Given
    let (mut queue, group) = a_queue_with_a_grouped_stack();

    // When
    let refused = arm_group(
        &mut queue,
        &group,
        ScheduleKind::Propagate,
        |_| true,
        "2026-12-03T10:00:00Z",
        "orchestrator",
    );

    // Then
    assert_eq!(
        refused,
        Err(ScheduleError::Group {
            group_id: group,
            members: vec!["n1".to_string(), "n2".to_string(), "n3".to_string()],
        })
    );
}

#[test]
fn arming_a_group_as_one_item_is_refused() {
    // Given
    let (mut queue, group) = a_queue_with_a_grouped_stack();

    // When
    let refused = arm(
        &mut queue,
        &group,
        merge(),
        "2026-12-03T10:00:00Z",
        "orchestrator",
    );

    // Then
    assert!(
        matches!(&refused, Err(ScheduleError::Group { group_id, .. }) if *group_id == group),
        "a group is armed through arm_group: {refused:?}"
    );
}
