//! Free disk per host kind: a daemon host through its `DaemonDiskSource` (local `df`, or
//! `GetHostDisk` of another daemon); an SSH / Coder / VM host by running `df -Pk "$HOME"` over its
//! remote shell under `PROBE_DEADLINE`. The probe's failure is the host's unreachable reason.

use std::sync::Arc;

use async_trait::async_trait;

use crate::model::{HostDisk, RosterHostKind};
use crate::ports::{DaemonDiskSource, DiskProbe, ShellForHost};

/// The disk probe the daemon wires.
pub struct RemoteShellDiskProbe {
    shells: Arc<dyn ShellForHost>,
    daemons: Arc<dyn DaemonDiskSource>,
}

impl RemoteShellDiskProbe {
    pub fn new(shells: Arc<dyn ShellForHost>, daemons: Arc<dyn DaemonDiskSource>) -> Self {
        Self { shells, daemons }
    }
}

#[async_trait]
impl DiskProbe for RemoteShellDiskProbe {
    async fn free_disk(
        &self,
        subject: &str,
        host_id: &str,
        kind: RosterHostKind,
    ) -> Result<HostDisk, String> {
        let _ = (subject, host_id, kind, &self.shells, &self.daemons);
        todo!("TODO(host-roster): implement")
    }
}
