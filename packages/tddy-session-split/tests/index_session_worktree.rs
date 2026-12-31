//! What a session start answers when the index it asked for cannot be had: the status code and text
//! of each refusal of the indexer.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_fs_contract::Fs;
use tddy_rpc::{Code, Status};
use tddy_semantic_index_api::api::{SemanticIndexError, SemanticIndexer, SessionIndexRequest};
use tddy_session_split::service_util::index_session_worktree;
use tddy_task_api::api::Tasks;
use tddy_task_contract::MemTasks;

/// An indexer that refuses every session with `error`.
struct RefusingIndexer {
    error: SemanticIndexError,
}

#[async_trait]
impl SemanticIndexer for RefusingIndexer {
    async fn index_session(
        &self,
        _fs: Arc<dyn Fs>,
        _tasks: &dyn Tasks,
        _request: SessionIndexRequest<'_>,
    ) -> Result<PathBuf, SemanticIndexError> {
        Err(self.error.clone())
    }
}

async fn the_refusal_of_a_start_whose_index_fails_with(error: SemanticIndexError) -> Status {
    let fs: Arc<dyn Fs> = Arc::new(tddy_fs_testing::DiskFs);
    index_session_worktree(
        &RefusingIndexer { error },
        &fs,
        &MemTasks::new(),
        SessionIndexRequest {
            data_dir: Path::new("/data"),
            session_id: "sess-1",
            worktree_root: Path::new("/worktree"),
            session_dir: Path::new("/session"),
        },
    )
    .await
    .expect_err("the indexer refuses every session")
}

#[tokio::test]
async fn a_missing_embedder_refuses_the_start_as_a_failed_precondition() {
    // When
    let status = the_refusal_of_a_start_whose_index_fails_with(SemanticIndexError::NoEmbedder(
        "no model".to_string(),
    ))
    .await;

    // Then
    assert_eq!(status.code(), Code::FailedPrecondition);
    assert_eq!(
        status.message(),
        "semantic index requested but no embedder is available: no model"
    );
}

#[tokio::test]
async fn a_failed_index_refuses_the_start_as_an_internal_error() {
    // When
    let status = the_refusal_of_a_start_whose_index_fails_with(SemanticIndexError::Failed(
        "disk full".to_string(),
    ))
    .await;

    // Then
    assert_eq!(status.code(), Code::Internal);
    assert_eq!(status.message(), "semantic index failed: disk full");
}
