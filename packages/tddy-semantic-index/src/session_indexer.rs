//! The [`SemanticIndexer`] a daemon installs: the local embedding model over the blocking index
//! task.

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use tddy_fs_contract::Fs;
use tddy_task_api::api::Tasks;

use crate::api::{SemanticIndexError, SemanticIndexer, SessionIndexRequest};

/// Indexes with the local model of the `local-model` build feature. A build without the feature
/// answers [`SemanticIndexError::NoEmbedder`].
pub struct LocalSemanticIndexer;

#[async_trait]
impl SemanticIndexer for LocalSemanticIndexer {
    async fn index_session(
        &self,
        fs: Arc<dyn Fs>,
        tasks: &dyn Tasks,
        request: SessionIndexRequest<'_>,
    ) -> Result<PathBuf, SemanticIndexError> {
        let embedder = crate::production_embedder(&*fs, request.data_dir)
            .map_err(|e| SemanticIndexError::NoEmbedder(e.to_string()))?;
        crate::semantic_index::run_semantic_index_blocking(
            fs,
            request.worktree_root,
            request.session_dir,
            embedder,
            tasks,
            request.session_id,
        )
        .await
        .map_err(SemanticIndexError::Failed)
    }
}
