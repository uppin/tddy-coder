//! Coding-agent conversations over the drivers a host wires in.

use std::sync::Arc;

use tddy_agent_backend_api::api::acp::HeadlessCommand;
use tddy_agent_backend_api::api::conversation_drivers::{
    AcpOpenError, AcpOpening, ConversationDrivers,
};
use tddy_coding_subagent_api::api::launcher::{AgentTransport, LaunchedAgent};
use tddy_coding_subagent_api::api::sessions::{
    AcpConversationOpening, CodingAgentConversation, CodingAgentSessions,
};

use crate::parked_permissions::ParkedPermissions;
use crate::session::CodingAgentSession;

/// Conversations over the drivers it is given, each with permission requests of its own.
pub struct DrivenCodingAgentSessions {
    drivers: Arc<dyn ConversationDrivers>,
}

impl DrivenCodingAgentSessions {
    #[must_use]
    pub fn new(drivers: Arc<dyn ConversationDrivers>) -> Self {
        Self { drivers }
    }
}

#[async_trait::async_trait]
impl CodingAgentSessions for DrivenCodingAgentSessions {
    fn headless(
        &self,
        command: HeadlessCommand,
        model: String,
    ) -> Box<dyn CodingAgentConversation> {
        Box::new(CodingAgentSession::over(
            self.drivers.headless(command),
            model,
        ))
    }

    async fn open_acp(
        &self,
        opening: AcpConversationOpening,
    ) -> Result<Box<dyn CodingAgentConversation>, AcpOpenError> {
        let AcpConversationOpening {
            agent: LaunchedAgent { transport, hooks },
            session,
            model,
        } = opening;
        // The driver asks and the session parks on one handle.
        let permissions = Arc::new(ParkedPermissions::default());
        let opening = AcpOpening {
            session,
            permissions: permissions.clone(),
            hooks: &hooks,
        };
        let conversation = match transport {
            AgentTransport::Command(command) => self.drivers.open_spawned(command, opening).await?,
            AgentTransport::Stream(stream) => self.drivers.open_relayed(stream, opening).await?,
        };
        Ok(Box::new(CodingAgentSession::with_conversation(
            conversation,
            permissions,
            model,
            Some(hooks),
        )))
    }
}
