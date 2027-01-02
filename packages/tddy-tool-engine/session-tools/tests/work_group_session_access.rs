//! `#pr-groups` 5/5: the group-session tool is offered to one session per group — the one the group
//! records — and served only for that group's members.

use pretty_assertions::assert_eq;
use tddy_changeset_format::changeset::{
    AssignedPr, GithubPrStatus, GroupStack, WorkItem, WorkItemGroup, WorkQueue,
};
use tddy_tool_engine_session_tools::work_group_session_tools::{
    disk_allows_a_worktree, groups_led_by, member_worktree_branch,
    work_group_session_tools_offered_to, MemberWorktreeRefusal, WORK_GROUP_MEMBER_WORKTREE,
};
use tddy_tool_engine_session_tools::work_queue_access::{
    work_queue_tools_offered_to, WorkQueueAccess,
};

const GROUP_SESSION: &str = "sess-group";
const MEMBER_SESSION: &str = "sess-member";

fn a_member(id: &str, number: u64, merged: bool) -> WorkItem {
    WorkItem {
        node_id: id.to_string(),
        title: format!("PR #{number}"),
        branch: Some(format!("feat/{number}")),
        member_of: Some("g1".to_string()),
        pr: Some(AssignedPr {
            number,
            url: format!("https://github.com/acme/app/pull/{number}"),
            head_branch: format!("feat/{number}"),
        }),
        pr_status: merged.then(|| GithubPrStatus {
            phase: "merged".to_string(),
            url: None,
            error: None,
        }),
        ..WorkItem::default()
    }
}

/// g1 (session `sess-group`) holds n1 (merged) under n2 in a stack; n2 has its own session; n3 is
/// outside the group.
fn a_queue() -> WorkQueue {
    WorkQueue {
        version: 1,
        nodes: vec![
            a_member("n1", 1096, true),
            WorkItem {
                session_id: Some(MEMBER_SESSION.to_string()),
                ..a_member("n2", 1097, false)
            },
            WorkItem {
                node_id: "n3".to_string(),
                branch: Some("feat/other".to_string()),
                ..WorkItem::default()
            },
            WorkItem {
                node_id: "g1".to_string(),
                title: "#automations".to_string(),
                session_id: Some(GROUP_SESSION.to_string()),
                group: Some(WorkItemGroup {
                    stacks: vec![GroupStack {
                        number: Some(1100),
                        members: vec!["n1".to_string(), "n2".to_string()],
                    }],
                    free: vec![],
                }),
                ..WorkItem::default()
            },
        ],
        ..Default::default()
    }
}

fn names_offered_to(caller: &str) -> Vec<String> {
    work_group_session_tools_offered_to(&a_queue(), caller)
        .into_iter()
        .map(|tool| tool.name)
        .collect()
}

#[test]
fn only_the_session_recorded_on_a_group_is_offered_work_group_member_worktree() {
    // When
    let offered = [
        names_offered_to(GROUP_SESSION),
        names_offered_to(MEMBER_SESSION),
    ];

    // Then
    assert_eq!(
        offered,
        [vec![WORK_GROUP_MEMBER_WORKTREE.to_string()], vec![]]
    );
    assert_eq!(
        groups_led_by(&a_queue(), GROUP_SESSION),
        vec!["g1".to_string()]
    );
}

#[test]
fn the_queue_owner_is_not_offered_work_group_member_worktree() {
    // When — the owner's whole work-tool set
    let owner: Vec<String> = work_queue_tools_offered_to(Some(WorkQueueAccess::Owner))
        .into_iter()
        .map(|tool| tool.name)
        .collect();

    // Then
    assert!(
        !owner.iter().any(|name| name == WORK_GROUP_MEMBER_WORKTREE),
        "the owner works through member sessions: {owner:?}"
    );
}

#[test]
fn the_group_session_is_given_an_unmerged_members_branch() {
    // When
    let branch = member_worktree_branch(&a_queue(), GROUP_SESSION, "g1", "n2");

    // Then
    assert_eq!(branch, Ok("feat/1097".to_string()));
}

#[test]
fn a_member_worktree_is_refused_for_another_session_a_non_member_and_a_merged_member() {
    // When
    let refused = [
        member_worktree_branch(&a_queue(), MEMBER_SESSION, "g1", "n2"),
        member_worktree_branch(&a_queue(), GROUP_SESSION, "g1", "n3"),
        member_worktree_branch(&a_queue(), GROUP_SESSION, "g1", "n1"),
    ];

    // Then
    assert_eq!(
        refused,
        [
            Err(MemberWorktreeRefusal::NotTheGroupSession {
                group_id: "g1".to_string()
            }),
            Err(MemberWorktreeRefusal::NotAMember {
                item_id: "n3".to_string(),
                group_id: "g1".to_string()
            }),
            Err(MemberWorktreeRefusal::Merged {
                item_id: "n1".to_string()
            }),
        ]
    );
}

#[test]
fn low_disk_refuses_a_worktree_naming_the_free_space_and_the_floor() {
    // Given
    const GIB: u64 = 1024 * 1024 * 1024;

    // When
    let verdicts = (
        disk_allows_a_worktree(40 * GIB, 25 * GIB),
        disk_allows_a_worktree(12 * GIB, 25 * GIB),
    );

    // Then
    assert_eq!(verdicts.0, Ok(()));
    let refusal = verdicts.1.expect_err("12 GiB is under the floor");
    assert!(
        refusal.contains("12") && refusal.contains("25"),
        "names the free space and the floor: {refusal}"
    );
}
