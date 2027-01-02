//! Handing out a root's Rust language server: what it is told of the tree since it was last handed
//! out, and when it is replaced instead.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_lsp::client::LspClient;
use tddy_lsp::registry::LspKey;
use tddy_lsp::{LanguageId, LspError};
use tddy_rpc::Status;
use tokio::sync::OwnedMutexGuard;
use tokio_util::sync::CancellationToken;

use super::{RootState, WorkspaceIndex, REQUEST_BOUND_ABOVE_ANY_COLD_INDEX};
use crate::plan_upkeep::reresolve_loaded_plans;
use crate::readiness::Readiness;
use crate::status::status_of_lsp;
use crate::tree_changes::{
    describes_a_bazel_build, watched_files_params, FileChange, TreeSnapshot,
};

impl WorkspaceIndex {
    /// The warm language server for `root`, spawning one if this process holds none yet, for a
    /// request that does not have the root's turn.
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
    /// changed (see [`Self::release_a_server_described_before`]) — unless an operation has the
    /// root's turn: it is using that server, so it is kept and a later request replaces it.
    pub async fn client_for(&self, root: &Path) -> Result<Arc<LspClient>, Status> {
        self.client_of(root, Turn::NotHeld).await
    }

    /// [`Self::client_for`] for the operation that has `root`'s turn ([`Self::hold`]).
    pub async fn client_for_turn(
        &self,
        root: &Path,
        _turn: &OwnedMutexGuard<()>,
    ) -> Result<Arc<LspClient>, Status> {
        self.client_of(root, Turn::Held).await
    }

    async fn client_of(&self, root: &Path, turn: Turn) -> Result<Arc<LspClient>, Status> {
        let tree = read_tree(self.fs_arc(), root).await?;
        let key = LspKey {
            root: root.to_path_buf(),
            language: LanguageId::RUST,
        };
        // `None` is a server an operation is using, though what it was told no longer holds.
        let rebuilt = self
            .release_a_server_described_before(&key, &tree, turn)
            .await;
        let service = self.servers.get_or_spawn(key).await.map_err(|failure| {
            let refusal = status_of_lsp(&failure);
            self.signals.failed(root, refusal.message());
            refusal
        })?;
        service
            .client
            .set_request_timeout(REQUEST_BOUND_ABOVE_ANY_COLD_INDEX);
        // Kept in use, the tree it was described against is left as it was: what changed since is
        // still to be acted on.
        let seen = rebuilt.is_some().then_some(tree);
        let changes = self
            .record_use(root, &service.client, Readiness::ServerStatus, seen)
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
        let changes = match rebuilt {
            Some(rebuilt) if !rebuilt.is_empty() => rebuilt,
            _ => changes,
        };
        if !changes.is_empty() {
            self.reresolve_plans_over(root, &service.client, &changes)
                .await?;
        }
        log::debug!(
            target: "tddy_index_daemon::index",
            "serving {} from the warm index", root.display()
        );
        Ok(Arc::clone(&service.client))
    }

    /// Re-resolve `root`'s loaded plans against `changes`, once its server knows of them, so what
    /// the store asks it reads the tree as it now is.
    async fn reresolve_plans_over(
        &self,
        root: &Path,
        client: &Arc<LspClient>,
        changes: &[(PathBuf, FileChange)],
    ) -> Result<(), Status> {
        let loaded = self.plans_of(root).await;
        let cancel = self.runs().cancellation();
        reresolve_loaded_plans(self.fs_arc(), loaded, root, client, changes, cancel).await?;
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
            described(changes)
        );
        Ok(())
    }

    /// Drop a Bazel root's Rust server when a file its project was made from has changed since the
    /// previous request: the server was told what Bazel built then, and nothing tells it again.
    /// Returns every change since that request when it was dropped, nothing when there was no need,
    /// and `None` when there was but an operation other than the caller has the root's turn.
    async fn release_a_server_described_before(
        &self,
        key: &LspKey,
        tree: &TreeSnapshot,
        turn: Turn,
    ) -> Option<Vec<(PathBuf, FileChange)>> {
        let kept = Some(Vec::new());
        if !self.fs.exists(&key.root.join(crate::BAZEL_MODULE_FILE)) {
            return kept;
        }
        let mut roots = self.roots.lock().await;
        let Some(state) = roots.get_mut(&key.root) else {
            return kept;
        };
        let changes = match &state.tree {
            Some(earlier) => tree.changes_since(earlier),
            None => return kept,
        };
        if !changes
            .iter()
            .any(|(path, _)| describes_a_bazel_build(path))
        {
            return kept;
        }
        // Taken while the server is dropped, so no operation takes the turn and the server with it.
        let gate = Arc::clone(&state.gate);
        let _idle = match turn {
            Turn::Held => None,
            Turn::NotHeld => Some(gate.try_lock().ok()?),
        };
        state.graph = None;
        state.tree = None;
        if let Some(service) = self.servers.get(key).await {
            state.replacement_of(&service.client).cancel();
        }
        self.servers.release(key).await;
        log::info!(
            target: "tddy_index_daemon::index",
            "what Bazel builds in {} has changed: starting a server that reads it again",
            key.root.display()
        );
        Some(changes)
    }

    /// What `request`, put to `client` for `root`, answers.
    ///
    /// # Errors
    ///
    /// The server's own failure and, when that server is replaced while the request is in flight,
    /// `unavailable` saying so: a server being dropped answers nothing it was asked.
    pub async fn answer_of<T>(
        &self,
        root: &Path,
        client: &Arc<LspClient>,
        request: impl Future<Output = Result<T, LspError>>,
    ) -> Result<T, Status> {
        let replaced = self
            .roots
            .lock()
            .await
            .entry(root.to_path_buf())
            .or_insert_with(RootState::new)
            .replacement_of(client)
            .clone();
        let answered = tokio::select! {
            biased;
            answered = request => Some(answered),
            () = replaced.cancelled() => None,
        };
        match answered {
            Some(Ok(answer)) => Ok(answer),
            Some(Err(failure)) if !replaced.is_cancelled() && !client.was_replaced() => {
                Err(status_of_lsp(&failure))
            }
            _ => Err(Status::unavailable(format!(
                "what Bazel builds in `{}` changed while this request was in flight, so the \
                 language server it was put to was replaced: ask again",
                root.display()
            ))),
        }
    }
}

/// Whether the request a server is handed to has its root's turn.
#[derive(Clone, Copy)]
enum Turn {
    Held,
    NotHeld,
}

impl RootState {
    /// The signal that `client` has been replaced, one per server anyone still holds.
    fn replacement_of(&mut self, client: &Arc<LspClient>) -> &CancellationToken {
        self.replacements
            .retain(|(server, _)| server.strong_count() > 0);
        let server = Arc::downgrade(client);
        let at = self
            .replacements
            .iter()
            .position(|(held, _)| held.ptr_eq(&server))
            .unwrap_or_else(|| {
                self.replacements.push((server, CancellationToken::new()));
                self.replacements.len() - 1
            });
        &self.replacements[at].1
    }
}

/// The source tree under `root`, read off the async runtime since it walks the whole tree.
async fn read_tree(fs: Arc<dyn tddy_fs_contract::Fs>, root: &Path) -> Result<TreeSnapshot, Status> {
    let walked = root.to_path_buf();
    tokio::task::spawn_blocking(move || TreeSnapshot::read_on(&*fs, &walked))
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
