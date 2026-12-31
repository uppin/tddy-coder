//! The indexer a [`DaemonSessionHost`] builds a session's semantic index with: installed by the
//! composition root. A host handed none refuses every start that asks for an index.

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use tddy_semantic_index_api::api::{SemanticIndexError, SemanticIndexer, SessionIndexRequest};

use super::DaemonSessionHost;

impl DaemonSessionHost {
    /// Install what indexes a session's worktree (builder pattern).
    pub fn with_semantic_indexer(mut self, indexer: Arc<dyn SemanticIndexer>) -> Self {
        self.ports.semantic_indexer = indexer;
        self
    }
}

/// The semantic indexer of a host that was handed none: a start that asked for an index is refused,
/// naming the builder that installs one.
pub(super) struct NoSemanticIndexer;

#[async_trait]
impl SemanticIndexer for NoSemanticIndexer {
    async fn index_session(
        &self,
        _fs: Arc<dyn tddy_fs_contract::Fs>,
        _tasks: &dyn tddy_task_api::api::Tasks,
        request: SessionIndexRequest<'_>,
    ) -> Result<PathBuf, SemanticIndexError> {
        Err(SemanticIndexError::NoEmbedder(format!(
            "session {}: this host was given no semantic indexer; the program that builds it \
             installs one with `DaemonSessionHost::with_semantic_indexer`",
            request.session_id
        )))
    }
}
