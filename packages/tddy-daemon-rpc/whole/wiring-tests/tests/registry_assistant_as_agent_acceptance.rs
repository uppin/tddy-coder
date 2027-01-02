//! An assistant created in the Models & Agents screen is not merely *listed* as an agent — it is
//! usable as one: this daemon's registry is a specialized-agent-def source alongside the builtins
//! and `<tddyhome>/agents/*.yaml`, and `StartSession` accepts its name as `--agent`.
//!
//! These are the two seams `ListAgents` alone cannot prove. `list_agents_allowlist_acceptance.rs`
//! pins the listing half; this suite pins resolution and session start.
//!
//! PRD: docs/ft/web/1-WIP/PRD-2026-08-16-models-and-assistants.md (AC9).

use std::path::PathBuf;
use std::sync::Arc;

use tddy_daemon_kernel::config::DaemonConfig;
use tddy_daemon_rpc::test_util::TestDaemon;
use tddy_discovery::agent_def::{SpecializedAgentDef, SubagentTool};
use tddy_model_registry::{ModelRegistryStore, NewAssistant, NewProvider};
use tddy_rpc::{Code, Request};
use tddy_service::proto::catalog::{CatalogService, ListSubagentsRequest, SubagentInfo};
use tddy_service::proto::models::ProviderKind;
use tddy_service::proto::session::{SessionService as SessionServiceTrait, StartSessionRequest};
use tddy_session_lifecycle::connection_service::DaemonSessionHost;

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

const THIS_DAEMON: &str = "workstation-1";
const VALID_TOKEN: &str = "valid-token";
const OLLAMA_URL: &str = "http://127.0.0.1:11434";

/// The key stored on the provider these assistants are built on.
const THE_PROVIDERS_KEY: &str = "fw-live-secret";

/// The operator `VALID_TOKEN` resolves to — the owner of the registry rows these tests create.
const THE_OPERATOR: &str = "testuser";

/// The daemon config every test here runs against: one mapped user and a non-empty
/// `allowed_agents`, which is the configuration under which a registry assistant used to be
/// rejected outright. Its instance id is pinned to `THIS_DAEMON` — the id the registry store is
/// opened under, as in production — so the qualified ids the daemon mints do not depend on the
/// hostname of whatever machine runs the suite.
const DAEMON_YAML: &str = r#"
daemon_instance_id: "workstation-1"
allowed_tools:
  - path: /bin/true
allowed_agents:
  - id: claude
    label: Claude
"#;

type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// The daemon under test, holding a registry with one Ollama provider.
struct Harness {
    _dir: tempfile::TempDir,
    agents_dir: PathBuf,
    service: TestDaemon,
    store: Arc<ModelRegistryStore>,
}

impl Harness {
    /// Write a `<tddyhome>/agents/<name>.yaml` def — the daemon's other `--agent` source.
    fn given_an_agent_def_named(&self, name: &str) -> PathBuf {
        std::fs::create_dir_all(&self.agents_dir).expect("the agents directory must be creatable");
        let path = self.agents_dir.join(format!("{name}.yaml"));
        std::fs::write(
            &path,
            format!("name: {name}\nmodel: qwen3:32b\nbase_url: \"{OLLAMA_URL}\"\ntools: [READ]\n"),
        )
        .expect("the agent def must be writable");
        path
    }

    /// Ask the registry for an assistant of this name, and answer with how it refused.
    async fn when_creating_an_assistant_named(&self, name: &str) -> String {
        self.store
            .create_assistant(
                NewAssistant {
                    name: name.to_string(),
                    label: "Repo explorer".to_string(),
                    provider_id: "prov-ollama".to_string(),
                    model_id: "qwen3:32b".to_string(),
                    system_prompt: "You explore repositories.".to_string(),
                    tools: vec!["Read".to_string()],
                    replaces: Vec::new(),
                    usage_notes: None,
                },
                THE_OPERATOR,
            )
            .await
            .expect_err("the assistant must be refused")
            .to_string()
    }

    /// Define an assistant on `qwen3:32b` with the given name and tool set, taking nothing over
    /// from the main agent.
    async fn given_an_assistant_named(&self, name: &str, tools: &[&str]) {
        self.given_an_assistant_taking_over(name, tools, &[]).await;
    }

    /// Define an assistant that stands in for `replaces` on the main agent's behalf — the tools a
    /// session that attaches it stops being able to call itself.
    async fn given_an_assistant_taking_over(&self, name: &str, tools: &[&str], replaces: &[&str]) {
        self.store
            .create_assistant(
                NewAssistant {
                    name: name.to_string(),
                    label: "Repo explorer".to_string(),
                    provider_id: "prov-ollama".to_string(),
                    model_id: "qwen3:32b".to_string(),
                    system_prompt: "You explore repositories.".to_string(),
                    tools: tools.iter().map(|t| t.to_string()).collect(),
                    replaces: replaces.iter().map(|t| t.to_string()).collect(),
                    usage_notes: None,
                },
                THE_OPERATOR,
            )
            .await
            .expect("the assistant must be created");
    }

    /// What this daemon advertises as attachable to a session — the rows the web's agent picker and
    /// a peer's remote-id resolution both read.
    async fn when_listing_the_subagents_it_offers(&self) -> Vec<SubagentInfo> {
        self.service
            .list_subagents(Request::direct(ListSubagentsRequest {}))
            .await
            .expect("ListSubagents must succeed")
            .into_inner()
            .subagents
    }

    /// Start a session as `agent` against a project that does not exist, so the outcome reports
    /// how far the request got: rejected at the agent gate, or past it.
    async fn when_starting_a_session_as(&self, agent: &str) -> tddy_rpc::Status {
        self.service
            .start_session(Request::direct(StartSessionRequest {
                session_token: VALID_TOKEN.to_string(),
                session_type: "tool".to_string(),
                tool_path: "/bin/true".to_string(),
                project_id: "no-such-project".to_string(),
                agent: agent.to_string(),
                ..Default::default()
            }))
            .await
            .expect_err("no project exists, so no session can actually start")
    }
}

async fn a_daemon_with_a_registry() -> Harness {
    let dir = tempfile::tempdir().expect("a tempdir for the daemon's data");
    let config_path = dir.path().join("daemon.yaml");
    std::fs::write(&config_path, DAEMON_YAML).expect("write the daemon config");
    std::fs::write(
        std::path::Path::new(&(config_path))
            .parent()
            .expect("a config directory")
            .join("users.yaml"),
        "- github_user: \"testuser\"\n  os_user: \"testdev\"\n",
    )
    .unwrap();
    let config = DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &config_path)
        .expect("the daemon config must parse");

    // The registry's name space and the daemon's def resolution read the same `<tddyhome>/agents`,
    // as they do in production — the store is opened on the directory `DaemonSessionHost`
    // resolves YAML defs from.
    let agents_dir = dir.path().join("agents");
    let store = Arc::new(
        ModelRegistryStore::open_on(
            &dir.path().join("models.db"),
            THIS_DAEMON,
            &agents_dir,
            std::sync::Arc::new(tddy_fs_testing::DiskFs),
            // The same def source the daemon's session host resolves `--agent` through.
            std::sync::Arc::new(tddy_discovery_api::api::agent_def::DirectoryAgentDefs),
        )
        .await
        .expect("open the registry store")
        .reserving_agent_ids(config.allowed_agents().iter().map(|a| a.id.clone())),
    );
    store
        .create_provider(
            NewProvider {
                kind: ProviderKind::Ollama,
                label: "Workstation Ollama".to_string(),
                base_url: OLLAMA_URL.to_string(),
                api_key: Some(THE_PROVIDERS_KEY.to_string()),
            },
            THE_OPERATOR,
        )
        .await
        .expect("the provider must be created");

    let tddy_data_dir = dir.path().to_path_buf();
    let sessions_base = tddy_data_dir.clone();
    let sessions_base_resolver: SessionsBaseResolver =
        Arc::new(move |_| Some(sessions_base.clone()));
    let user_resolver: UserResolver =
        Arc::new(|token| (token == VALID_TOKEN).then(|| "testuser".to_string()));
    let service = TestDaemon::from_host(
        DaemonSessionHost::new(
            tddy_fs_testing::disk_fs(),
            config.clone(),
            sessions_base_resolver,
            tddy_data_dir,
            user_resolver,
            None,
            tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
            tddy_session_lifecycle::peer_routing::PeerRouting::local_only(&config),
            Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
            Arc::new(
                tddy_session_lifecycle::claude_cli_session::CliSessionManager::new(
                    tddy_fs_testing::disk_fs(),
                ),
            ),
            tddy_session_lifecycle::test_util::builtin_coding_agents(&tddy_fs_testing::disk_fs()),
            tddy_session_lifecycle_testing::a_host_assembly(),
        )
        .with_session_tools(tddy_tool_engine::session_tools())
        .with_harness_profiles(std::sync::Arc::new(
            tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
        ))
        .with_model_registry(store.clone()),
    );

    Harness {
        _dir: dir,
        agents_dir,
        service,
        store,
    }
}

/// The resolved def for `name`, or a panic naming what the daemon could resolve instead.
fn def_named(defs: &[SpecializedAgentDef], name: &str) -> SpecializedAgentDef {
    defs.iter()
        .find(|d| d.name == name)
        .unwrap_or_else(|| {
            panic!(
                "'{name}' is not a resolvable agent def; the daemon resolved: {:?}",
                defs.iter().map(|d| &d.name).collect::<Vec<_>>()
            )
        })
        .clone()
}

// ---------------------------------------------------------------------------
// Specs
// ---------------------------------------------------------------------------

#[tokio::test]
async fn a_registry_assistant_resolves_as_an_agent_def_carrying_its_model_endpoint_and_tools() {
    // Given
    let harness = a_daemon_with_a_registry().await;
    harness
        .given_an_assistant_named("repo-explorer", &["Read", "Grep"])
        .await;

    // When
    let defs = harness
        .service
        .resolvable_agent_defs()
        .await
        .expect("the daemon must resolve its agent defs");

    // Then
    let explorer = def_named(&defs, "repo-explorer");
    assert_eq!(explorer.model, "qwen3:32b");
    assert_eq!(explorer.base_url, OLLAMA_URL);
    assert_eq!(explorer.tools, vec![SubagentTool::Read, SubagentTool::Grep]);
    assert_eq!(
        explorer.system_prompt.as_deref(),
        Some("You explore repositories.")
    );
}

#[tokio::test]
async fn a_registry_assistant_resolves_as_a_def_that_withdraws_the_tools_it_takes_over() {
    // Given an assistant defined to take over the main agent's search tools
    let harness = a_daemon_with_a_registry().await;
    harness
        .given_an_assistant_taking_over("repo-explorer", &["Read"], &["Grep", "Glob"])
        .await;

    // When
    let defs = harness
        .service
        .resolvable_agent_defs()
        .await
        .expect("the daemon must resolve its agent defs");

    // Then the def a seeded roster is built from carries the takeover: without it the main agent
    // keeps Grep and Glob, and nothing ever routes a search to this assistant
    assert_eq!(
        def_named(&defs, "repo-explorer").replaces,
        vec!["Grep".to_string(), "Glob".to_string()]
    );
}

#[tokio::test]
async fn the_def_a_session_is_started_from_carries_its_providers_credential() {
    // Given an assistant on a provider that authenticates
    let harness = a_daemon_with_a_registry().await;
    harness
        .given_an_assistant_named("repo-explorer", &["Read"])
        .await;

    // When the daemon resolves what to start a session as
    let def = harness
        .service
        .agent_def_for_spawn("repo-explorer", THE_OPERATOR)
        .await
        .expect("the daemon must resolve the def")
        .expect("the registry defines this agent");

    // Then — without it the session starts "successfully" and 401s on every model call
    assert_eq!(def.api_key.as_deref(), Some(THE_PROVIDERS_KEY));
}

#[tokio::test]
async fn the_defs_listed_to_every_operator_carry_no_credential_at_all() {
    // Given the same assistant
    let harness = a_daemon_with_a_registry().await;
    harness
        .given_an_assistant_named("repo-explorer", &["Read"])
        .await;

    // When the listing path resolves them — `ListAgents` answers whoever asks
    let defs = harness
        .service
        .resolvable_agent_defs()
        .await
        .expect("the daemon must resolve its agent defs");

    // Then a key has no business in a fleet-wide listing
    assert_eq!(def_named(&defs, "repo-explorer").api_key, None);
}

#[tokio::test]
async fn the_registry_is_a_def_source_alongside_the_agents_directory() {
    // Given
    let harness = a_daemon_with_a_registry().await;
    harness
        .given_an_assistant_named("repo-explorer", &["Read"])
        .await;

    // When
    let defs = harness
        .service
        .resolvable_agent_defs()
        .await
        .expect("the daemon must resolve its agent defs");

    // Then
    let names: Vec<&str> = defs.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(names, vec!["repo-explorer"]);
}

#[tokio::test]
async fn an_assistant_cannot_be_created_under_the_name_of_an_agents_directory_def() {
    // Given a def this daemon already resolves `--agent repo-explorer` to
    let harness = a_daemon_with_a_registry().await;
    let def_file = harness.given_an_agent_def_named("repo-explorer");

    // When an assistant asks for the same name
    let refusal = harness
        .when_creating_an_assistant_named("repo-explorer")
        .await;

    // Then it is refused naming the def in the way — a registry assistant wins the tie, so
    // admitting it would have stopped the operator's own def resolving, silently
    assert_eq!(
        refusal,
        format!(
            "invalid name: 'repo-explorer' is defined by the agent def {}",
            def_file.display()
        )
    );
}

#[tokio::test]
async fn start_session_accepts_a_registry_assistant_as_its_agent() {
    // Given — an allowlist that does not contain the assistant's name
    let harness = a_daemon_with_a_registry().await;
    harness
        .given_an_assistant_named("repo-explorer", &["Read"])
        .await;

    // When
    let status = harness.when_starting_a_session_as("repo-explorer").await;

    // Then — the request got past the agent gate and failed on the project instead
    assert_eq!(status.code, Code::NotFound);
    assert_eq!(
        status.message,
        "project not found locally or on any peer: no-such-project"
    );
}

#[tokio::test]
async fn start_session_still_rejects_an_agent_that_is_neither_allowlisted_nor_an_assistant() {
    // Given
    let harness = a_daemon_with_a_registry().await;
    harness
        .given_an_assistant_named("repo-explorer", &["Read"])
        .await;

    // When
    let status = harness.when_starting_a_session_as("ghost-explorer").await;

    // Then
    assert_eq!(status.code, Code::InvalidArgument);
    assert!(
        status.message.contains("ghost-explorer"),
        "the refusal must name the agent that was asked for; got: {}",
        status.message
    );
}

/// The row for `name`, or a panic naming what the daemon offered instead.
fn subagent_named(subagents: &[SubagentInfo], name: &str) -> SubagentInfo {
    subagents
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| {
            panic!(
                "'{name}' is not offered as a subagent; the daemon offered: {:?}",
                subagents.iter().map(|s| &s.name).collect::<Vec<_>>()
            )
        })
        .clone()
}

#[tokio::test]
async fn the_subagents_offered_include_a_registry_assistant() {
    // Given an assistant and no `<tddyhome>/agents` directory at all
    let harness = a_daemon_with_a_registry().await;
    harness
        .given_an_assistant_named("repo-explorer", &["Read"])
        .await;

    // When
    let offered = harness.when_listing_the_subagents_it_offers().await;

    // Then it is offered under its qualified id — the id an attach names it by
    let row = subagent_named(&offered, "repo-explorer");
    assert_eq!(row.agent_id, format!("repo-explorer@{THIS_DAEMON}"));
    assert_eq!(row.daemon_instance_id, THIS_DAEMON);
    assert_eq!(row.label, "Repo explorer");
    assert_eq!(row.model, "qwen3:32b");
    assert_eq!(row.tools, vec!["Read".to_string()]);
    // This one was defined with no takeover, so attaching it withdraws nothing — the operator who
    // ticked no takeover box must not have one invented for them.
    assert!(
        row.replaces.is_empty(),
        "an assistant defined with no takeover replaces nothing; got: {:?}",
        row.replaces
    );
}

#[tokio::test]
async fn the_subagents_offered_carry_the_main_agent_tools_an_assistant_takes_over() {
    // Given an assistant that stands in for two of the main agent's tools
    let harness = a_daemon_with_a_registry().await;
    harness
        .given_an_assistant_taking_over("repo-explorer", &["Read"], &["Grep", "Glob"])
        .await;

    // When
    let offered = harness.when_listing_the_subagents_it_offers().await;

    // Then the offer names the takeover, which is what the picker shows the operator before they
    // attach it and what `tddy-tools` withdraws once they have
    let row = subagent_named(&offered, "repo-explorer");
    assert_eq!(row.replaces, vec!["Grep".to_string(), "Glob".to_string()]);
    assert_eq!(row.tools, vec!["Read".to_string()]);
}

#[tokio::test]
async fn the_subagents_offered_include_both_def_sources() {
    // Given one def from each source
    let harness = a_daemon_with_a_registry().await;
    harness.given_an_agent_def_named("yaml-explorer");
    harness
        .given_an_assistant_named("repo-explorer", &["Read"])
        .await;

    // When
    let offered = harness.when_listing_the_subagents_it_offers().await;

    // Then the picker sees the whole of what this daemon can attach, from both sources
    let mut names: Vec<&str> = offered.iter().map(|s| s.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, vec!["repo-explorer", "yaml-explorer"]);
}

#[tokio::test]
async fn what_is_offered_is_exactly_what_can_be_attached() {
    // Given an assistant, which `roster_record_for_agent_id` resolves against the same def source
    let harness = a_daemon_with_a_registry().await;
    harness
        .given_an_assistant_named("repo-explorer", &["Read"])
        .await;

    // When
    let offered = harness.when_listing_the_subagents_it_offers().await;
    let resolvable = harness
        .service
        .resolvable_agent_defs()
        .await
        .expect("the daemon must resolve its agent defs");

    // Then the advertisement and the resolution cannot disagree: a row offered but unattachable
    // sends an operator to an INVALID_ARGUMENT, and one attachable but unoffered is invisible —
    // which is the bug this pins.
    let mut offered_names: Vec<&str> = offered.iter().map(|s| s.name.as_str()).collect();
    let mut resolvable_names: Vec<&str> = resolvable.iter().map(|d| d.name.as_str()).collect();
    offered_names.sort_unstable();
    resolvable_names.sort_unstable();
    assert_eq!(offered_names, resolvable_names);
}
