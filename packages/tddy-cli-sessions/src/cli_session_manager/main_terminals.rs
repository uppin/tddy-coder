//! The manager as the ports of its interface: what another module spawns, records and watches a
//! session's main terminal through.

use std::path::Path;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use tddy_task_api::api::TaskStatus;
use tddy_task_terminal::TerminalCapture;
use tokio::sync::watch;

use super::{main_capture_recording_path, CliSessionManager, PtyHandle};
use crate::api::{MainTerminals, RenderedMain, SessionTerminal};

#[async_trait]
impl MainTerminals for CliSessionManager {
    async fn spawn_main(
        &self,
        session_id: &str,
        main: RenderedMain,
    ) -> anyhow::Result<Arc<dyn SessionTerminal>> {
        let argv = Self::with_launch_flags(main.argv, main.prompt.as_deref(), None, &main.flags);
        let handle: Arc<dyn SessionTerminal> = self
            .spawn_rendered_main(
                session_id,
                &main.session_type,
                main.worktree_path,
                &main.model,
                argv,
                main.env,
                main.os_user.as_deref(),
                main.on_exit,
            )
            .await?;
        Ok(handle)
    }

    async fn record_main(&self, session_id: &str, tddy_data_dir: &Path) {
        let recording = main_capture_recording_path(tddy_data_dir, session_id);
        self.record_main_capture(session_id, recording).await;
    }
}

impl SessionTerminal for PtyHandle {
    fn pid(&self) -> u32 {
        self.pid
    }

    fn ended(&self) -> watch::Receiver<bool> {
        self.pty_done.clone()
    }

    fn task_status(&self) -> TaskStatus {
        PtyHandle::task_status(self)
    }

    fn capture(&self) -> Arc<Mutex<TerminalCapture>> {
        Arc::clone(&self.capture)
    }
}
