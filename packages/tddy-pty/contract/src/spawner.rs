//! The port a PTY is spawned through.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_task_contract::Tasks;
use tddy_task_handle::TaskHandle;
use tokio::sync::oneshot;

use crate::registry::PtyRegistry;
use crate::spawn::PtyExitHook;
use crate::spawn::PtyReady;
use crate::spawn::PtySpawnSpec;

/// Spawns a process inside a PTY as a task of a [`Tasks`] source.
#[async_trait]
pub trait PtySpawner: Send + Sync {
    /// Spawn `spec`, reporting the open PTY on `ready_tx`, and run `exit_hook` once the process has
    /// exited (or been cancelled), before the terminal is removed from `pty_registry`.
    async fn spawn_with_exit_hook(
        &self,
        tasks: &dyn Tasks,
        pty_registry: &PtyRegistry,
        spec: PtySpawnSpec,
        ready_tx: oneshot::Sender<Result<PtyReady, String>>,
        exit_hook: Option<PtyExitHook>,
    ) -> Arc<TaskHandle>;
}
