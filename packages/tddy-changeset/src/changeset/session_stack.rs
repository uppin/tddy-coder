//! The work queue a session owns, persisted beside its changeset: reading it, updating it
//! atomically, and resolving what its nodes' child sessions say.

use std::path::Path;
use std::sync::Arc;
use tddy_fs_contract::Fs;

use super::{WorkItem, WorkQueue};
use crate::changeset::io::read_changeset_on;
use crate::error::WorkflowError;
use crate::session_work_queue::{SessionWorkQueueError, SessionWorkQueues};

/// The work queue a session owns, read from its own directory (`<session_dir>/work-queue.yaml`).
///
/// `Ok(None)` when the session owns none — a queue is created only when a session is started with
/// one (`#workqueue` 5/14).
pub fn read_session_stack(
    fs: Arc<dyn Fs>,
    session_dir: &Path,
) -> Result<Option<WorkQueue>, WorkflowError> {
    let (queues, session_id) = queues_of(fs, session_dir)?;
    queues
        .read(&session_id)
        .map(|record| record.map(|record| record.queue))
        .map_err(queue_error)
}

/// Atomically update the work queue a session owns, under the record's lock. A session that owns
/// none is refused with [`NO_WORK_QUEUE_HINT`](crate::session_work_queue::NO_WORK_QUEUE_HINT): no write
/// creates a queue.
pub fn update_stack_atomic(
    fs: Arc<dyn Fs>,
    orchestrator_session_dir: &Path,
    f: impl FnOnce(&mut WorkQueue),
) -> Result<(), WorkflowError> {
    let (queues, session_id) = queues_of(fs, orchestrator_session_dir)?;
    queues.update(&session_id, f).map(drop).map_err(queue_error)
}

fn queues_of(
    fs: Arc<dyn Fs>,
    session_dir: &Path,
) -> Result<(SessionWorkQueues, String), WorkflowError> {
    let not_a_session_dir = || {
        WorkflowError::PlanDirInvalid(format!(
            "{} is not a session directory under <base>/sessions/",
            session_dir.display()
        ))
    };
    let session_id = session_dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or_else(not_a_session_dir)?;
    let sessions_dir = session_dir
        .parent()
        .filter(|p| p.ends_with("sessions"))
        .ok_or_else(not_a_session_dir)?;
    Ok((SessionWorkQueues::with_fs(sessions_dir, fs), session_id))
}

fn queue_error(e: SessionWorkQueueError) -> WorkflowError {
    WorkflowError::ChangesetInvalid(e.to_string())
}

/// Link a stack node to its materialized child session (set session_id + branch).
pub fn link_work_item_to_session(
    fs: Arc<dyn Fs>,
    orchestrator_session_dir: &Path,
    node_id: &str,
    child_session_id: &str,
    branch: Option<String>,
) -> Result<(), WorkflowError> {
    update_stack_atomic(fs, orchestrator_session_dir, |stack| {
        if let Some(node) = stack.nodes.iter_mut().find(|n| n.node_id == node_id) {
            node.session_id = Some(child_session_id.to_string());
            if let Some(b) = branch {
                node.branch = Some(b);
            }
        }
    })
}

/// Resolve the branch a stack node stands on: the branch the node recorded itself, falling back
/// to the branch recorded by its child session's changeset — the spawn-recorded child first,
/// then the linked sessions (`#workqueue` 6/14) in link order.
///
/// The node's own record is authoritative — a session is only a fallback route to the same
/// answer, for a node linked before its branch was known (or an older manifest). Each link is
/// read from its session directory under `sessions_root`, and whatever is not there — a session
/// on another host, a branchless or deleted one — is skipped, with no host comparison: session
/// ids are unique across the fleet, so a local directory with the id is that session. A node
/// with no branch and no reachable session resolves to `None`, never an error, because a
/// deleted session must not un-resolve stack progression.
pub fn resolve_stack_node_branch(
    fs: &dyn Fs,
    sessions_root: &Path,
    node: &WorkItem,
) -> Option<String> {
    if let Some(branch) = node.branch.clone() {
        return Some(branch);
    }
    let branch_of = |session_id: &str| {
        let child_dir =
            crate::session_lifecycle::unified_session_dir_path(sessions_root, session_id);
        read_changeset_on(fs, &child_dir).ok()?.branch
    };
    if let Some(session_id) = node.session_id.as_deref() {
        if let Some(branch) = branch_of(session_id) {
            return Some(branch);
        }
    }
    node.linked_sessions
        .iter()
        .find_map(|linked| branch_of(&linked.session_id))
}

/// Read an orchestrator session's stack with every node's `branch` hydrated via
/// [`resolve_stack_node_branch`], so branch-gated decisions (spawn ordering, PR lookup) see the
/// branch a child session created even when the node itself never recorded it.
///
/// `Ok(None)` when the session carries no stack (an ordinary, non-orchestrator session).
pub fn read_stack_with_resolved_branches(
    fs: Arc<dyn Fs>,
    sessions_root: &Path,
    orchestrator_session_id: &str,
) -> Result<Option<WorkQueue>, WorkflowError> {
    let dir =
        crate::session_lifecycle::unified_session_dir_path(sessions_root, orchestrator_session_id);
    let Some(mut stack) = read_session_stack(Arc::clone(&fs), &dir)? else {
        return Ok(None);
    };
    for node in &mut stack.nodes {
        node.branch = resolve_stack_node_branch(&*fs, sessions_root, node);
    }
    Ok(Some(stack))
}

/// Sync a stack node's child_state + pr_status from the child session's changeset.
/// Reads child via `unified_session_dir_path(sessions_root, node.session_id)` + `read_changeset`.
pub fn sync_stack_node_from_child(
    fs: Arc<dyn Fs>,
    orchestrator_session_dir: &Path,
    sessions_root: &Path,
    node_id: &str,
) -> Result<(), WorkflowError> {
    // Resolve the child session id from the current orchestrator stack before any write.
    let session_id = read_session_stack(Arc::clone(&fs), orchestrator_session_dir)?
        .as_ref()
        .and_then(|s| s.node(node_id))
        .and_then(|n| n.session_id.clone());
    let Some(session_id) = session_id else {
        return Ok(());
    };

    let child_dir = crate::session_lifecycle::unified_session_dir_path(sessions_root, &session_id);
    let child = read_changeset_on(&*fs, &child_dir)?;
    let child_state = child.state.current.clone();
    let pr_status = child
        .workflow
        .as_ref()
        .and_then(|w| w.github_pr_status.clone());

    update_stack_atomic(fs, orchestrator_session_dir, |stack| {
        if let Some(node) = stack.nodes.iter_mut().find(|n| n.node_id == node_id) {
            node.child_state = Some(child_state);
            node.pr_status = pr_status;
        }
    })
}
