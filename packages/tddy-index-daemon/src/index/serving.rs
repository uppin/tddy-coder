//! Handing out a root's Rust language server: what it is told of the tree since it was last handed
//! out, and when it is replaced instead.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_lsp::client::LspClient;
use tddy_lsp::registry::LspKey;
use tddy_lsp::LanguageId;
use tddy_rpc::Status;

use super::{WorkspaceIndex, REQUEST_BOUND_ABOVE_ANY_COLD_INDEX};
use crate::plan_upkeep::reresolve_loaded_plans;
use crate::readiness::Readiness;
use crate::status::status_of_lsp;
use crate::tree_changes::{
    describes_a_bazel_build, watched_files_params, FileChange, TreeSnapshot,
};

impl WorkspaceIndex {
    /// The warm language server for `root`, spawning one if this process holds none yet.
    ///
    /// Concurrent cold callers on one root are the registry's problem and it solves them: its
    /// per-key spawn gate hands every one of them the single server it started.
    ///
    /// A server this process already held is first told of every source file created, changed or
    /// deleted under `root` since the previous request was handed it (see [`crate::tree_changes`]).
    /// The tree is read before the server is reached, so a server spawned here loads a tree no older
    /// than the one the next request is compared against.
    ///
    /// In a Bazel workspace a server is replaced instead when a file the build is described in has
    /// changed (see [`Self::release_a_server_described_before`]).
    pub async fn client_for(&self, root: &Path) -> Result<Arc<LspClient>, Status> {
        let tree = read_tree(root).await?;
        let key = LspKey {
            root: root.to_path_buf(),
            language: LanguageId::RUST,
        };
        let rebuilt = self.release_a_server_described_before(&key, &tree).await;
        let service = self.servers.get_or_spawn(key).await.map_err(|failure| {
            let refusal = status_of_lsp(&failure);
            self.signals.failed(root, refusal.message());
            refusal
        })?;
        service
            .client
            .set_request_timeout(REQUEST_BOUND_ABOVE_ANY_COLD_INDEX);
        let changes = self
            .record_use(root, &service.client, Readiness::ServerStatus, Some(tree))
            .await;
        if !changes.is_empty() {
            service
                .client
                .notify_raw(
                    "workspace/didChangeWatchedFiles",
                    watched_files_params(&changes),
                )
                .await
                .map_err(|failure| status_of_lsp(&failure))?;
        }
        // A replaced server reads the tree for itself; the plans were loaded against the old one.
        let changes = if rebuilt.is_empty() { changes } else { rebuilt };
        if !changes.is_empty() {
            // After the server knows, so what the store asks it reads the tree as it now is.
            let loaded = self.plans_of(root).await;
            reresolve_loaded_plans(loaded, root, &service.client, &changes).await?;
            log::info!(
                target: "tddy_index_daemon::index",
                "told the server for {} of {} file change(s) on disk since its last request",
                root.display(),
                changes.len()
            );
            log::debug!(
                target: "tddy_index_daemon::index",
                "changes told for {}: {}",
                root.display(),
                described(&changes)
            );
        }
        log::debug!(
            target: "tddy_index_daemon::index",
            "serving {} from the warm index", root.display()
        );
        Ok(Arc::clone(&service.client))
    }

    /// Drop a Bazel root's Rust server when a file its project was made from has changed since the
    /// previous request: the server was told what Bazel built then, and nothing tells it again.
    /// Returns every change since that request when it was dropped, nothing when it was kept.
    async fn release_a_server_described_before(
        &self,
        key: &LspKey,
        tree: &TreeSnapshot,
    ) -> Vec<(PathBuf, FileChange)> {
        if !self.fs.exists(&key.root.join(crate::BAZEL_MODULE_FILE)) {
            return Vec::new();
        }
        let mut roots = self.roots.lock().await;
        let Some(state) = roots.get_mut(&key.root) else {
            return Vec::new();
        };
        let changes = match &state.tree {
            Some(earlier) => tree.changes_since(earlier),
            None => return Vec::new(),
        };
        if !changes
            .iter()
            .any(|(path, _)| describes_a_bazel_build(path))
        {
            return Vec::new();
        }
        state.graph = None;
        state.tree = None;
        self.servers.release(key).await;
        log::info!(
            target: "tddy_index_daemon::index",
            "what Bazel builds in {} has changed: starting a server that reads it again",
            key.root.display()
        );
        changes
    }
}

/// The source tree under `root`, read off the async runtime since it walks the whole tree.
async fn read_tree(root: &Path) -> Result<TreeSnapshot, Status> {
    let walked = root.to_path_buf();
    tokio::task::spawn_blocking(move || TreeSnapshot::read_on(&tddy_fs::DiskFs, &walked))
        .await
        .map_err(|join| Status::internal(format!("the tree walk did not finish: {join}")))?
        .map_err(|error| {
            Status::failed_precondition(format!(
                "the tree under `{}` could not be read to tell its language server what changed \
                 on disk: {error}",
                root.display()
            ))
        })
}

/// The changes, as a log line can carry them.
fn described(changes: &[(PathBuf, FileChange)]) -> String {
    changes
        .iter()
        .map(|(path, change)| format!("{change:?} {}", path.display()))
        .collect::<Vec<_>>()
        .join(", ")
}
