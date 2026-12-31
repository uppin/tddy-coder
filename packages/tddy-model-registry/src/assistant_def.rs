//! Projecting a stored assistant onto a [`SpecializedAgentDef`] — the mapping that makes an
//! assistant created in the web a selectable `--agent <name>`, since `tddy-coder`'s
//! `create_workflow_backend` resolves a named def before anything else.

use async_trait::async_trait;
use tddy_discovery_api::api::agent_def::{SpecializedAgentDef, SubagentTool};
use tddy_rpc::Status;
use tddy_service_interface::proto::models::{AssistantEntry, ProviderEntry};

use crate::api::assistants::RegistryAssistants;
use crate::error::ModelRegistryError;
use crate::store::ModelRegistryStore;

/// How many model round trips an assistant's internal tool loop may take before it must answer.
/// The same default a YAML-defined subagent gets.
const DEFAULT_MAX_TURNS: u32 = 10;

/// Build the agent def for `assistant`, given the provider row it names.
///
/// `provider` must be that provider: pairing an assistant with a different row would silently
/// point the def's `base_url` at an endpoint the assistant was never built for, so a mismatch is
/// [`ModelRegistryError::NotFound`] rather than a def nobody would notice was wrong.
///
/// The def carries **no credential** — the provider row's key belongs to whoever asked, and this
/// function is not told who that is. Use [`registry_agent_def_with_credential`] on the path that
/// actually starts a session; listing paths (`ListAgents`) deliberately keep the keyless def.
pub fn assistant_to_agent_def(
    assistant: &AssistantEntry,
    provider: &ProviderEntry,
) -> Result<SpecializedAgentDef, ModelRegistryError> {
    if assistant.provider_id != provider.provider_id {
        return Err(ModelRegistryError::NotFound(format!(
            "assistant '{}' names provider {}, not {}",
            assistant.name, assistant.provider_id, provider.provider_id
        )));
    }

    let tools = assistant
        .tools
        .iter()
        .map(|name| {
            SubagentTool::from_catalog_name(name)
                .ok_or_else(|| ModelRegistryError::UnknownTool(name.clone()))
        })
        .collect::<Result<Vec<_>, _>>()?;

    Ok(SpecializedAgentDef {
        name: assistant.name.clone(),
        label: non_empty(&assistant.label),
        model: assistant.model_id.clone(),
        base_url: provider.base_url.clone(),
        api_key: None,
        system_prompt: non_empty(&assistant.system_prompt),
        system_prompt_path: None,
        usage_notes: non_empty(&assistant.usage_notes),
        tools,
        max_turns: DEFAULT_MAX_TURNS,
        // The main-agent tools this assistant stands in for. An assistant is offered as an
        // attachable subagent (`ListSubagents` resolves the registry alongside
        // `<tddyhome>/agents/*.yaml`), so this is what a session withdraws from its own agent when
        // it attaches one — without it the main agent keeps every tool and never delegates.
        replaces: assistant.replaces.clone(),
    })
}

/// Every assistant in `store`, projected onto its agent def — the registry as a third source of
/// specialized agent defs alongside the builtins and `<tddyhome>/agents/*.yaml`.
///
/// An assistant whose provider row has gone missing fails the whole call rather than being dropped
/// from the list: silently omitting it would turn "this assistant's endpoint is unknown" into
/// "there is no such agent", and the session would be started as something else entirely.
pub async fn registry_agent_defs(
    store: &ModelRegistryStore,
) -> Result<Vec<SpecializedAgentDef>, ModelRegistryError> {
    let providers = store.list_providers().await?;
    let assistants = store.list_assistants().await?;
    assistants
        .iter()
        .map(|assistant| {
            let provider = providers
                .iter()
                .find(|p| p.provider_id == assistant.provider_id)
                .ok_or_else(|| {
                    ModelRegistryError::NotFound(format!(
                        "assistant '{}' names provider {}, which is no longer in this registry",
                        assistant.name, assistant.provider_id
                    ))
                })?;
            assistant_to_agent_def(assistant, provider)
        })
        .collect()
}

/// The agent def for the registry assistant named `name`, carrying the credential of the provider
/// it is built on — read on `caller`'s behalf, exactly as the chat path reads it.
///
/// `None` when this registry has no assistant of that name (the name is a YAML def, a builtin, or
/// nothing at all — none of which is this function's business).
///
/// Without the credential the session starts "successfully" and every model call 401s, which is
/// indistinguishable from a broken assistant. An assistant built on *another operator's* provider
/// is refused here rather than started keyless, on the same rule the chat path applies.
pub async fn registry_agent_def_with_credential(
    store: &ModelRegistryStore,
    name: &str,
    caller: &str,
) -> Result<Option<SpecializedAgentDef>, ModelRegistryError> {
    let assistants = store.list_assistants().await?;
    let Some(assistant) = assistants.iter().find(|a| a.name == name) else {
        return Ok(None);
    };
    let provider = store.provider(&assistant.provider_id).await?;
    let mut def = assistant_to_agent_def(assistant, &provider)?;
    def.api_key = store.credential_for(&assistant.provider_id, caller).await?;
    Ok(Some(def))
}

/// The store as its callers read it. Each refusal becomes the `Status` the RPC surface answers,
/// which also logs a storage failure.
#[async_trait]
impl RegistryAssistants for ModelRegistryStore {
    async fn assistants(&self) -> Result<Vec<AssistantEntry>, Status> {
        Ok(self.list_assistants().await?)
    }

    async fn agent_defs(&self) -> Result<Vec<SpecializedAgentDef>, Status> {
        Ok(registry_agent_defs(self).await?)
    }

    async fn agent_def_with_credential(
        &self,
        name: &str,
        caller: &str,
    ) -> Result<Option<SpecializedAgentDef>, Status> {
        Ok(registry_agent_def_with_credential(self, name, caller).await?)
    }
}

/// A proto string field carries "" for absent; the def's optional fields carry `None`.
fn non_empty(value: &str) -> Option<String> {
    (!value.is_empty()).then(|| value.to_string())
}
