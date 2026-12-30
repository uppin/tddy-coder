//! Session and SessionStorage — the workflow state and the port that persists it.
//!
//! Mirrors graph-flow session concepts.
//!
//! The implementation belongs to whoever runs the graph. The workflow engine keeps JSON snapshots
//! (`*.session.json`) under [`workflow_engine_storage_dir`] — typically `<session_dir>/.workflow/`
//! so they stay with session documents/changeset/logs under one artifact tree.

use crate::context::Context;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Subdirectory of the artifact session directory used only for workflow engine JSON
/// (session snapshots). Not for user-facing session markdown, changeset, or agent files.
pub const WORKFLOW_ENGINE_STORAGE_SUBDIR: &str = ".workflow";

/// Directory for the engine's session snapshots under the given artifact session directory.
#[inline]
pub fn workflow_engine_storage_dir(session_dir: &Path) -> PathBuf {
    session_dir.join(WORKFLOW_ENGINE_STORAGE_SUBDIR)
}

/// Session state for a workflow run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub graph_id: String,
    pub current_task_id: String,
    pub status_message: Option<String>,
    pub context: Context,
}

impl Session {
    pub fn new_from_task(id: String, graph_id: String, task_id: String) -> Self {
        Self {
            id,
            graph_id,
            current_task_id: task_id,
            status_message: None,
            context: Context::new(),
        }
    }
}

/// Storage backend for sessions.
#[async_trait::async_trait]
pub trait SessionStorage: Send + Sync {
    async fn save(&self, session: &Session)
        -> Result<(), Box<dyn std::error::Error + Send + Sync>>;
    async fn get(
        &self,
        session_id: &str,
    ) -> Result<Option<Session>, Box<dyn std::error::Error + Send + Sync>>;
    async fn delete(
        &self,
        session_id: &str,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>>;
}
