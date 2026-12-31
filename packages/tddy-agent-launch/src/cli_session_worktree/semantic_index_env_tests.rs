//! What a CLI launch's environment carries of the semantic index it asked for.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use tddy_fs_contract::Fs;
use tddy_semantic_index_api::api::{SemanticIndexError, SemanticIndexer, SessionIndexRequest};
use tddy_session_files_api::api::attachment_progress::AttachmentProgressSink;
use tddy_task_api::api::Tasks;
use tddy_task_contract::MemTasks;

use super::{semantic_index_env, SemanticIndexStart};

/// An indexer that records each session it is asked to index and answers a database of its own.
#[derive(Default)]
struct RecordingIndexer {
    indexed: Mutex<Vec<String>>,
}

#[async_trait]
impl SemanticIndexer for RecordingIndexer {
    async fn index_session(
        &self,
        _fs: Arc<dyn Fs>,
        _tasks: &dyn Tasks,
        request: SessionIndexRequest<'_>,
    ) -> Result<PathBuf, SemanticIndexError> {
        self.indexed
            .lock()
            .unwrap()
            .push(request.session_id.to_string());
        Ok(PathBuf::from("/session/the-index.db"))
    }
}

async fn the_env_of_a_start(indexer: &RecordingIndexer, enabled: bool) -> Vec<(String, String)> {
    let fs: Arc<dyn Fs> = Arc::new(tddy_fs_testing::DiskFs);
    semantic_index_env(
        &fs,
        Path::new("/data"),
        &MemTasks::new(),
        SemanticIndexStart {
            indexer,
            enabled,
            session_id: "sess-1",
            session_dir: Path::new("/session"),
            worktree_path: Path::new("/worktree"),
        },
        &AttachmentProgressSink::discarding(),
    )
    .await
    .expect("the indexer refuses no session")
}

#[tokio::test]
async fn an_index_that_was_asked_for_puts_its_database_in_the_environment() {
    // Given
    let indexer = RecordingIndexer::default();

    // When
    let env = the_env_of_a_start(&indexer, true).await;

    // Then
    assert_eq!(
        env,
        vec![(
            "TDDY_SEMANTIC_INDEX_DB".to_string(),
            "/session/the-index.db".to_string()
        )]
    );
}

#[tokio::test]
async fn a_start_that_asked_for_no_index_never_calls_the_indexer() {
    // Given
    let indexer = RecordingIndexer::default();

    // When
    let env = the_env_of_a_start(&indexer, false).await;

    // Then
    assert_eq!(env, Vec::new());
    assert_eq!(*indexer.indexed.lock().unwrap(), Vec::<String>::new());
}
