//! The registry's assistants, as rows and as the agent defs they stand for.

use async_trait::async_trait;
use tddy_discovery_api::api::agent_def::SpecializedAgentDef;
use tddy_rpc::Status;
use tddy_service_interface::proto::models::AssistantEntry;

/// The assistants of this daemon's model registry, as the agents they stand for.
///
/// A registry that cannot be read is an error, never "there are no assistants".
#[async_trait]
pub trait RegistryAssistants: Send + Sync {
    /// Every assistant's row.
    async fn assistants(&self) -> Result<Vec<AssistantEntry>, Status>;

    /// Every assistant as its agent def, without a credential.
    async fn agent_defs(&self) -> Result<Vec<SpecializedAgentDef>, Status>;

    /// The def of the assistant named `name`, with its provider's credential read on `caller`'s
    /// behalf. `None` when the registry defines no such assistant.
    async fn agent_def_with_credential(
        &self,
        name: &str,
        caller: &str,
    ) -> Result<Option<SpecializedAgentDef>, Status>;
}
