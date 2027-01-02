//! The [`PtySpawner`] port over this crate's [`PtyRuntime`].

use std::sync::Arc;

use async_trait::async_trait;
use tddy_task_api::api::{TaskHandle, Tasks};
use tokio::sync::oneshot;

#[cfg(unix)]
use crate::api::AdoptedPtySpec;
use crate::api::{PtyExitHook, PtyReady, PtyRegistry, PtySpawnSpec, PtySpawner};
use crate::runtime::PtyRuntime;

/// Spawns on a pseudo-terminal of this host.
pub struct NativePtySpawner;

#[async_trait]
impl PtySpawner for NativePtySpawner {
    async fn spawn_with_exit_hook(
        &self,
        tasks: &dyn Tasks,
        pty_registry: &PtyRegistry,
        spec: PtySpawnSpec,
        ready_tx: oneshot::Sender<Result<PtyReady, String>>,
        exit_hook: Option<PtyExitHook>,
    ) -> Arc<TaskHandle> {
        PtyRuntime::spawn_with_exit_hook(tasks, pty_registry, spec, ready_tx, exit_hook).await
    }

    #[cfg(unix)]
    async fn adopt_with_exit_hook(
        &self,
        tasks: &dyn Tasks,
        pty_registry: &PtyRegistry,
        adopted: AdoptedPtySpec,
        ready_tx: oneshot::Sender<Result<PtyReady, String>>,
        exit_hook: Option<PtyExitHook>,
    ) -> Arc<TaskHandle> {
        PtyRuntime::adopt_with_exit_hook(tasks, pty_registry, adopted, ready_tx, exit_hook).await
    }
}
