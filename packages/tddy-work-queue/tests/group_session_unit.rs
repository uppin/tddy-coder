//! `#pr-groups` 5/5: what a group's one session starts on and reads.

use pretty_assertions::assert_eq;
use tddy_changeset_api::api::changeset::{AssignedPr, GithubPrStatus, WorkItem, WorkQueue};
use tddy_work_queue::group_session::{
    brief_members, first_unmerged_member, group_session_brief, BriefMember,
};
use tddy_work_queue::item_ops::groups::{add_member, create_group, MemberPlacement};

fn an_item_on_pr(id: &str, number: u64, merged: bool) -> WorkItem {
    WorkItem {
        node_id: id.to_string(),
        title: format!("PR #{number}"),
        branch: Some(format!("feat/{number}")),
        pr: Some(AssignedPr {
            number,
            url: format!("https://github.com/acme/app/pull/{number}"),
            head_branch: format!("feat/{number}"),
        }),
        pr_status: Some(GithubPrStatus {
            phase: if merged { "merged" } else { "open" }.to_string(),
            url: None,
            error: None,
        }),
        ..WorkItem::default()
    }
}

/// `#automations`: #1096 (merged) under #1097 (parent n1) in a stack; #1099 free.
fn the_automations_group() -> (WorkQueue, String) {
    let mut queue = WorkQueue {
        version: 1,
        nodes: vec![
            an_item_on_pr("n1", 1096, true),
            WorkItem {
                parents: vec!["n1".to_string()],
                ..an_item_on_pr("n2", 1097, false)
            },
            an_item_on_pr("n4", 1099, false),
        ],
        ..Default::default()
    };
    let group = create_group(
        &mut queue,
        "#automations",
        "idle events and the automations engine",
    );
    add_member(
        &mut queue,
        &group,
        "n1",
        MemberPlacement::NewStack { number: Some(1100) },
    )
    .unwrap();
    add_member(
        &mut queue,
        &group,
        "n2",
        MemberPlacement::Stack {
            index: 0,
            position: None,
        },
    )
    .unwrap();
    add_member(
        &mut queue,
        &group,
        "n4",
        MemberPlacement::Free { position: None },
    )
    .unwrap();
    (queue, group)
}

#[test]
fn the_group_session_starts_on_the_first_unmerged_member() {
    // Given
    let (queue, group) = the_automations_group();

    // When
    let first = first_unmerged_member(&queue, &group);

    // Then — #1096 has merged, so #1097
    assert_eq!(first, Some("n2".to_string()));
}

#[test]
fn a_group_whose_members_all_merged_has_no_member_to_start_on() {
    // Given
    let mut queue = WorkQueue {
        version: 1,
        nodes: vec![an_item_on_pr("n1", 1096, true)],
        ..Default::default()
    };
    let group = create_group(&mut queue, "done", "");
    add_member(
        &mut queue,
        &group,
        "n1",
        MemberPlacement::Free { position: None },
    )
    .unwrap();

    // When
    let first = first_unmerged_member(&queue, &group);

    // Then
    assert_eq!(first, None);
}

#[test]
fn the_brief_lists_every_member_in_group_order_with_pr_branch_base_and_phase() {
    // Given
    let (queue, group) = the_automations_group();

    // When
    let members = brief_members(&queue, &group, "master");

    // Then — n2's parent merged, so its base is the trunk
    assert_eq!(
        members,
        vec![
            BriefMember {
                item_id: "n1".to_string(),
                pull_number: Some(1096),
                branch: Some("feat/1096".to_string()),
                base: "master".to_string(),
                phase: "merged".to_string(),
            },
            BriefMember {
                item_id: "n2".to_string(),
                pull_number: Some(1097),
                branch: Some("feat/1097".to_string()),
                base: "master".to_string(),
                phase: "open".to_string(),
            },
            BriefMember {
                item_id: "n4".to_string(),
                pull_number: Some(1099),
                branch: Some("feat/1099".to_string()),
                base: "master".to_string(),
                phase: "open".to_string(),
            },
        ]
    );
}

#[test]
fn the_brief_names_the_group_its_members_the_two_tools_and_the_operators_prompt() {
    // Given
    let (queue, group) = the_automations_group();

    // When
    let brief =
        group_session_brief(&queue, &group, "master", Some("sweep the stack")).expect("a brief");

    // Then
    for expected in [
        "#automations",
        "idle events and the automations engine",
        "#1096",
        "#1097",
        "#1099",
        "work_group_member_worktree",
        "work_group_status",
        "sweep the stack",
    ] {
        assert!(
            brief.contains(expected),
            "the brief names {expected}:\n{brief}"
        );
    }
}
