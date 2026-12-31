//! The model registry as its callers read it: through the `RegistryAssistants` port, which answers
//! `tddy_rpc::Status` rather than the store's own error.

use tddy_model_registry::api::assistants::RegistryAssistants;
use tddy_model_registry::{ModelRegistryStore, NewAssistant, NewProvider};
use tddy_rpc::Code;
use tddy_service_interface::proto::models::ProviderKind;

const THIS_DAEMON: &str = "workstation-1";
const THE_OWNER: &str = "alice";
const ANOTHER_OPERATOR: &str = "bob";
const THE_PROVIDERS_KEY: &str = "fw-secret-key";

/// A registry whose one assistant is built on `THE_OWNER`'s credentialed provider.
async fn a_registry_with_a_credentialed_assistant() -> (tempfile::TempDir, ModelRegistryStore) {
    let dir = tempfile::tempdir().expect("a tempdir for the registry db");
    let store = ModelRegistryStore::open_on(
        &dir.path().join("models.db"),
        THIS_DAEMON,
        &dir.path().join("agents"),
        tddy_fs_testing::disk_fs(),
        std::sync::Arc::new(tddy_discovery_api::api::agent_def::DirectoryAgentDefs),
    )
    .await
    .expect("open the registry store");
    let provider = store
        .create_provider(
            NewProvider {
                kind: ProviderKind::Fireworks,
                label: "Fireworks".to_string(),
                base_url: "https://api.fireworks.ai/inference".to_string(),
                api_key: Some(THE_PROVIDERS_KEY.to_string()),
            },
            THE_OWNER,
        )
        .await
        .expect("create the provider");
    store
        .create_assistant(
            NewAssistant {
                name: "repo-reader".to_string(),
                label: "Repo reader".to_string(),
                provider_id: provider.provider_id,
                model_id: "qwen3:32b".to_string(),
                system_prompt: "You read repositories.".to_string(),
                tools: vec!["Read".to_string()],
                replaces: Vec::new(),
                usage_notes: None,
            },
            THE_OWNER,
        )
        .await
        .expect("create the assistant");
    (dir, store)
}

#[tokio::test]
async fn answers_another_operator_with_permission_denied() {
    // Given
    let (_dir, store) = a_registry_with_a_credentialed_assistant().await;
    let registry: &dyn RegistryAssistants = &store;

    // When
    let refusal = registry
        .agent_def_with_credential("repo-reader", ANOTHER_OPERATOR)
        .await
        .expect_err("the provider is not theirs");

    // Then
    assert_eq!(refusal.code, Code::PermissionDenied);
}

#[tokio::test]
async fn lists_defs_without_the_key_that_the_owners_def_carries() {
    // Given
    let (_dir, store) = a_registry_with_a_credentialed_assistant().await;
    let registry: &dyn RegistryAssistants = &store;

    // When
    let listed = registry.agent_defs().await.expect("list the defs");
    let started = registry
        .agent_def_with_credential("repo-reader", THE_OWNER)
        .await
        .expect("resolve the def")
        .expect("the registry defines this agent");

    // Then
    let listed_keys: Vec<Option<String>> = listed.into_iter().map(|def| def.api_key).collect();
    assert_eq!(
        (listed_keys, started.api_key),
        (vec![None], Some(THE_PROVIDERS_KEY.to_string()))
    );
}
