//! Acceptance: a stack node's branch is resolved from the node, with its child session as fallback.
//!
//! The stack progresses on branches. A node records the branch its child worktree created, and that
//! recorded value is authoritative. A child session is only a *fallback* route to the same answer:
//! when a node has a session but no branch of its own (an older manifest, or a link that landed
//! before the branch was known), the branch is read out of that child session's changeset.
//!
//! Sessions are otherwise irrelevant to stack progression — a node whose branch is known needs no
//! session, and a session that has been deleted does not un-resolve a branch already recorded.
//!
//! PRD: docs/ft/coder/pr-stack-live-status.md § capability 5.

use std::path::Path;
use tddy_changeset::changeset::{
    read_stack_with_resolved_branches, resolve_stack_node_branch, update_stack_atomic, Changeset,
    LinkedSession, WorkItem, WorkQueue,
};
use tddy_changeset::session_lifecycle::unified_session_dir_path;
use tddy_changeset::session_metadata::{
    write_initial_tool_session_metadata_on, InitialToolSessionMetadataOpts,
};
use tddy_changeset::WorkQueueGraph;

// --- builders ---------------------------------------------------------------

fn a_planned_node(node_id: &str) -> WorkItem {
    WorkItem {
        node_id: node_id.to_string(),
        title: node_id.to_string(),
        description: String::new(),
        branch_suggestion: None,
        branch: None,
        session_id: None,
        parents: Vec::new(),
        pr_status: None,
        child_state: None,
        internal_status: None,
        display_order: None,
        ..Default::default()
    }
}

fn a_node_on_branch(node_id: &str, branch: &str) -> WorkItem {
    WorkItem {
        branch: Some(branch.to_string()),
        ..a_planned_node(node_id)
    }
}

fn a_node_linked_to_session(node_id: &str, session_id: &str) -> WorkItem {
    WorkItem {
        session_id: Some(session_id.to_string()),
        ..a_planned_node(node_id)
    }
}

fn a_link(session_id: &str, daemon_instance_id: &str) -> LinkedSession {
    LinkedSession {
        session_id: session_id.to_string(),
        daemon_instance_id: daemon_instance_id.to_string(),
    }
}

fn a_node_with_linked_sessions(node_id: &str, links: Vec<LinkedSession>) -> WorkItem {
    WorkItem {
        linked_sessions: links,
        ..a_planned_node(node_id)
    }
}

fn a_child_of(node_id: &str, parents: &[&str]) -> WorkItem {
    WorkItem {
        parents: parents.iter().map(|p| p.to_string()).collect(),
        ..a_planned_node(node_id)
    }
}

/// A materialized child session sitting on `branch`.
fn a_child_session_on_branch(sessions_root: &Path, session_id: &str, branch: &str) {
    a_child_session(
        sessions_root,
        session_id,
        Changeset {
            branch: Some(branch.to_string()),
            ..Changeset::default()
        },
    );
}

/// A child session that exists but has not created its branch yet.
fn a_branchless_child_session(sessions_root: &Path, session_id: &str) {
    a_child_session(
        sessions_root,
        session_id,
        Changeset {
            branch: None,
            ..Changeset::default()
        },
    );
}

fn a_child_session(sessions_root: &Path, session_id: &str, changeset: Changeset) {
    let dir = unified_session_dir_path(sessions_root, session_id);
    std::fs::create_dir_all(&dir).expect("create child session dir");
    tddy_changeset::changeset::write_changeset_on(&tddy_fs_testing::DiskFs, &dir, &changeset)
        .expect("write child changeset");
}

/// A session that owns a work queue holding `nodes`.
fn an_orchestrator_with_stack(sessions_root: &Path, session_id: &str, nodes: Vec<WorkItem>) {
    let dir = unified_session_dir_path(sessions_root, session_id);
    std::fs::create_dir_all(&dir).expect("create orchestrator session dir");
    write_initial_tool_session_metadata_on(
        &tddy_fs_testing::DiskFs,
        &dir,
        InitialToolSessionMetadataOpts {
            project_id: "proj-test".to_string(),
            ..InitialToolSessionMetadataOpts::default()
        },
    )
    .expect("write orchestrator .session.yaml");
    let changeset = Changeset {
        recipe: Some("pr-stack".to_string()),
        branch: None,
        ..Changeset::default()
    };
    tddy_changeset::changeset::write_changeset_on(&tddy_fs_testing::DiskFs, &dir, &changeset)
        .expect("write orchestrator changeset");
    // A queue exists because its session was started with one.
    tddy_changeset::session_work_queue::SessionWorkQueues::with_fs(
        sessions_root.join("sessions"),
        tddy_fs_testing::disk_fs(),
    )
    .create_for_session(session_id, "proj-test", 0)
    .expect("the orchestrator is started with a queue");
    update_stack_atomic(tddy_fs_testing::disk_fs(), &dir, |stack| {
        *stack = WorkQueue {
            version: 1,
            nodes,
            ..Default::default()
        }
    })
    .expect("store the orchestrator's stack");
}

fn a_sessions_root() -> tempfile::TempDir {
    tempfile::tempdir().expect("temp sessions root")
}

// --- tests ------------------------------------------------------------------

#[test]
fn resolves_the_branch_a_node_recorded_itself() {
    // Given — n1 recorded its branch and has no session attached
    let root = a_sessions_root();
    let node = a_node_on_branch("n1", "feature/x/n1");

    // When
    let branch = resolve_stack_node_branch(&tddy_fs_testing::DiskFs, root.path(), &node);

    // Then
    assert_eq!(branch, Some("feature/x/n1".to_string()));
}

#[test]
fn resolves_the_branch_from_the_child_session_when_the_node_recorded_none() {
    // Given — n1 knows only its child session; the branch lives in that session's changeset
    let root = a_sessions_root();
    a_child_session_on_branch(root.path(), "child-1", "feature/x/n1");
    let node = a_node_linked_to_session("n1", "child-1");

    // When
    let branch = resolve_stack_node_branch(&tddy_fs_testing::DiskFs, root.path(), &node);

    // Then — the session is the fallback route to the branch
    assert_eq!(branch, Some("feature/x/n1".to_string()));
}

#[test]
fn prefers_the_branch_the_node_recorded_over_its_child_session_branch() {
    // Given — the node and its child session disagree about the branch
    let root = a_sessions_root();
    a_child_session_on_branch(root.path(), "child-1", "feature/x/from-session");
    let node = WorkItem {
        session_id: Some("child-1".to_string()),
        ..a_node_on_branch("n1", "feature/x/from-node")
    };

    // When
    let branch = resolve_stack_node_branch(&tddy_fs_testing::DiskFs, root.path(), &node);

    // Then — the node's own record wins; the session is only a fallback
    assert_eq!(branch, Some("feature/x/from-node".to_string()));
}

#[test]
fn resolves_no_branch_when_neither_the_node_nor_its_child_session_names_one() {
    // Given — the child session exists but has not created a branch yet
    let root = a_sessions_root();
    a_branchless_child_session(root.path(), "child-1");
    let node = a_node_linked_to_session("n1", "child-1");

    // When
    let branch = resolve_stack_node_branch(&tddy_fs_testing::DiskFs, root.path(), &node);

    // Then
    assert_eq!(branch, None);
}

#[test]
fn resolves_no_branch_when_the_linked_child_session_is_gone_from_disk() {
    // Given — n1 points at a session directory that no longer exists
    let root = a_sessions_root();
    let node = a_node_linked_to_session("n1", "child-deleted");

    // When
    let branch = resolve_stack_node_branch(&tddy_fs_testing::DiskFs, root.path(), &node);

    // Then — a missing session resolves to no branch rather than failing
    assert_eq!(branch, None);
}

#[test]
fn resolves_no_branch_for_a_node_that_has_neither_a_branch_nor_a_session() {
    // Given — a purely planned node
    let root = a_sessions_root();
    let node = a_planned_node("n1");

    // When
    let branch = resolve_stack_node_branch(&tddy_fs_testing::DiskFs, root.path(), &node);

    // Then
    assert_eq!(branch, None);
}

#[test]
fn reads_the_orchestrator_stack_with_child_session_branches_filled_in() {
    // Given — an orchestrator whose n1 records only a child session, which owns the branch
    let root = a_sessions_root();
    a_child_session_on_branch(root.path(), "child-1", "feature/x/n1");
    an_orchestrator_with_stack(
        root.path(),
        "orchestrator-1",
        vec![a_node_linked_to_session("n1", "child-1")],
    );

    // When
    let stack = read_stack_with_resolved_branches(
        tddy_fs_testing::disk_fs(),
        root.path(),
        "orchestrator-1",
    )
    .expect("read orchestrator stack")
    .expect("orchestrator owns a stack");

    // Then — the hydrated node carries the branch its session created
    assert_eq!(
        stack.node("n1").expect("n1 in stack").branch,
        Some("feature/x/n1".to_string())
    );
}

#[test]
fn unblocks_a_dependent_node_once_its_parent_branch_resolves_through_the_child_session() {
    // Given — n1 records only a child session; n2 depends on n1
    let root = a_sessions_root();
    a_child_session_on_branch(root.path(), "child-1", "feature/x/n1");
    an_orchestrator_with_stack(
        root.path(),
        "orchestrator-1",
        vec![
            a_node_linked_to_session("n1", "child-1"),
            a_child_of("n2", &["n1"]),
        ],
    );

    // When — the hydrated stack resolves n2's spawn base
    let stack = read_stack_with_resolved_branches(
        tddy_fs_testing::disk_fs(),
        root.path(),
        "orchestrator-1",
    )
    .expect("read orchestrator stack")
    .expect("orchestrator owns a stack");
    let base = stack.base_ref_for_spawn("n2", "origin/master");

    // Then — the fallback-resolved branch is a legitimate base for n2
    assert_eq!(base.unwrap(), "origin/feature/x/n1");
}

#[test]
fn resolves_the_branch_from_a_linked_session_when_the_node_recorded_none() {
    // Given — n1 records no branch and no child session; sess-a is linked to it and owns a branch
    let root = a_sessions_root();
    a_child_session_on_branch(root.path(), "sess-a", "feature/x/n1");
    let node = a_node_with_linked_sessions("n1", vec![a_link("sess-a", "")]);

    // When
    let branch = resolve_stack_node_branch(&tddy_fs_testing::DiskFs, root.path(), &node);

    // Then — a linked session is a fallback route to the branch, like the recorded child
    assert_eq!(branch, Some("feature/x/n1".to_string()));
}

#[test]
fn prefers_the_recorded_child_session_branch_over_a_linked_session_branch() {
    // Given — the recorded child and a linked session disagree about the branch
    let root = a_sessions_root();
    a_child_session_on_branch(root.path(), "child-1", "feature/x/from-recorded");
    a_child_session_on_branch(root.path(), "sess-b", "feature/x/from-linked");
    let node = WorkItem {
        session_id: Some("child-1".to_string()),
        ..a_node_with_linked_sessions("n1", vec![a_link("sess-b", "")])
    };

    // When
    let branch = resolve_stack_node_branch(&tddy_fs_testing::DiskFs, root.path(), &node);

    // Then — the spawn-recorded child wins; linked sessions are the later fallback
    assert_eq!(branch, Some("feature/x/from-recorded".to_string()));
}

#[test]
fn skips_linked_sessions_whose_branch_cannot_be_read_here_in_link_order() {
    // Given — the first links name a session on another host (no local dir), a branchless one and
    // a deleted one; only sess-d owns a readable branch
    let root = a_sessions_root();
    a_branchless_child_session(root.path(), "sess-branchless");
    a_child_session_on_branch(root.path(), "sess-d", "feature/x/n1");
    let node = a_node_with_linked_sessions(
        "n1",
        vec![
            a_link("sess-remote", "a-remote-host"),
            a_link("sess-branchless", ""),
            a_link("sess-deleted", ""),
            a_link("sess-d", ""),
        ],
    );

    // When
    let branch = resolve_stack_node_branch(&tddy_fs_testing::DiskFs, root.path(), &node);

    // Then — the first locally readable linked branch wins
    assert_eq!(branch, Some("feature/x/n1".to_string()));
}

#[test]
fn resolves_no_branch_when_no_linked_session_has_a_readable_branch() {
    // Given — n1's links name only a remote session and a deleted one
    let root = a_sessions_root();
    let node = a_node_with_linked_sessions(
        "n1",
        vec![
            a_link("sess-remote", "a-remote-host"),
            a_link("sess-deleted", ""),
        ],
    );

    // When
    let branch = resolve_stack_node_branch(&tddy_fs_testing::DiskFs, root.path(), &node);

    // Then — unreadable links resolve to no branch rather than failing
    assert_eq!(branch, None);
}

#[test]
fn reads_no_stack_from_a_session_that_owns_none() {
    // Given — an ordinary (non-orchestrator) session
    let root = a_sessions_root();
    a_child_session_on_branch(root.path(), "child-1", "feature/x/n1");

    // When
    let stack =
        read_stack_with_resolved_branches(tddy_fs_testing::disk_fs(), root.path(), "child-1")
            .expect("read session without a stack");

    // Then
    assert_eq!(stack, None);
}
