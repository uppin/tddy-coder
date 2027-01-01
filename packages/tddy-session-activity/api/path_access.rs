//! The port an orchestrator's access requests go through, and the grants the operator's answers
//! leave on a session. Keeping both stays in the implementation's `path_access` and `path_grants`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;
use tddy_session_activity_rules::path_access::{PathAccessOutcome, PendingPathAccess};
use tddy_session_activity_rules::path_grants::{PathGrant, PathGrantMode};

/// The access requests of this host's sessions and the grants answered for them.
#[async_trait]
pub trait PathAccess: Send + Sync {
    /// Record `session_id`'s request for `paths`, for the operator to answer.
    fn request(
        &self,
        session_dir: &Path,
        session_id: &str,
        paths: Vec<PathBuf>,
        mode: PathGrantMode,
        reason: String,
    ) -> Result<PendingPathAccess, String>;

    /// Drop the pending request `request_id`, which nothing waits for any more.
    fn withdraw(&self, request_id: &str);

    /// How `request_id` was answered, waiting up to `wait` for the answer.
    async fn wait(&self, request_id: &str, wait: Duration) -> PathAccessOutcome;

    /// The grants recorded for the session whose directory is `session_dir`.
    fn grants(&self, session_dir: &Path) -> std::io::Result<Vec<PathGrant>>;
}
