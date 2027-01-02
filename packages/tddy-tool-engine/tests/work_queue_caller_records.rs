//! A work tool's caller and its access, read from a host's real session records.
//!
//! The rules are the session-tools library's; the reader of a `.session.yaml` is the changeset
//! interface, which a library's tests may not name, so these run with the engine.

use std::path::Path;

use pretty_assertions::assert_eq;
use tddy_changeset_api::api::session_metadata::read_session_metadata_on;
use tddy_changeset_fixtures::work_queue_fixtures::{a_stack_host, AStackHost, A_PROJECT};
use tddy_changeset_format::changeset::{Changeset, WorkItem, WorkQueue};
use tddy_changeset_format::session_metadata::SessionMetadata;
use tddy_fs_contract::Fs;
use tddy_tool_engine_session_tools::work_queue_access::WorkQueueAccess;
use tddy_tool_engine_session_tools::work_queue_tools::caller_records::{
    work_queue_caller_from_records, WorkQueueCallerUnreadable,
};
use tddy_tool_engine_session_tools::work_queue_tools::WorkQueueCaller;

fn read_record(fs: &dyn Fs, session_dir: &Path) -> Result<SessionMetadata, String> {
    read_session_metadata_on(fs, session_dir).map_err(|e| e.to_string())
}

fn caller_of(
    host: &AStackHost,
    session_id: &str,
) -> Result<Option<(WorkQueueCaller, WorkQueueAccess)>, WorkQueueCallerUnreadable> {
    work_queue_caller_from_records(
        &tddy_fs_testing::disk_fs(),
        &read_record,
        host.base(),
        session_id,
    )
}

/// A session `owner` owning a queue that links `child` to item n1.
fn an_owner_linking(host: &AStackHost, child: Option<&str>) {
    host.orchestrator(
        "owner",
        WorkQueue {
            version: 1,
            nodes: vec![WorkItem {
                node_id: "n1".to_string(),
                title: "Store".to_string(),
                session_id: child.map(str::to_string),
                ..WorkItem::default()
            }],
            ..Default::default()
        },
    );
}

#[test]
fn a_session_owning_a_queue_is_its_owner() {
    // Given a session that owns a queue
    let host = a_stack_host(std::sync::Arc::new(tddy_fs_testing::DiskFs));
    an_owner_linking(&host, None);

    // When it is read from the host's records
    let caller = caller_of(&host, "owner").unwrap();

    // Then it is the owner, in its project
    assert_eq!(
        caller,
        Some((
            WorkQueueCaller {
                session_id: "owner".to_string(),
                project_id: A_PROJECT.to_string(),
            },
            WorkQueueAccess::Owner
        ))
    );
}

#[test]
fn a_session_an_item_links_to_is_addressed() {
    // Given a queue linking a child
    let host = a_stack_host(std::sync::Arc::new(tddy_fs_testing::DiskFs));
    an_owner_linking(&host, Some("child"));
    host.session("child", Changeset::default());

    // When the child is read
    let caller = caller_of(&host, "child").unwrap();

    // Then it is addressed
    assert_eq!(
        caller.map(|(_, access)| access),
        Some(WorkQueueAccess::Addressed)
    );
}

#[test]
fn a_session_no_queue_links_and_owning_none_has_no_access() {
    // Given a queue linking someone else
    let host = a_stack_host(std::sync::Arc::new(tddy_fs_testing::DiskFs));
    an_owner_linking(&host, Some("someone-else"));
    host.session("child", Changeset::default());

    // When the child is read
    let caller = caller_of(&host, "child").unwrap();

    // Then it has none
    assert_eq!(caller, None);
}

#[test]
fn a_session_with_no_record_cannot_be_read() {
    // Given a session id with nothing on disk
    let host = a_stack_host(std::sync::Arc::new(tddy_fs_testing::DiskFs));

    // When it is read
    let unreadable = caller_of(&host, "ghost").expect_err("its access cannot be known");

    // Then the refusal names the session and its missing record
    assert_eq!(
        (unreadable.session_id.as_str(), unreadable.what),
        ("ghost", "record")
    );
}
