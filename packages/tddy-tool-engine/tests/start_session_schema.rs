//! What `StartSession`'s schema tells the calling agent, and the request its arguments become
//! (`#start-parity` 2/9).
//!
//! Feature doc: docs/ft/daemon/project-concept.md § Project-home tools.

use std::collections::BTreeSet;

use pretty_assertions::assert_eq;
use serde_json::Value;
use tddy_service_interface::proto::session::StartSessionRequest;
use tddy_tool_engine_api::api::start_session_args::{
    start_session_schema, start_session_schema_without_choices, AgentChoice, HostChoice,
    SessionTypeChoice, StartChoices, StartContext, StartSessionArgs,
};

/// One agent a daemon offers, as injected data: a harness that must name a model (and takes
/// permission modes) and one that need not.
fn an_agent(session_type: &str, requires_model: bool) -> AgentChoice {
    AgentChoice {
        session_type: session_type.to_string(),
        label: session_type.to_string(),
        requires_model,
        permission_modes: if requires_model {
            [
                "auto",
                "default",
                "acceptEdits",
                "plan",
                "bypassPermissions",
            ]
            .iter()
            .map(ToString::to_string)
            .collect()
        } else {
            Vec::new()
        },
        routable: true,
    }
}

fn choices() -> StartChoices {
    StartChoices {
        hosts: vec![
            HostChoice {
                daemon_instance_id: "host-a".to_string(),
                label: "Host A".to_string(),
            },
            HostChoice {
                daemon_instance_id: "host-b".to_string(),
                label: "Host B".to_string(),
            },
        ],
        recipes: vec![
            "tdd".to_string(),
            "bugfix".to_string(),
            "pr-stack".to_string(),
        ],
        agents: vec![an_agent("claude-cli", true), an_agent("warp-cli", false)],
        session_types: ["tool", "claude-cli", "warp-cli"]
            .into_iter()
            .map(|session_type| SessionTypeChoice {
                session_type: session_type.to_string(),
                label: format!("{session_type} label"),
            })
            .collect(),
    }
}

fn schema() -> Value {
    start_session_schema(&choices())
}

fn enum_of(property: &str) -> Vec<String> {
    serde_json::from_value(schema()["properties"][property]["enum"].clone())
        .unwrap_or_else(|_| panic!("{property} carries an enum"))
}

/// The values of `discriminant` whose `if`/`then` branch makes `field` required.
fn values_requiring(discriminant: &str, field: &str) -> BTreeSet<String> {
    schema()["allOf"]
        .as_array()
        .expect("the schema states its conditional requirements in allOf")
        .iter()
        .filter(|rule| {
            rule["then"]["required"]
                .as_array()
                .is_some_and(|required| required.iter().any(|r| r == field))
        })
        .filter_map(|rule| rule["if"]["properties"][discriminant]["const"].as_str())
        .map(str::to_string)
        .collect()
}

#[test]
fn session_type_offers_every_injected_declared_session_type_and_workspace() {
    // Given
    let mut expected: Vec<String> = choices()
        .session_types
        .iter()
        .map(|choice| choice.session_type.clone())
        .collect();
    expected.push("workspace".to_string());

    // Then
    assert_eq!(enum_of("session_type"), expected);
}

#[test]
fn without_choices_session_type_is_a_free_string_pointing_at_the_declared_types() {
    // When
    let property = start_session_schema_without_choices()["properties"]["session_type"].clone();

    // Then
    assert_eq!(
        (
            property["type"].as_str(),
            property.get("enum").is_none(),
            property["description"]
                .as_str()
                .is_some_and(|d| d.contains("DescribeSessionStartOptions")),
        ),
        (Some("string"), true, true)
    );
}

#[test]
fn the_host_is_this_host_or_any_eligible_host() {
    assert_eq!(enum_of("daemon_instance_id"), vec!["", "host-a", "host-b"]);
}

#[test]
fn the_recipe_is_one_the_daemon_supports_or_none() {
    assert_eq!(enum_of("recipe"), vec!["", "tdd", "bugfix", "pr-stack"]);
}

#[test]
fn permission_mode_and_branch_intent_are_their_closed_lists() {
    assert_eq!(
        enum_of("permission_mode"),
        vec![
            "",
            "auto",
            "default",
            "acceptEdits",
            "plan",
            "bypassPermissions"
        ]
    );
    assert_eq!(
        enum_of("branch_worktree_intent"),
        vec!["", "new_branch_from_base", "work_on_selected_branch"]
    );
}

#[test]
fn model_is_required_exactly_for_the_harnesses_that_need_one() {
    // Given
    let expected: BTreeSet<String> = choices()
        .agents
        .iter()
        .filter(|agent| agent.requires_model)
        .map(|agent| agent.session_type.clone())
        .collect();

    // Then
    assert_eq!(values_requiring("session_type", "model"), expected);
}

#[test]
fn working_on_a_selected_branch_requires_naming_it() {
    assert_eq!(
        values_requiring("branch_worktree_intent", "selected_branch_to_work_on"),
        BTreeSet::from(["work_on_selected_branch".to_string()])
    );
}

#[test]
fn every_argument_is_described_and_only_session_type_is_always_required() {
    // When
    let schema = schema();

    // Then
    let properties = schema["properties"].as_object().expect("properties");
    assert!(
        properties.len() > 20,
        "the schema offers {} arguments",
        properties.len()
    );
    for (name, property) in properties {
        let description = property["description"].as_str().unwrap_or_default();
        assert!(!description.trim().is_empty(), "{name} has no description");
    }
    assert_eq!(schema["required"], serde_json::json!(["session_type"]));
    assert_eq!(schema["additionalProperties"], false);
}

fn a_context() -> StartContext {
    StartContext {
        session_token: "token-1".to_string(),
        project_id: "project-1".to_string(),
        orchestrator_session_id: "home-1".to_string(),
        orchestrator_daemon_instance_id: "host-a".to_string(),
    }
}

#[test]
fn every_argument_reaches_the_request_under_its_own_name() {
    // Given arguments with every field set to a value of its own
    let args: StartSessionArgs = serde_json::from_value(serde_json::json!({
        "session_type": "claude-cli",
        "daemon_instance_id": "host-b",
        "tool_path": "/usr/bin/tddy-coder",
        "agent": "claude",
        "recipe": "bugfix",
        "model": "opus",
        "provider_account_id": "account-1",
        "provider_built_in": true,
        "branch_worktree_intent": "new_branch_from_base",
        "new_branch_name": "feature/x",
        "selected_integration_base_ref": "origin/main",
        "selected_branch_to_work_on": "feature/y",
        "create_remote_branch": true,
        "initial_prompt": "do the thing",
        "permission_mode": "plan",
        "dangerously_skip_permissions": true,
        "work_queue_parent": "parent-1",
        "work_queue_parent_daemon_instance_id": "host-c",
        "work_item_id": "node-1",
        "sandbox": true,
        "managed_codebase": true,
        "sandboxed_codebase": true,
        "codebase_daemon_instance_id": "host-d",
        "ssh_config_host": "builder",
        "semantic_index": true,
        "run_in_tmux": true,
        "specialized_agents": ["fastcontext"],
        "clone_placed_agents": ["fastcontext"],
        "attachments": [],
        "session_role": "orchestrator",
    }))
    .expect("every argument parses");

    // When
    let request = args.into_request(a_context());

    // Then
    assert_eq!(
        request,
        StartSessionRequest {
            session_token: "token-1".to_string(),
            project_id: "project-1".to_string(),
            on_branch_conflict: "reject".to_string(),
            orchestrator_session_id: "home-1".to_string(),
            orchestrator_daemon_instance_id: "host-a".to_string(),
            session_type: "claude-cli".to_string(),
            daemon_instance_id: "host-b".to_string(),
            tool_path: "/usr/bin/tddy-coder".to_string(),
            agent: "claude".to_string(),
            recipe: "bugfix".to_string(),
            model: "opus".to_string(),
            provider_account_id: "account-1".to_string(),
            provider_built_in: true,
            branch_worktree_intent: "new_branch_from_base".to_string(),
            new_branch_name: "feature/x".to_string(),
            selected_integration_base_ref: "origin/main".to_string(),
            selected_branch_to_work_on: "feature/y".to_string(),
            create_remote_branch: true,
            initial_prompt: "do the thing".to_string(),
            permission_mode: "plan".to_string(),
            dangerously_skip_permissions: true,
            work_queue_parent: "parent-1".to_string(),
            work_queue_parent_daemon_instance_id: "host-c".to_string(),
            work_item_id: "node-1".to_string(),
            sandbox: true,
            managed_codebase: true,
            sandboxed_codebase: true,
            codebase_daemon_instance_id: "host-d".to_string(),
            ssh_config_host: "builder".to_string(),
            semantic_index: true,
            run_in_tmux: Some(true),
            specialized_agents: vec!["fastcontext".to_string()],
            clone_placed_agents: vec!["fastcontext".to_string()],
            session_role: "orchestrator".to_string(),
            ..Default::default()
        }
    );
}

#[test]
fn a_host_document_attachment_reaches_the_request_as_one() {
    // Given
    let args: StartSessionArgs = serde_json::from_value(serde_json::json!({
        "session_type": "workspace",
        "attachments": [{
            "basename": "brief.md",
            "daemon_instance_id": "host-a",
            "scope": "HOST_DOCUMENT_SCOPE_PROJECT_REPO",
            "project_id": "project-1",
            "relative_path": "docs/brief.md",
        }],
    }))
    .expect("an attachment parses");

    // When
    let request = args.into_request(a_context());

    // Then
    assert_eq!(request.attachments.len(), 1);
    let attachment = &request.attachments[0];
    assert_eq!(attachment.basename, "brief.md");
    let Some(tddy_service_interface::proto::session::session_attachment::Source::HostDocument(
        document,
    )) = &attachment.source
    else {
        panic!("the attachment is a host document: {attachment:?}");
    };
    assert_eq!(document.daemon_instance_id, "host-a");
    assert_eq!(document.project_id, "project-1");
    assert_eq!(document.relative_path, "docs/brief.md");
    assert_eq!(
        document.scope,
        tddy_service_interface::proto::types::HostDocumentScope::ProjectRepo as i32
    );
}

#[test]
fn an_argument_the_tool_does_not_offer_is_refused_by_name() {
    // When
    let refused = serde_json::from_value::<StartSessionArgs>(serde_json::json!({
        "session_type": "workspace",
        "repo_path": "/home/me/checkout",
    }))
    .expect_err("a withheld field is not an argument");

    // Then
    assert!(refused.to_string().contains("repo_path"), "{refused}");
}

// ---------------------------------------------------------------------------
// `#remote-shell` 11/11 — a derived host is named with `target`
// ---------------------------------------------------------------------------

#[test]
fn target_is_offered_as_a_derived_host_id() {
    // When
    let target = &schema()["properties"]["target"];

    // Then it is a free string that points the agent at the derived hosts the options list
    let description = target["description"].as_str().unwrap_or_default();
    assert_eq!(target["type"], Value::from("string"));
    assert!(
        description.contains("DescribeSessionStartOptions.derived_hosts")
            && description.contains("Exclusive with `ssh_config_host`"),
        "the description names where the ids come from and what the field excludes: {description}"
    );
}

#[test]
fn ssh_config_host_says_a_wildcard_is_not_an_alias() {
    // When
    let description = schema()["properties"]["ssh_config_host"]["description"]
        .as_str()
        .unwrap_or_default()
        .to_string();

    // Then an agent that read `Host coder.*` in a config is told it is not a host to name here
    assert!(
        description.contains("wildcard") && description.contains("`target`"),
        "{description}"
    );
}

// ---------------------------------------------------------------------------
// An empty `new_branch_name` is not generated for every agent
// ---------------------------------------------------------------------------

#[test]
fn new_branch_name_says_an_agent_requiring_one_refuses_it_empty() {
    // When
    let description = schema()["properties"]["new_branch_name"]["description"]
        .as_str()
        .unwrap_or_default()
        .to_string();

    // Then an agent about to send `new_branch_from_base` with no name is told that a harness
    // declaring `branch_name_required` refuses it, and that an empty intent is the way to have
    // one generated
    assert!(
        description.contains("`branch_name_required`")
            && description.contains("refuse")
            && description.contains("empty `branch_worktree_intent`"),
        "{description}"
    );
}

/// `#workqueue` 1/14: the `pr-stack` recipe is removed, and with it the start option that seeded a
/// stack from an existing session's branch. `StartSession` no longer offers it.
#[test]
fn start_session_offers_no_stack_base_session_argument() {
    // When
    let schema = schema();

    // Then
    let offered = schema["properties"]
        .as_object()
        .expect("properties")
        .contains_key("work_queue_base_session_id");
    assert!(
        !offered,
        "StartSession still offers work_queue_base_session_id, the removed stack seed"
    );
}

/// `#workqueue` 5/14: a session can be started with a work queue it owns.
#[test]
fn start_session_offers_with_work_queue() {
    // When
    let schema = schema();

    // Then
    assert_eq!(
        schema["properties"]["with_work_queue"]["type"].as_str(),
        Some("boolean"),
        "StartSession offers with_work_queue as a boolean"
    );
}

/// `#target-key` 1/3: forwarding the operator's ssh agent is the agent's to ask for, never a
/// default, and means something only for a session that runs on a target.
#[test]
fn forward_ssh_agent_is_offered_only_together_with_a_target() {
    // When
    let schema = schema();

    // Then it is a boolean the agent may set, and setting it makes `target` required
    assert_eq!(
        schema["properties"]["forward_ssh_agent"]["type"].as_str(),
        Some("boolean"),
        "StartSession offers forward_ssh_agent as a boolean"
    );
    let rule_requiring_a_target = schema["allOf"]
        .as_array()
        .expect("the schema states its conditional requirements in allOf")
        .iter()
        .find(|rule| rule["if"]["properties"]["forward_ssh_agent"]["const"] == true)
        .expect("a rule applies when forward_ssh_agent is true")
        .clone();
    assert_eq!(
        rule_requiring_a_target["then"]["required"],
        serde_json::json!(["target"])
    );
}

#[test]
fn the_forwarding_choice_reaches_the_start_request() {
    // Given a start on a target that asks for the operator's agent
    let args: StartSessionArgs = serde_json::from_value(serde_json::json!({
        "session_type": "claude-cli",
        "target": "host-a/coder/coder-1/ada/devbox",
        "forward_ssh_agent": true,
    }))
    .expect("the arguments parse");

    // When
    let request = args.into_request(a_context());

    // Then the request forwards it
    assert!(request.forward_ssh_agent);
}

/// `#host-launch` 3/5: the explicit many-call retry is the agent's to ask for, never a
/// default, and means something only for a session that runs on a target.
#[test]
fn legacy_connect_is_offered_only_together_with_a_target() {
    // When
    let schema = schema();

    // Then it is a boolean the agent may set, and setting it makes `target` required
    assert_eq!(
        schema["properties"]["legacy_connect"]["type"].as_str(),
        Some("boolean"),
        "StartSession offers legacy_connect as a boolean"
    );
    let rule_requiring_a_target = schema["allOf"]
        .as_array()
        .expect("the schema states its conditional requirements in allOf")
        .iter()
        .find(|rule| rule["if"]["properties"]["legacy_connect"]["const"] == true)
        .expect("a rule applies when legacy_connect is true")
        .clone();
    assert_eq!(
        rule_requiring_a_target["then"]["required"],
        serde_json::json!(["target"])
    );
}

#[test]
fn the_legacy_connect_choice_reaches_the_start_request() {
    // Given a start on a target that asks for the previous many-call path
    let args: StartSessionArgs = serde_json::from_value(serde_json::json!({
        "session_type": "claude-cli",
        "target": "host-a/coder/coder-1/ada/devbox",
        "legacy_connect": true,
    }))
    .expect("the arguments parse");

    // When
    let request = args.into_request(a_context());

    // Then the request carries it
    assert!(request.legacy_connect);
}

#[test]
fn a_start_without_a_tmux_choice_leaves_it_unset_for_the_daemon_default() {
    // Given a start that says nothing about tmux
    let args: StartSessionArgs = serde_json::from_value(serde_json::json!({
        "session_type": "claude-cli",
    }))
    .expect("the arguments parse");

    // When
    let request = args.into_request(a_context());

    // Then — unset, so the daemon applies its default (tmux on a target, not on this host)
    assert_eq!(request.run_in_tmux, None);
}

#[test]
fn an_explicit_tmux_opt_out_reaches_the_request_as_false() {
    // Given a start that opts out of tmux
    let args: StartSessionArgs = serde_json::from_value(serde_json::json!({
        "session_type": "claude-cli",
        "run_in_tmux": false,
    }))
    .expect("the arguments parse");

    // When
    let request = args.into_request(a_context());

    // Then
    assert_eq!(request.run_in_tmux, Some(false));
}
