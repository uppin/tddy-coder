//! The changeset store: reading and writing the changeset a session holds and the work queue it
//! carries, and the unified session directory's creators, every disk reach through the
//! filesystem port (`tddy-fs`) and every error the store interface's [`WorkflowError`]. The
//! record values and their codecs live in the format library (`tddy-changeset-format`), which
//! the interface re-exports; the work queue's graph decisions are the [`WorkQueueGraph`] trait
//! and the session directory's bootstrap the [`SessionLifecycleBootstrap`] trait. The
//! implementation (`tddy-changeset`) re-exports this module at every old module path.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use log::info;
use tddy_changeset_format::changeset::{Changeset, WorkItem, WorkQueue};
use tddy_changeset_format::session_work_queue::{SessionWorkQueueError, SessionWorkQueues};
use tddy_fs_contract::Fs;
use tddy_session_store_api::api::error::WorkflowError;

pub use tddy_session_store_api::api::output::SESSIONS_SUBDIR;

use crate::api::session_lifecycle::unified_session_dir_path;

// ---------------------------------------------------------------- changeset.yaml ----

/// Read changeset from plan directory.
pub fn read_changeset_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
) -> Result<Changeset, WorkflowError> {
    let path = session_dir.join("changeset.yaml");
    let content = fs.read_to_string(&path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            WorkflowError::ChangesetMissing(format!(
                "changeset.yaml not found in {} — run the plan goal first",
                session_dir.display()
            ))
        } else {
            WorkflowError::ChangesetInvalid(e.to_string())
        }
    })?;
    serde_yaml::from_str(&content).map_err(|e| WorkflowError::ChangesetInvalid(e.to_string()))
}

/// Write changeset to plan directory.
///
/// Atomic, like [`write_changeset_atomic_on`] — both names now mean the same guarantee, because a
/// half-written `changeset.yaml` is unreadable to every later goal in the session and there is no
/// call site that wants the truncating variant.
pub fn write_changeset_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    changeset: &Changeset,
) -> Result<(), WorkflowError> {
    write_changeset_atomic_on(fs, session_dir, changeset)
}

/// Ensures the session's changeset carries `recipe_name` — creates changeset.yaml with this
/// recipe if none exists yet, fills in `recipe` if the existing changeset has it unset, and
/// leaves an already-set (possibly different) recipe untouched.
pub fn ensure_changeset_recipe_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    recipe_name: &str,
) -> Result<(), WorkflowError> {
    let mut cs = match read_changeset_on(fs, session_dir) {
        Ok(cs) => cs,
        Err(WorkflowError::ChangesetMissing(_)) => Changeset::default(),
        Err(e) => return Err(e),
    };
    if cs.recipe.is_some() {
        return Ok(());
    }
    cs.recipe = Some(recipe_name.to_string());
    write_changeset_on(fs, session_dir, &cs)
}

/// Atomically replace `changeset.yaml` (write swap file + rename) so readers never see a partial
/// file, and a write that runs out of disk leaves the previous changeset standing.
pub fn write_changeset_atomic_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    changeset: &Changeset,
) -> Result<(), WorkflowError> {
    info!(
        target: "tddy_core::changeset",
        "write_changeset_atomic: session_dir={}",
        session_dir.display()
    );
    let path = session_dir.join("changeset.yaml");
    let content =
        serde_yaml::to_string(changeset).map_err(|e| WorkflowError::WriteFailed(e.to_string()))?;
    fs.write_atomic(&path, content.as_bytes(), None)
        .map_err(|e| WorkflowError::WriteFailed(e.to_string()))
}

// ------------------------------------------------- the stack a session owns ----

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
/// none is refused with [`NO_WORK_QUEUE_HINT`](tddy_changeset_format::session_work_queue::NO_WORK_QUEUE_HINT):
/// no write creates a queue.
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
        let child_dir = unified_session_dir_path(sessions_root, session_id);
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
    let dir = unified_session_dir_path(sessions_root, orchestrator_session_id);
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

    let child_dir = unified_session_dir_path(sessions_root, &session_id);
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

// ------------------------------------------------ the session directory creators ----

/// Create a session directory at `{base}/sessions/{uuid-v7}/` and return its path.
///
/// `fs` is the filesystem port it goes through.
pub fn create_session_dir_in_on(
    fs: &dyn Fs,
    base: &std::path::Path,
) -> Result<PathBuf, WorkflowError> {
    use uuid::Uuid;
    let id = Uuid::now_v7();
    create_session_dir_with_id_on(fs, base, &id.to_string())
}

/// Create a session directory at `{base}/sessions/{id}/`.
///
/// Historically some call sites treated `base` as “already the sessions folder”; the unified
/// contract (CLI, daemon, RPC) is always `{base}/sessions/<session_id>/`, same as
/// [`create_session_dir_with_id_on`].
pub fn create_session_dir_under_on(
    fs: &dyn Fs,
    base: &std::path::Path,
    session_id: &str,
) -> Result<PathBuf, WorkflowError> {
    create_session_dir_with_id_on(fs, base, session_id)
}

/// Create a session directory at `{base}/sessions/{id}/` using the given session id.
///
/// `fs` is the filesystem port it goes through.
pub fn create_session_dir_with_id_on(
    fs: &dyn Fs,
    base: &std::path::Path,
    session_id: &str,
) -> Result<PathBuf, WorkflowError> {
    let sessions_dir = base.join(SESSIONS_SUBDIR);
    let session_dir = sessions_dir.join(session_id);
    fs.create_dir_all(&session_dir)
        .map_err(|e| WorkflowError::WriteFailed(e.to_string()))?;
    Ok(session_dir)
}

// ---------------------------------------------------------------- the traits ----

/// The work-queue graph decisions the store owns: the topological order and the base ref a
/// child worktree branches off. They report the workflow error, which the format library — a
/// library — may not name, so they are trait methods here rather than methods of
/// [`WorkQueue`], and every caller names this trait once.
pub trait WorkQueueGraph {
    /// Kahn topological sort over node_id/parents relationships.
    /// Returns ordered list of node_ids (leaves last). Cycle → WorkflowError::ChangesetInvalid.
    fn topo_order(&self) -> Result<Vec<String>, WorkflowError>;

    /// Resolve the base ref a child worktree for `node_id` must branch off.
    ///
    /// Enforces bottom-up ordering first: if any non-merged parent owns no `branch`, spawning is
    /// refused with a `ChangesetInvalid` error naming that parent, because there is no ref to base
    /// onto. Merged parents are skipped, not required. A parent's child *session* plays no part in
    /// this decision — a branch can be built on whether or not a session is still attached to it
    /// (see [`resolve_stack_node_branch`], which hydrates a node's branch from its child session
    /// when the node itself never recorded one).
    ///
    /// Otherwise returns the nearest non-merged ancestor's `origin/<branch>` (the first
    /// `effective_base_refs` entry), or `stack_bottom_base` for a root node or a node whose
    /// parents are all merged.
    fn base_ref_for_spawn(
        &self,
        node_id: &str,
        stack_bottom_base: &str,
    ) -> Result<String, WorkflowError>;
}

impl WorkQueueGraph for WorkQueue {
    fn topo_order(&self) -> Result<Vec<String>, WorkflowError> {
        let (order, complete) = self.topo_order_partial();
        if complete {
            Ok(order)
        } else {
            Err(WorkflowError::ChangesetInvalid(format!(
                "cycle detected in PR-stack DAG: only {} of {} nodes orderable",
                order.len(),
                self.nodes.len()
            )))
        }
    }

    fn base_ref_for_spawn(
        &self,
        node_id: &str,
        stack_bottom_base: &str,
    ) -> Result<String, WorkflowError> {
        if let Some(node) = self.node(node_id) {
            for parent_id in &node.parents {
                if let Some(parent) = self.node(parent_id) {
                    if !parent.is_skipped() && parent.branch.is_none() {
                        return Err(WorkflowError::ChangesetInvalid(format!(
                            "cannot spawn node '{node_id}': non-merged parent '{parent_id}' has no branch to base onto yet"
                        )));
                    }
                }
            }
        }

        let refs = self.effective_base_refs(node_id, stack_bottom_base);
        Ok(refs
            .into_iter()
            .next()
            .unwrap_or_else(|| stack_bottom_base.to_string()))
    }
}

/// Trait for injecting a single bootstrap path (hooks, presenter, spawners).
pub trait SessionLifecycleBootstrap: Send + Sync {
    fn ensure_session_directory(
        &self,
        session_base: &Path,
        session_id: &str,
    ) -> Result<PathBuf, WorkflowError>;
}
