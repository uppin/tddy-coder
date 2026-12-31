//! What other modules may know of the semantic index: asking for one session's worktree to be
//! indexed, and how the session's tools find the result. `tddy-semantic-index` builds it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use tddy_fs_contract::Fs;
use tddy_task_api::api::Tasks;

/// The variable the jailed `SemanticSearch` tool finds the session's index by.
pub const SEMANTIC_INDEX_DB_ENV: &str = "TDDY_SEMANTIC_INDEX_DB";

/// One session's worktree to index.
pub struct SessionIndexRequest<'a> {
    /// The daemon's data directory, where the embedding model is kept.
    pub data_dir: &'a Path,
    pub session_id: &'a str,
    pub worktree_root: &'a Path,
    /// Where the session's index database is written.
    pub session_dir: &'a Path,
}

/// Why a session has no index. Each holds the cause.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SemanticIndexError {
    /// There is nothing to embed with.
    #[error("{0}")]
    NoEmbedder(String),
    /// Indexing was started and did not complete.
    #[error("{0}")]
    Failed(String),
}

/// Indexes a session's worktree into its session directory.
#[async_trait]
pub trait SemanticIndexer: Send + Sync {
    /// Waits until the index is complete, and answers the path of its database.
    async fn index_session(
        &self,
        fs: Arc<dyn Fs>,
        tasks: &dyn Tasks,
        request: SessionIndexRequest<'_>,
    ) -> Result<PathBuf, SemanticIndexError>;
}
