//! Who may use a session's work queue (`#workqueue` 5/14): the owner has every work tool, a session an
//! item links to may read the queue, and nobody else may do anything — whatever their role. The access
//! functions take no role at all.

use pretty_assertions::assert_eq;
use tddy_changeset_format::changeset::{WorkItem, WorkQueue};
use tddy_tool_engine_session_tools::work_item_annotation_tools::WORK_ITEM_ANNOTATION_TOOL_NAMES;
use tddy_tool_engine_session_tools::work_item_file_tools::WORK_ITEM_FILE_TOOL_NAMES;
use tddy_tool_engine_session_tools::work_item_git_tools::WORK_ITEM_GIT_TOOL_NAMES;
use tddy_tool_engine_session_tools::work_item_link_tools::WORK_ITEM_LINK_TOOL_NAMES;
use tddy_tool_engine_session_tools::work_item_open_pr_tools::{
    WORK_ITEM_OPEN_PR, WORK_ITEM_OPEN_PR_TOOL_NAMES,
};
use tddy_tool_engine_session_tools::work_queue_access::{
    work_queue_access_of, work_queue_tools_offered_to, WorkQueueAccess,
};
use tddy_tool_engine_session_tools::work_queue_tools::{
    PR_READ, PR_STACK_STATUS, WORK_QUEUE_TOOL_NAMES,
};

fn a_queue_linking(sessions: &[&str]) -> WorkQueue {
    WorkQueue {
        version: 1,
        nodes: sessions
            .iter()
            .enumerate()
            .map(|(i, session)| WorkItem {
                node_id: format!("n{}", i + 1),
                session_id: Some(session.to_string()),
                ..WorkItem::default()
            })
            .collect(),
        ..Default::default()
    }
}

fn names(access: Option<WorkQueueAccess>) -> Vec<String> {
    work_queue_tools_offered_to(access)
        .into_iter()
        .map(|tool| tool.name)
        .collect()
}

#[test]
fn the_owning_session_has_full_access() {
    // When
    let access = work_queue_access_of("sess-owner", "sess-owner", &a_queue_linking(&[]));

    // Then
    assert_eq!(access, Some(WorkQueueAccess::Owner));
}

#[test]
fn a_session_an_item_links_to_is_addressed() {
    // When
    let access = work_queue_access_of(
        "sess-worker",
        "sess-owner",
        &a_queue_linking(&["sess-worker"]),
    );

    // Then
    assert_eq!(access, Some(WorkQueueAccess::Addressed));
}

#[test]
fn any_other_session_has_no_access() {
    // When — e.g. the project's main orchestrator looking at another session's queue
    let access = work_queue_access_of(
        "sess-main",
        "sess-owner",
        &a_queue_linking(&["sess-worker"]),
    );

    // Then
    assert_eq!(access, None);
}

#[test]
fn the_owner_is_offered_every_work_tool_except_creation() {
    // When
    let offered = names(Some(WorkQueueAccess::Owner));

    // Then
    let expected: Vec<String> = WORK_QUEUE_TOOL_NAMES
        .iter()
        .chain(WORK_ITEM_LINK_TOOL_NAMES.iter())
        .chain(WORK_ITEM_ANNOTATION_TOOL_NAMES.iter())
        .chain(tddy_tool_engine_session_tools::work_queue_lineage_tools::WORK_QUEUE_LINEAGE_TOOL_NAMES.iter())
        .chain(tddy_tool_engine_session_tools::work_queue_waves_tools::WORK_QUEUE_WAVES_TOOL_NAMES.iter())
        .chain(tddy_tool_engine_session_tools::work_queue_limits_tools::WORK_QUEUE_LIMITS_TOOL_NAMES.iter())
        .chain(
            tddy_tool_engine_session_tools::work_item_commit_flow_tools::WORK_ITEM_COMMIT_FLOW_TOOL_NAMES.iter(),
        )
        .chain(tddy_tool_engine_session_tools::work_queue_schedule_tools::WORK_QUEUE_SCHEDULE_TOOL_NAMES.iter())
        .chain(WORK_ITEM_FILE_TOOL_NAMES.iter())
        .chain(tddy_tool_engine_session_tools::work_group_tools::WORK_GROUP_TOOL_NAMES.iter())
        .chain(WORK_ITEM_OPEN_PR_TOOL_NAMES.iter())
        .chain(tddy_tool_engine_session_tools::work_item_decision_tools::WORK_ITEM_DECISION_TOOL_NAMES.iter())
        .chain(tddy_tool_engine_session_tools::work_item_report_tools::WORK_ITEM_REPORT_TOOL_NAMES.iter())
        .chain(WORK_ITEM_GIT_TOOL_NAMES.iter())
        .map(|name| name.to_string())
        .collect();
    assert_eq!(offered, expected);
}

#[test]
fn an_addressed_session_is_offered_the_reads_and_nobody_else_anything() {
    assert_eq!(
        (names(Some(WorkQueueAccess::Addressed)), names(None)),
        (
            vec![
                PR_STACK_STATUS.to_string(),
                PR_READ.to_string(),
                "work_item_list_files".to_string(),
                "work_group_status".to_string(),
                "work_item_report".to_string(),
            ],
            Vec::<String>::new()
        )
    );
}

#[test]
fn work_item_open_pr_is_offered_to_the_queue_owner_only() {
    // `#queue-truth` 3/12
    assert_eq!(
        (
            names(Some(WorkQueueAccess::Owner)).contains(&WORK_ITEM_OPEN_PR.to_string()),
            names(Some(WorkQueueAccess::Addressed)).contains(&WORK_ITEM_OPEN_PR.to_string()),
        ),
        (true, false)
    );
}

#[test]
fn a_session_cannot_report_to_an_item_that_does_not_address_it() {
    // `#queue-truth` 11/12: a worker reports to its own item, and to no other.
    let queue = a_queue_linking(&["worker-1", "worker-2"]);

    assert_eq!(
        (
            tddy_tool_engine_session_tools::work_queue_access::may_report_to(
                "worker-1", &queue, "n1"
            ),
            tddy_tool_engine_session_tools::work_queue_access::may_report_to(
                "worker-1", &queue, "n2"
            ),
            tddy_tool_engine_session_tools::work_queue_access::may_report_to(
                "stranger", &queue, "n1"
            ),
        ),
        (true, false, false)
    );
}
