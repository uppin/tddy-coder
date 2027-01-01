//! Unit tests: a tool session's route file, resolved from the owner's vault for its agent.
//!
//! Changeset: docs/dev/1-WIP/2026-10-18-provider-route-tool-route.md

use std::sync::Arc;

use tddy_accounts_records::{endpoints_for, preset, presets, PresetEndpoint, ProviderAccount};
use tddy_coding_agent_specs::routed_agent;
use tddy_core::provider_route::{
    resolve_route, RouteChoice, RouteEndpoints, RouteSecret, RouteSources, RouteTarget,
};
use tddy_core::provider_route_file::route_from_json;
use tddy_credentials_api::api::{AccountId, SecretString};
use tddy_credentials_testing::InMemoryVaults;
use tddy_rpc::Code;

use crate::session_acting_identity::SessionAccountAccess;
use crate::tool_session_route::tool_session_route_json;

const ADA: &str = "ada";
const ADAS_SESSION: &str = "session-token-for-ada";

fn ada_holding_a_meta_account() -> SessionAccountAccess {
    let meta = preset("meta").expect("meta");
    let record = ProviderAccount {
        account: AccountId::new("meta-hackathon"),
        preset: meta,
        label: "Meta".to_string(),
        endpoints: endpoints_for(meta, None, None).expect("endpoints"),
        api_key: SecretString::new("a-meta-key"),
    }
    .to_record(1_760_000_000);
    SessionAccountAccess::new(
        &tddy_fs_testing::disk_fs(),
        Some(InMemoryVaults::open_for(ADA, vec![record])),
        Arc::new(|t: &str| (t == ADAS_SESSION).then(|| ADA.to_string())),
        ADAS_SESSION,
    )
}

/// The coding agents of a fixture host: every built-in spec, resolved as the daemon resolves them.
fn the_host_agents() -> Arc<crate::spec_launch::HostCodingAgents> {
    crate::host_coding_agents::host_coding_agents(
        &tddy_fs_testing::disk_fs(),
        Arc::new(tddy_actions_testing::a_tool_host(tddy_fs_testing::disk_fs()).build()),
        std::path::Path::new("/nonexistent-tddy-home"),
    )
    .expect("the built-in coding agents load")
}

fn on_meta() -> RouteSources {
    RouteSources {
        session: Some(RouteChoice::Account("meta-hackathon".to_string())),
        ..RouteSources::default()
    }
}

#[test]
fn a_codex_tool_session_on_meta_is_handed_a_route_file_with_its_provider() {
    // Given
    let access = ada_holding_a_meta_account();

    // When
    let json = tool_session_route_json(
        &access,
        Some(&the_host_agents()),
        "codex",
        &on_meta(),
        "muse-wonder-1.0",
    )
    .expect("resolves")
    .expect("a route");

    // Then
    let route = route_from_json(&json).expect("a route file");
    assert!(route
        .args
        .iter()
        .any(|a| a.contains("wire_api=\"responses\"")));
    let secrets: Vec<(&str, &str)> = route
        .secret_env
        .iter()
        .map(|(name, value)| (name.as_str(), value.expose()))
        .collect();
    assert_eq!(
        secrets,
        vec![("CODEX_PROVIDER_KEY", "a-meta-key")],
        "codex.yaml's route.key_env, never TDDY_ROUTE_API_KEY"
    );
}

#[test]
fn a_cursor_tool_session_with_an_account_is_refused() {
    // Given
    let access = ada_holding_a_meta_account();

    // When
    let refusal = tool_session_route_json(
        &access,
        Some(&the_host_agents()),
        "cursor",
        &on_meta(),
        "composer-2.5",
    )
    .expect_err("refused");

    // Then
    assert_eq!(refusal.code(), Code::InvalidArgument);
    assert!(refusal.message().contains("Cursor"));
}

#[test]
fn a_specialized_agent_definition_with_an_account_is_refused() {
    // Given
    let access = ada_holding_a_meta_account();

    // When
    let refusal = tool_session_route_json(
        &access,
        Some(&the_host_agents()),
        "repo-explorer",
        &on_meta(),
        "m",
    )
    .expect_err("a definition is its own endpoint");

    // Then
    assert_eq!(refusal.code(), Code::InvalidArgument);
}

#[test]
fn a_tool_session_that_chooses_nothing_gets_no_route_file() {
    // Given
    let access = ada_holding_a_meta_account();

    // Then
    assert_eq!(
        tool_session_route_json(
            &access,
            Some(&the_host_agents()),
            "claude",
            &RouteSources::default(),
            "opus"
        )
        .expect("no choice"),
        None
    );
}

#[test]
fn a_tool_session_on_an_account_that_names_no_agent_is_refused() {
    // Given
    let access = ada_holding_a_meta_account();

    // When
    let refusal = tool_session_route_json(
        &access,
        Some(&the_host_agents()),
        "",
        &on_meta(),
        "muse-wonder-1.0",
    )
    .expect_err("refused");

    // Then
    assert_eq!(refusal.code(), Code::InvalidArgument);
    assert!(refusal.message().contains("must name its agent"));
}

#[test]
fn codex_declares_every_responses_preset_under_the_label_the_accounts_table_gives_it() {
    // Given every preset whose endpoint can serve OpenAI Responses
    for preset in presets()
        .iter()
        .filter(|p| !matches!(p.openai_responses, PresetEndpoint::NotServed))
    {
        let target = RouteTarget {
            preset: preset.id.to_string(),
            endpoints: RouteEndpoints {
                openai_responses: Some("https://provider.example/v1".to_string()),
                ..RouteEndpoints::default()
            },
            api_key: RouteSecret::new("k"),
            model: "m".to_string(),
        };

        // When
        let agents = the_host_agents();
        let codex = routed_agent(agents.agents().get("codex").expect("codex is built in"));
        let route = resolve_route(&codex, &target)
            .unwrap_or_else(|refusal| panic!("{}: {refusal}", preset.id));

        // Then the Codex provider carries the preset's own label
        let name = format!(
            "model_providers.tddy-route.name={}",
            serde_json::to_string(preset.label).expect("json")
        );
        assert!(
            route.args.contains(&name),
            "{}: {:?}",
            preset.id,
            route.args
        );
    }
}
