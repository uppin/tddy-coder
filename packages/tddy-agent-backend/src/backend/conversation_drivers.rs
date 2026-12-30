//! [`ConversationDrivers`] over this crate's ACP and headless drivers.

use std::os::unix::net::UnixStream;
use std::sync::Arc;

use tddy_agent_backend_api::api::acp::{AcpAgentCommand, ConversationDriver, HeadlessCommand};
use tddy_agent_backend_api::api::conversation_drivers::{
    AcpOpenError, AcpOpening, ConversationDrivers,
};

use super::acp_driver::AcpDriver;
use super::headless_driver::{open_acp_conversation, HeadlessDriver};

/// The drivers that run on this host, reading and writing through `fs`.
pub struct LocalConversationDrivers {
    fs: Arc<dyn tddy_fs_contract::Fs>,
}

impl LocalConversationDrivers {
    #[must_use]
    pub fn new(fs: Arc<dyn tddy_fs_contract::Fs>) -> Self {
        Self { fs }
    }
}

async fn open_session_over(
    driver: AcpDriver,
    opening: AcpOpening<'_>,
) -> Result<Arc<dyn ConversationDriver>, AcpOpenError> {
    let conversation = open_acp_conversation(driver, opening.session, opening.hooks)
        .await
        .map_err(AcpOpenError::Session)?;
    Ok(Arc::new(conversation))
}

#[async_trait::async_trait]
impl ConversationDrivers for LocalConversationDrivers {
    fn headless(&self, command: HeadlessCommand) -> Arc<dyn ConversationDriver> {
        Arc::new(HeadlessDriver::new(Arc::clone(&self.fs), command))
    }

    async fn open_spawned(
        &self,
        command: AcpAgentCommand,
        opening: AcpOpening<'_>,
    ) -> Result<Arc<dyn ConversationDriver>, AcpOpenError> {
        let driver = AcpDriver::spawn(
            Arc::clone(&self.fs),
            command,
            Arc::clone(&opening.permissions),
            Arc::clone(&opening.hooks.hooks),
        )
        .map_err(AcpOpenError::Agent)?;
        open_session_over(driver, opening).await
    }

    async fn open_relayed(
        &self,
        stream: UnixStream,
        opening: AcpOpening<'_>,
    ) -> Result<Arc<dyn ConversationDriver>, AcpOpenError> {
        let driver = AcpDriver::spawn_over(
            Arc::clone(&self.fs),
            stream,
            Arc::clone(&opening.permissions),
            Arc::clone(&opening.hooks.hooks),
        )
        .map_err(AcpOpenError::Agent)?;
        open_session_over(driver, opening).await
    }
}
