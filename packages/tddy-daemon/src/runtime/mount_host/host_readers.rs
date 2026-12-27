//! The host service's as-user readers — the host tooling probe and the user-file reader — which
//! run their programs as the OS user they ask about.

use std::sync::Arc;

use tddy_fs::DiskFs;
use tddy_host_service::host_private_key::SpawnedHostUserFiles;
use tddy_host_service::host_tooling::SubprocessHostToolingProbe;
use tddy_host_service::HostServiceImpl;
use tddy_spawn::brokered_user_runner::BackendUserRunner;

use crate::config::DaemonConfig;

/// `host_service` probing host tooling and reading user files through `user_runner`.
pub(super) fn with_user_readers(
    host_service: HostServiceImpl,
    config: &DaemonConfig,
    user_runner: &Arc<BackendUserRunner>,
) -> HostServiceImpl {
    host_service
        .with_host_tooling(Arc::new(
            SubprocessHostToolingProbe::for_config(config, Arc::new(DiskFs))
                .with_user_runner(Arc::clone(user_runner)),
        ))
        .with_host_user_files(Arc::new(
            SpawnedHostUserFiles::new(Arc::new(DiskFs)).with_user_runner(Arc::clone(user_runner)),
        ))
}
