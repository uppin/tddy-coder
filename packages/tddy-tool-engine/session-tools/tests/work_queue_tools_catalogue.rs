//! Which work tools each access is offered (`#workqueue` 5/14): the owner of a queue every one of the
//! ten (and, since 6/14, the four link tools and, since 7/14, the three annotation tools), an addressed session the two read tools, and a session
//! with no access none. The queue decides; no role does. The daemon offers and serves the same set: `tddy-daemon-rpc`'s
//! `stack_plan_tools_acceptance.rs` drives it end to end.
//!
//! Feature doc: docs/ft/coder/pr-stacking.md § Where a stack lives.

use pretty_assertions::assert_eq;
use tddy_tool_engine_session_tools::work_queue_access::{
    work_queue_tools_offered_to, WorkQueueAccess,
};

/// The plan and read tool names offered for `access`, in the order they are advertised.
fn offered_to(access: Option<WorkQueueAccess>) -> Vec<String> {
    work_queue_tools_offered_to(access)
        .into_iter()
        .map(|tool| tool.name)
        .filter(|name| !name.starts_with("work_item_m") && !is_a_git_tool(name))
        .collect()
}

fn is_a_git_tool(name: &str) -> bool {
    matches!(
        name,
        "work_item_merge"
            | "work_item_close"
            | "work_item_repoint"
            | "work_item_set_parents"
            | "work_item_resolve_conflicts"
            | "work_item_spawn_session"
            | "work_item_propagate"
            | "work_queue_land"
    )
}

/// The plan and read tools, `#workqueue` 6/14's four link tools, then 7/14's three annotation tools,
/// then 9/14's two lineage tools, then the work item file tools, then `#pr-groups` 1/5's five group
/// tools.
const EVERY_PLAN_TOOL: &[&str] = &[
    "work_queue_list",
    "work_queue_status",
    "work_pr_read",
    "work_pr_search",
    "work_pr_comments",
    "work_item_add",
    "work_item_update",
    "work_item_delete",
    "work_item_set_status",
    "work_item_adopt",
    "work_item_assign_pr",
    "work_item_unassign_pr",
    "work_item_link_session",
    "work_item_unlink_session",
    "work_item_set_labels",
    "work_item_set_badge",
    "work_item_clear_badge",
    "work_queue_set_dependencies",
    "work_queue_graph",
    "work_queue_waves",
    "work_queue_set_limits",
    "work_item_inbox",
    "work_item_outbox",
    "work_item_schedule",
    "work_queue_schedule_wave",
    "work_item_unschedule",
    "work_queue_schedules",
    "work_item_attach_file",
    "work_item_detach_file",
    "work_item_list_files",
    "work_group_create",
    "work_group_add_member",
    "work_group_remove_member",
    "work_group_move_member",
    "work_group_status",
    "work_group_sync_stack",
    "work_group_spawn_session",
    "work_item_open_pr",
    "work_item_ask_operator",
    "work_item_withdraw_question",
    "work_item_report",
];

#[test]
fn each_access_is_offered_its_work_tool_set() {
    // When each access is asked what it is offered
    let offered = [
        offered_to(Some(WorkQueueAccess::Owner)),
        offered_to(Some(WorkQueueAccess::Addressed)),
        offered_to(None),
    ];

    // Then the owner every tool, an addressed session the reads plus its item's file list and the
    // group read, and no access nothing
    assert_eq!(
        offered,
        [
            EVERY_PLAN_TOOL
                .iter()
                .map(|tool| tool.to_string())
                .collect(),
            vec![
                "work_queue_status".to_string(),
                "work_pr_read".to_string(),
                "work_item_list_files".to_string(),
                "work_group_status".to_string(),
                "work_item_report".to_string(),
            ],
            Vec::<String>::new(),
        ]
    );
}
