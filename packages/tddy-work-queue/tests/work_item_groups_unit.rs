//! Work item groups (`#pr-groups` 1/5): a group item holds ordered stacks of member items, each
//! bottom first, then free members. Members are ordinary items recording `member_of`.

use pretty_assertions::assert_eq;
use tddy_changeset_api::api::changeset::{
    AssignedPr, LinkedSession, WorkItem, WorkItemFile, WorkQueue,
};
use tddy_work_queue::item_ops::groups::{
    add_member, create_group, forget_item, make_group, member_for_pull, members_in_order,
    move_member, remove_member, GroupError, MemberPlacement,
};

// ---------------------------------------------------------------------------------------------
// Builders
// ---------------------------------------------------------------------------------------------

fn an_item(id: &str) -> WorkItem {
    WorkItem {
        node_id: id.to_string(),
        title: format!("item {id}"),
        ..WorkItem::default()
    }
}

fn an_item_with_pr(id: &str, number: u64, head_branch: &str) -> WorkItem {
    WorkItem {
        branch: Some(head_branch.to_string()),
        pr: Some(AssignedPr {
            number,
            url: format!("https://github.com/acme/app/pull/{number}"),
            head_branch: head_branch.to_string(),
        }),
        ..an_item(id)
    }
}

fn a_queue_of(items: Vec<WorkItem>) -> WorkQueue {
    WorkQueue {
        version: 1,
        nodes: items,
        ..Default::default()
    }
}

/// A queue holding plain items `n1`..`n<count>` and an empty group, whose id is returned.
fn a_queue_with_a_group_and(count: usize) -> (WorkQueue, String) {
    let mut queue = a_queue_of((1..=count).map(|k| an_item(&format!("n{k}"))).collect());
    let group = create_group(&mut queue, "#automations", "the automations effort");
    (queue, group)
}

fn into_new_stack() -> MemberPlacement {
    MemberPlacement::NewStack { number: Some(1100) }
}

fn on_top_of_stack(index: usize) -> MemberPlacement {
    MemberPlacement::Stack {
        index,
        position: None,
    }
}

fn free() -> MemberPlacement {
    MemberPlacement::Free { position: None }
}

fn member_of(queue: &WorkQueue, item: &str) -> Option<String> {
    queue.node(item).and_then(|n| n.member_of.clone())
}

fn ids(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

// ---------------------------------------------------------------------------------------------
// Membership
// ---------------------------------------------------------------------------------------------

#[test]
fn a_group_holds_stacks_bottom_first_then_free_members() {
    // Given — a group with one stack (n1 under n2) and a free member n3
    let (mut queue, group) = a_queue_with_a_group_and(3);
    add_member(&mut queue, &group, "n1", into_new_stack()).expect("n1 starts the stack");
    add_member(&mut queue, &group, "n2", on_top_of_stack(0)).expect("n2 on top of n1");
    add_member(&mut queue, &group, "n3", free()).expect("n3 is free");

    // When
    let order = members_in_order(&queue, &group).expect("a group");

    // Then
    assert_eq!(order, ids(&["n1", "n2", "n3"]));
    assert_eq!(
        ["n1", "n2", "n3"].map(|item| member_of(&queue, item)),
        [Some(group.clone()), Some(group.clone()), Some(group)]
    );
}

#[test]
fn a_new_group_is_an_item_without_a_pr_or_a_branch() {
    // Given
    let mut queue = a_queue_of(vec![]);

    // When
    let group = create_group(&mut queue, "#automations", "the automations effort");

    // Then
    let item = queue
        .node(&group)
        .expect("the group is an item of the queue");
    assert_eq!(
        (
            item.is_group(),
            item.pr.clone(),
            item.branch.clone(),
            item.title.clone()
        ),
        (true, None, None, "#automations".to_string())
    );
}

#[test]
fn adding_an_item_that_is_already_in_another_group_is_refused() {
    // Given — n1 is a member of the first group
    let (mut queue, first) = a_queue_with_a_group_and(1);
    add_member(&mut queue, &first, "n1", free()).expect("n1 joins the first group");
    let second = create_group(&mut queue, "another effort", "");

    // When
    let refused = add_member(&mut queue, &second, "n1", free());

    // Then
    assert_eq!(
        refused,
        Err(GroupError::AlreadyAMember {
            item_id: "n1".to_string(),
            group_id: first.clone(),
        })
    );
    assert_eq!(member_of(&queue, "n1"), Some(first));
}

#[test]
fn a_group_cannot_be_a_member() {
    // Given
    let (mut queue, outer) = a_queue_with_a_group_and(0);
    let inner = create_group(&mut queue, "inner", "");

    // When
    let refused = add_member(&mut queue, &outer, &inner, free());

    // Then
    assert_eq!(refused, Err(GroupError::GroupCannotBeAMember(inner)));
}

#[test]
fn adding_to_an_item_that_is_not_a_group_is_refused() {
    // Given
    let mut queue = a_queue_of(vec![an_item("n1"), an_item("n2")]);

    // When
    let refused = add_member(&mut queue, "n1", "n2", free());

    // Then
    assert_eq!(refused, Err(GroupError::NotAGroup("n1".to_string())));
}

#[test]
fn placing_a_member_on_a_stack_the_group_does_not_have_is_refused() {
    // Given — a group with no stacks
    let (mut queue, group) = a_queue_with_a_group_and(1);

    // When
    let refused = add_member(&mut queue, &group, "n1", on_top_of_stack(2));

    // Then
    assert_eq!(
        refused,
        Err(GroupError::NoSuchStack {
            group_id: group,
            index: 2
        })
    );
}

#[test]
fn removing_a_member_detaches_it_and_keeps_the_item() {
    // Given
    let (mut queue, group) = a_queue_with_a_group_and(2);
    add_member(&mut queue, &group, "n1", into_new_stack()).expect("n1 joins");
    add_member(&mut queue, &group, "n2", on_top_of_stack(0)).expect("n2 joins");

    // When
    remove_member(&mut queue, &group, "n1").expect("n1 leaves");

    // Then
    assert_eq!(
        (
            members_in_order(&queue, &group).expect("a group"),
            member_of(&queue, "n1"),
            queue.node("n1").is_some()
        ),
        (ids(&["n2"]), None, true)
    );
}

#[test]
fn removing_an_item_that_is_not_a_member_is_refused() {
    // Given
    let (mut queue, group) = a_queue_with_a_group_and(1);

    // When
    let refused = remove_member(&mut queue, &group, "n1");

    // Then
    assert_eq!(
        refused,
        Err(GroupError::NotAMember {
            item_id: "n1".to_string(),
            group_id: group
        })
    );
}

#[test]
fn moving_a_member_between_a_stack_and_the_free_list_keeps_one_occurrence() {
    // Given — n1, n2 stacked; n3 free
    let (mut queue, group) = a_queue_with_a_group_and(3);
    add_member(&mut queue, &group, "n1", into_new_stack()).expect("n1 joins");
    add_member(&mut queue, &group, "n2", on_top_of_stack(0)).expect("n2 joins");
    add_member(&mut queue, &group, "n3", free()).expect("n3 joins");

    // When — n3 goes to the bottom of the stack, and n2 out to the free list
    move_member(
        &mut queue,
        &group,
        "n3",
        MemberPlacement::Stack {
            index: 0,
            position: Some(0),
        },
    )
    .expect("n3 moves into the stack");
    move_member(&mut queue, &group, "n2", free()).expect("n2 moves out");

    // Then
    assert_eq!(
        members_in_order(&queue, &group).expect("a group"),
        ids(&["n3", "n1", "n2"])
    );
}

// ---------------------------------------------------------------------------------------------
// Turning an existing item into a group
// ---------------------------------------------------------------------------------------------

#[test]
fn an_existing_prless_item_becomes_the_group_and_keeps_its_sessions_and_files() {
    // Given — n33 carries a session and a file but no PR
    let n33 = WorkItem {
        linked_sessions: vec![LinkedSession {
            session_id: "sess-plan".to_string(),
            daemon_instance_id: String::new(),
        }],
        files: vec![WorkItemFile {
            basename: "decisions.md".to_string(),
            size_bytes: 249,
        }],
        ..an_item("n33")
    };
    let mut queue = a_queue_of(vec![n33.clone()]);

    // When
    make_group(&mut queue, "n33").expect("n33 becomes a group");

    // Then
    let group = queue.node("n33").expect("still an item");
    assert_eq!(
        (
            group.is_group(),
            group.title.clone(),
            group.linked_sessions.clone(),
            group.files.clone()
        ),
        (true, n33.title, n33.linked_sessions, n33.files)
    );
}

#[test]
fn an_item_with_an_assigned_pr_cannot_become_a_group() {
    // Given
    let mut queue = a_queue_of(vec![an_item_with_pr("n1", 1096, "feat/automations-1")]);

    // When
    let refused = make_group(&mut queue, "n1");

    // Then
    assert!(
        matches!(&refused, Err(GroupError::CannotBecomeAGroup { item_id, .. }) if item_id == "n1"),
        "an item holding a PR is refused: {refused:?}"
    );
    assert!(!queue.node("n1").expect("still an item").is_group());
}

// ---------------------------------------------------------------------------------------------
// Reusing the items that already hold a PR
// ---------------------------------------------------------------------------------------------

#[test]
fn a_pull_number_reuses_the_item_holding_that_pr() {
    // Given
    let queue = a_queue_of(vec![
        an_item("n1"),
        an_item_with_pr("n2", 1097, "feat/automations-2"),
    ]);

    // When
    let holder = member_for_pull(&queue, 1097, "feat/automations-2");

    // Then
    assert_eq!(holder, Some("n2".to_string()));
}

#[test]
fn a_pull_number_reuses_the_item_standing_on_its_head_branch() {
    // Given — n1 records the branch but no assigned PR
    let queue = a_queue_of(vec![WorkItem {
        branch: Some("feat/automations-3".to_string()),
        ..an_item("n1")
    }]);

    // When
    let holder = member_for_pull(&queue, 1098, "feat/automations-3");

    // Then
    assert_eq!(holder, Some("n1".to_string()));
}

#[test]
fn a_pull_number_no_item_holds_has_no_holder() {
    // Given
    let queue = a_queue_of(vec![an_item_with_pr("n1", 1096, "feat/automations-1")]);

    // When
    let holder = member_for_pull(&queue, 1099, "feat/automations-4");

    // Then
    assert_eq!(holder, None);
}

// ---------------------------------------------------------------------------------------------
// Deleting
// ---------------------------------------------------------------------------------------------

#[test]
fn forgetting_a_group_detaches_its_members() {
    // Given
    let (mut queue, group) = a_queue_with_a_group_and(2);
    add_member(&mut queue, &group, "n1", into_new_stack()).expect("n1 joins");
    add_member(&mut queue, &group, "n2", free()).expect("n2 joins");

    // When — the group is about to be deleted
    forget_item(&mut queue, &group);

    // Then
    assert_eq!(
        (member_of(&queue, "n1"), member_of(&queue, "n2")),
        (None, None)
    );
}

#[test]
fn forgetting_a_member_removes_it_from_its_group() {
    // Given
    let (mut queue, group) = a_queue_with_a_group_and(2);
    add_member(&mut queue, &group, "n1", into_new_stack()).expect("n1 joins");
    add_member(&mut queue, &group, "n2", on_top_of_stack(0)).expect("n2 joins");

    // When — n1 is about to be deleted
    forget_item(&mut queue, "n1");

    // Then
    assert_eq!(
        members_in_order(&queue, &group).expect("a group"),
        ids(&["n2"])
    );
}

// ---------------------------------------------------------------------------------------------
// Wire shape
// ---------------------------------------------------------------------------------------------

#[test]
fn a_queue_written_before_groups_reads_with_no_group_and_no_membership() {
    // Given — a stored queue item with neither field
    let json = r#"{"version":1,"nodes":[{"node_id":"n1","title":"one"}]}"#;

    // When
    let queue: WorkQueue = serde_json::from_str(json).expect("an old queue parses");

    // Then
    let item = queue.node("n1").expect("the item");
    assert_eq!((item.group.clone(), item.member_of.clone()), (None, None));
}

#[test]
fn a_group_round_trips_through_the_queue_json() {
    // Given
    let (mut queue, group) = a_queue_with_a_group_and(2);
    add_member(&mut queue, &group, "n1", into_new_stack()).expect("n1 joins");
    add_member(&mut queue, &group, "n2", free()).expect("n2 joins");

    // When
    let read_back: WorkQueue =
        serde_json::from_str(&serde_json::to_string(&queue).expect("serialises")).expect("parses");

    // Then
    assert_eq!(read_back, queue);
}
