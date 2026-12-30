//! The port a caller opens a coding agent's conversation through, without naming the drivers.
//!
//! The drivers start processes and threads, so they stay in the implementation, which provides
//! the port; wiring hands it to the caller.

use std::os::unix::net::UnixStream;
use std::sync::Arc;

use tddy_session_store_api::api::error::BackendError;

use crate::api::acp::{
    AcpAgentCommand, ConversationDriver, HeadlessCommand, OpenSession, PermissionHandler,
};
use crate::api::adapters::PreparedAcpHooks;

/// What an ACP conversation is opened with, whichever way its agent is reached.
pub struct AcpOpening<'a> {
    pub session: OpenSession,
    pub permissions: Arc<dyn PermissionHandler>,
    pub hooks: &'a PreparedAcpHooks,
}

/// Which half of opening an ACP conversation failed.
#[derive(Debug)]
pub enum AcpOpenError {
    /// The agent could not be started, or reached over its stream.
    Agent(BackendError),
    /// The agent runs, but its session did not open.
    Session(BackendError),
}

/// Opens a coding agent's conversation: headless, over a command, or over a stream.
#[async_trait::async_trait]
pub trait ConversationDrivers: Send + Sync {
    /// A conversation whose every turn runs `command`; nothing is started until a turn is.
    fn headless(&self, command: HeadlessCommand) -> Arc<dyn ConversationDriver>;

    /// Start the ACP agent `command` names and open its session.
    async fn open_spawned(
        &self,
        command: AcpAgentCommand,
        opening: AcpOpening<'_>,
    ) -> Result<Arc<dyn ConversationDriver>, AcpOpenError>;

    /// Open the session of an ACP agent already running and reachable over `stream`.
    async fn open_relayed(
        &self,
        stream: UnixStream,
        opening: AcpOpening<'_>,
    ) -> Result<Arc<dyn ConversationDriver>, AcpOpenError>;
}
