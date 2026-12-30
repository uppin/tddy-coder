//! [`SessionSpawner`] over this host's spawn backend: `tddy-supervisor`, the forked spawn worker,
//! or this process.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use tddy_daemon_kernel_config::DaemonConfig;
use tddy_fs_contract::Fs;

use crate::api::session_spawn::{
    SessionSpawnError, SessionSpawnRequest, SessionSpawner, SpawnResult,
};
use crate::spawn_worker::{
    build_spawn_request, livekit_creds_of, spawn_options_of, SpawnClient, SpawnRequest,
};
use crate::spawner::{self, StartupWatch};
use crate::supervisor_client::SpawnBackendChoice;

/// Spawns a session's process through the backend this daemon chose at startup, bounded by
/// `spawn_worker_request_timeout`.
///
/// With a supervisor configured, the session is started by it — an unreachable supervisor fails
/// the start rather than spawning the session as the daemon's own user.
pub struct BackendSessionSpawner {
    backend: SpawnBackendChoice,
    /// The forked spawn worker; without one an unsupervised daemon spawns from this process.
    worker: Option<Arc<SpawnClient>>,
    config: Arc<DaemonConfig>,
    tddy_data_dir: PathBuf,
    fs: Arc<dyn Fs>,
}

impl BackendSessionSpawner {
    pub fn new(
        backend: SpawnBackendChoice,
        worker: Option<Arc<SpawnClient>>,
        config: Arc<DaemonConfig>,
        tddy_data_dir: PathBuf,
        fs: Arc<dyn Fs>,
    ) -> Self {
        Self {
            backend,
            worker,
            config,
            tddy_data_dir,
            fs,
        }
    }

    /// `request` with what this host's configuration decides, as the backends take it. The child's
    /// log document is left out: reading it is disk I/O, which each backend places itself.
    fn spawn_request(&self, request: &SessionSpawnRequest<'_>) -> SpawnRequest {
        build_spawn_request(
            request.os_user,
            request.tool_path,
            &self.tddy_data_dir,
            request.repo_path,
            request.livekit,
            request.options,
            self.config.log.as_ref(),
            None,
            StartupWatch::from_config(&self.config),
        )
    }

    async fn spawn_supervised(
        &self,
        socket_path: &Path,
        request: SessionSpawnRequest<'_>,
    ) -> Result<SpawnResult, SessionSpawnError> {
        let timeout = self.config.spawn_worker_request_timeout();
        let mut req = self.spawn_request(&request);
        req.coder_log_config_yaml =
            spawner::coder_log_config_yaml_on(&*self.fs, self.config.coder_config_path.as_deref());
        match tokio::time::timeout(
            timeout,
            crate::supervisor_spawn::spawn_session_via_supervisor(&*self.fs, socket_path, &req),
        )
        .await
        {
            Ok(result) => result.map_err(SessionSpawnError::Failed),
            Err(_elapsed) => Err(SessionSpawnError::TimedOut {
                via: Some("tddy-supervisor"),
                after: timeout,
            }),
        }
    }

    /// Through the forked worker, or from this process without one; on the blocking pool either way.
    async fn spawn_unsupervised(
        &self,
        request: SessionSpawnRequest<'_>,
    ) -> Result<SpawnResult, SessionSpawnError> {
        let timeout = self.config.spawn_worker_request_timeout();
        let mut req = self.spawn_request(&request);
        let repo_path = request.repo_path.to_path_buf();
        let tddy_data_dir = self.tddy_data_dir.clone();
        let config = Arc::clone(&self.config);
        let worker = self.worker.clone();
        let fs = Arc::clone(&self.fs);
        let join = tokio::task::spawn_blocking(move || {
            req.coder_log_config_yaml =
                spawner::coder_log_config_yaml_on(&*fs, config.coder_config_path.as_deref());
            match worker {
                Some(client) => client.spawn(req),
                None => spawner::spawn_as_user(
                    &*fs,
                    &req.os_user,
                    &req.tool_path,
                    &tddy_data_dir,
                    &repo_path,
                    &livekit_creds_of(&req),
                    spawn_options_of(&req),
                    &req.child_log_level,
                    &req.child_log_format,
                    req.coder_log_config_yaml.as_deref(),
                    StartupWatch::from_config(&config),
                ),
            }
        });
        match tokio::time::timeout(timeout, join).await {
            Ok(Ok(result)) => result.map_err(SessionSpawnError::Failed),
            Ok(Err(join_e)) => Err(SessionSpawnError::Failed(anyhow::anyhow!(
                "spawn task join: {join_e}"
            ))),
            Err(_elapsed) => Err(SessionSpawnError::TimedOut {
                via: None,
                after: timeout,
            }),
        }
    }
}

#[async_trait]
impl SessionSpawner for BackendSessionSpawner {
    async fn spawn_session(
        &self,
        request: SessionSpawnRequest<'_>,
    ) -> Result<SpawnResult, SessionSpawnError> {
        match &self.backend {
            SpawnBackendChoice::Supervisor { socket_path } => {
                self.spawn_supervised(socket_path, request).await
            }
            SpawnBackendChoice::ForkedWorker => self.spawn_unsupervised(request).await,
        }
    }
}
