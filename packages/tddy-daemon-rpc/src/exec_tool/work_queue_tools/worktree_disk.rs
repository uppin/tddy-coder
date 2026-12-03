//! `work_queue_status`' per-node worktree disk context: the item's worktree's latest
//! cached size and the free space of the filesystem holding it, with the low-space flag — read
//! from the same size calculator the Worktrees screen and the agent's `ListWorktrees` answer
//! from, so every view of one worktree quotes one measurement.
//!
//! A node whose child session names no worktree this host has measured answers without the
//! context — a cross-host child's size is on its own host, and an unmeasured one is not a zero.
//! Free space below [`filesystem_space::LOW_FREE_SPACE_BYTES`] is `filesystem_space_low`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use tddy_worktree_service::filesystem_space;
use tddy_worktree_service::worktrees::{WorktreeSizeCalculator, WorktreeSizeStatus};

/// The per-node worktree disk context: `node_id -> worktree_disk`, for every node whose own
/// host holds a cached measurement of its worktree.
pub(super) fn worktree_disk_by_node(
    answer: &Value,
    sessions_base: &Path,
    project_id: &str,
    calculator: &WorktreeSizeCalculator,
) -> HashMap<String, Value> {
    let mut by_node = HashMap::new();
    let Some(nodes) = answer.get("nodes").and_then(Value::as_array) else {
        return by_node;
    };
    for node in nodes {
        let node_id = node.get("node_id").and_then(Value::as_str).unwrap_or("");
        let Some(path) = node_worktree_path(node, sessions_base) else {
            continue;
        };
        let state = calculator.state(project_id, &path);
        let (status, disk_bytes) = (state.status, state.disk_bytes);
        if status != WorktreeSizeStatus::Cached {
            continue;
        }
        let Some(disk_bytes) = disk_bytes else {
            continue;
        };
        by_node.insert(
            node_id.to_string(),
            json!({
                "disk_bytes": disk_bytes,
                "filesystem_free_bytes": state.filesystem_free_bytes.unwrap_or(0),
                "filesystem_total_bytes": state.filesystem_total_bytes.unwrap_or(0),
                "filesystem_space_low": state
                    .filesystem_free_bytes
                    .is_some_and(filesystem_space::free_space_is_low),
            }),
        );
    }
    by_node
}

/// The worktree a status node's session works in: its recorded child session's repo path first,
/// then the linked sessions' — the same route the node's effective branch is resolved by.
fn node_worktree_path(node: &Value, sessions_base: &Path) -> Option<PathBuf> {
    let repo_of = |session_id: &str| {
        tddy_core::repo_root_for_session(&tddy_core::session_lifecycle::unified_session_dir_path(
            sessions_base,
            session_id,
        ))
    };
    let session_id = |value: Option<&Value>| -> Option<String> {
        value
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty())
            .map(str::to_string)
    };
    if let Some(path) = session_id(node.get("session_id")).and_then(|id| repo_of(&id)) {
        return Some(path);
    }
    node.get("linked_sessions")
        .and_then(Value::as_array)
        .and_then(|linked| {
            linked
                .iter()
                .find_map(|l| session_id(l.get("session_id")).and_then(|id| repo_of(&id)))
        })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    /// Poll `calculator.state` until `path` is cached, bounded so a walk that never finishes
    /// fails loudly instead of hanging the test.
    async fn await_cached(calculator: &WorktreeSizeCalculator, project_id: &str, path: &Path) {
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(5);
        while calculator.state(project_id, path).status != WorktreeSizeStatus::Cached {
            assert!(
                tokio::time::Instant::now() < deadline,
                "the worktree was never measured"
            );
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    }

    fn a_session_naming(sessions: &Path, session_id: &str, repo_path: &Path) {
        let dir = tddy_core::session_lifecycle::unified_session_dir_path(sessions, session_id);
        std::fs::create_dir_all(&dir).expect("the session directory");
        let changeset = tddy_core::Changeset {
            repo_path: Some(repo_path.to_string_lossy().into_owned()),
            ..Default::default()
        };
        tddy_core::write_changeset(&dir, &changeset).expect("the child's changeset");
    }

    #[tokio::test]
    async fn a_nodes_worktree_disk_names_the_size_and_free_space_its_host_measured() {
        // Given a worktree this host has measured, and a status node whose child session works in it
        let root = tempfile::tempdir().unwrap();
        let worktree = tempfile::tempdir().unwrap();
        std::fs::write(worktree.path().join("tracked.txt"), "some bytes\n").unwrap();
        let sessions = tempfile::tempdir().unwrap();
        a_session_naming(sessions.path(), "child-1", worktree.path());
        let calculator =
            WorktreeSizeCalculator::new(root.path().to_path_buf(), 1, Arc::new(tddy_fs::DiskFs));
        calculator.enqueue("proj", worktree.path()).await;
        await_cached(&calculator, "proj", worktree.path()).await;
        let answer = json!({ "nodes": [ { "node_id": "n1", "session_id": "child-1" } ] });

        // When
        let by_node = worktree_disk_by_node(&answer, sessions.path(), "proj", &calculator);

        // Then the node's context is the measurement, with room left where the worktree lives
        let disk = by_node
            .get("n1")
            .expect("the measured node carries its disk context");
        assert!(
            disk["disk_bytes"].as_u64().unwrap() > 0,
            "the walk measured the worktree: {disk}"
        );
        assert!(
            disk["filesystem_free_bytes"].as_u64().unwrap() > 0,
            "df measured the filesystem: {disk}"
        );
        assert!(
            disk["filesystem_total_bytes"].as_u64().unwrap()
                >= disk["filesystem_free_bytes"].as_u64().unwrap()
        );
        // The low-space flag is the low-space rule on the free space this host measured, not a
        // claim about how roomy the host running the test is.
        assert_eq!(
            disk["filesystem_space_low"],
            json!(filesystem_space::free_space_is_low(
                disk["filesystem_free_bytes"].as_u64().unwrap()
            )),
            "the flag follows the measured free space: {disk}"
        );
    }

    #[tokio::test]
    async fn a_node_whose_session_worktree_was_never_measured_carries_no_disk_context() {
        // Given a status node whose child session names a worktree this host never measured
        let root = tempfile::tempdir().unwrap();
        let worktree = tempfile::tempdir().unwrap();
        let sessions = tempfile::tempdir().unwrap();
        a_session_naming(sessions.path(), "child-1", worktree.path());
        let calculator =
            WorktreeSizeCalculator::new(root.path().to_path_buf(), 1, Arc::new(tddy_fs::DiskFs));
        let answer = json!({ "nodes": [ { "node_id": "n1", "session_id": "child-1" } ] });

        // When
        let by_node = worktree_disk_by_node(&answer, sessions.path(), "proj", &calculator);

        // Then the node answers without the context rather than with a zero
        assert!(by_node.is_empty());
    }

    #[tokio::test]
    async fn a_node_without_a_local_session_carries_no_disk_context() {
        // Given a status node whose child session lives on another host
        let root = tempfile::tempdir().unwrap();
        let sessions = tempfile::tempdir().unwrap();
        let calculator =
            WorktreeSizeCalculator::new(root.path().to_path_buf(), 1, Arc::new(tddy_fs::DiskFs));
        let answer = json!({ "nodes": [ { "node_id": "n1", "session_id": "on-another-host" } ] });

        // When
        let by_node = worktree_disk_by_node(&answer, sessions.path(), "proj", &calculator);

        // Then
        assert!(by_node.is_empty());
    }
}
