//! A session spawner for the suites in which no case reaches a spawn.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_spawn::api::session_spawn::{
    SessionSpawnError, SessionSpawnRequest, SessionSpawner, SpawnResult,
};

struct NoCaseSpawns;

#[async_trait]
impl SessionSpawner for NoCaseSpawns {
    async fn spawn_session(
        &self,
        request: SessionSpawnRequest<'_>,
    ) -> Result<SpawnResult, SessionSpawnError> {
        Err(SessionSpawnError::Failed(anyhow::anyhow!(
            "no case of this suite spawns a session, yet one asked for {} as {}",
            request.tool_path,
            request.os_user
        )))
    }
}

/// A spawner that refuses every request, saying so.
pub fn a_spawner_no_case_reaches() -> Arc<dyn SessionSpawner> {
    Arc::new(NoCaseSpawns)
}
