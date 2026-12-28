//! A group follows its GitHub stack (`#pr-groups` 4/5): the difference between a group stack and
//! GitHub's, and applying it through the membership ops. These exercise `#pr-groups` 1/5's ops for
//! real (a behaviour need on it).

use std::collections::BTreeMap;

use pretty_assertions::assert_eq;
use tddy_changeset_api::api::changeset::{AssignedPr, WorkItem, WorkQueue};
use tddy_github_api::api::stacks::{GithubStack, StackPull};
use tddy_work_queue::item_ops::group_stack_sync::{
    apply_stack_change, followed_stacks, stack_change, stack_sync_badge_text, StackChange,
};
use tddy_work_queue::item_ops::groups::{
    add_member, create_group, members_in_order, MemberPlacement,
};

fn an_item_on_pr(id: &str, number: u64) -> WorkItem {
    WorkItem {
        node_id: id.to_string(),
        title: format!("PR #{number}"),
        branch: Some(format!("feat/{number}")),
        pr: Some(AssignedPr {
            number,
            url: format!("https://github.com/acme/app/pull/{number}"),
            head_branch: format!("feat/{number}"),
        }),
        ..WorkItem::default()
    }
}

fn a_pull(number: u64) -> StackPull {
    StackPull {
        number,
        head_branch: format!("feat/{number}"),
        head_sha: format!("sha-{number}"),
        url: format!("https://github.com/acme/app/pull/{number}"),
    }
}

fn github_stack_of(pulls: &[u64]) -> GithubStack {
    GithubStack {
        number: 1100,
        base_ref: "master".to_string(),
        open: true,
        pulls: pulls.iter().copied().map(a_pull).collect(),
    }
}

/// n1 (#1096) under n2 (#1097) in the group's stack #1100; n3 (#1103) is a plain item. Returns the
/// queue and the group's id.
fn a_grouped_stack_1100() -> (WorkQueue, String) {
    let mut queue = WorkQueue {
        version: 1,
        nodes: vec![
            an_item_on_pr("n1", 1096),
            an_item_on_pr("n2", 1097),
            an_item_on_pr("n3", 1103),
        ],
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
    (queue, group)
}

#[test]
fn a_pr_added_upstream_is_reported_at_its_position() {
    // Given
    let (queue, group) = a_grouped_stack_1100();

    // When — #1110 sits between #1096 and #1097 on GitHub
    let change = stack_change(
        &queue,
        &group,
        0,
        Some(&github_stack_of(&[1096, 1110, 1097])),
    )
    .expect("a followed stack");

    // Then
    assert_eq!(
        change,
        StackChange {
            stack_number: 1100,
            added: vec![(1, a_pull(1110))],
            ..Default::default()
        }
    );
}

#[test]
fn a_pr_removed_upstream_is_reported_removed() {
    // Given
    let (queue, group) = a_grouped_stack_1100();

    // When
    let change =
        stack_change(&queue, &group, 0, Some(&github_stack_of(&[1097]))).expect("a followed stack");

    // Then
    assert_eq!(
        change,
        StackChange {
            stack_number: 1100,
            removed: vec![1096],
            ..Default::default()
        }
    );
}

#[test]
fn a_reordered_stack_is_reported_reordered_and_an_unchanged_one_is_empty() {
    // Given
    let (queue, group) = a_grouped_stack_1100();

    // When
    let reordered = stack_change(&queue, &group, 0, Some(&github_stack_of(&[1097, 1096])))
        .expect("a followed stack");
    let unchanged = stack_change(&queue, &group, 0, Some(&github_stack_of(&[1096, 1097])))
        .expect("a followed stack");

    // Then
    assert_eq!((reordered.reordered, unchanged.is_empty()), (true, true));
}

#[test]
fn applying_a_change_adds_new_prs_reuses_existing_items_and_detaches_removed_ones() {
    // Given — upstream, #1096 left and #1103 (already item n3) joined on top
    let (mut queue, group) = a_grouped_stack_1100();
    let github = github_stack_of(&[1097, 1103]);
    let change = stack_change(&queue, &group, 0, Some(&github)).expect("a followed stack");
    let item_for_pull = BTreeMap::from([(1103, "n3".to_string())]);

    // When
    apply_stack_change(
        &mut queue,
        &group,
        0,
        Some(&github),
        &change,
        &item_for_pull,
    )
    .expect("applied");

    // Then — n2 then n3 on the stack; n1 detached but still in the queue
    assert_eq!(
        (
            members_in_order(&queue, &group).expect("a group"),
            queue.node("n1").map(|n| n.member_of.clone()),
        ),
        (vec!["n2".to_string(), "n3".to_string()], Some(None))
    );
}

#[test]
fn a_gone_stack_keeps_its_members_and_forgets_its_number() {
    // Given — GitHub no longer has stack #1100
    let (mut queue, group) = a_grouped_stack_1100();
    let change = stack_change(&queue, &group, 0, None).expect("a followed stack");

    // When
    apply_stack_change(&mut queue, &group, 0, None, &change, &BTreeMap::new()).expect("applied");

    // Then
    let stack = &queue
        .node(&group)
        .and_then(|g| g.group.clone())
        .expect("a group")
        .stacks[0];
    assert_eq!(
        (change.gone, stack.number, stack.members.clone()),
        (true, None, vec!["n1".to_string(), "n2".to_string()])
    );
}

#[test]
fn the_follower_watches_every_numbered_stack_of_every_group() {
    // Given — a numbered stack, plus an unnumbered one in the same group
    let (mut queue, group) = a_grouped_stack_1100();
    add_member(
        &mut queue,
        &group,
        "n3",
        MemberPlacement::NewStack { number: None },
    )
    .expect("n3 starts an unregistered stack");

    // When
    let followed = followed_stacks(&queue);

    // Then
    assert_eq!(followed, vec![(group, 0, 1100)]);
}

#[test]
fn the_stack_sync_badge_names_the_stack_and_the_prs_in_and_out() {
    // Given
    let change = StackChange {
        stack_number: 1105,
        added: vec![(2, a_pull(1110))],
        removed: vec![1103],
        ..Default::default()
    };

    // When
    let text = stack_sync_badge_text(&change);

    // Then
    assert_eq!(text, "stack #1105: +#1110 −#1103");
}
