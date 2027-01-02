//! Acceptance tests: splitting a session's *codebase* placement from its *agent* placement.
//!
//! `StartSessionRequest.codebase_daemon_instance_id` names the daemon whose filesystem holds the
//! session's git worktree. Empty or self-matching keeps today's co-located behaviour; naming a
//! different eligible daemon makes the session split — the agent runs here with no repository on
//! disk and reaches the worktree only through `mcp__tddy-tools__*` over LiveKit.
//!
//! Split placement is refused unless `managed_codebase` is set (an agent holding native filesystem
//! tools has nothing to proxy) and the session type is `claude-cli` (cursor-agent cannot enforce a
//! tool allowlist — see docs/dev/TODO.md).
//!
//! These tests need no LiveKit: a `MockEligibleDaemonSource` supplies the peer list and the room
//! slot stays `None`, so a *valid* split request reaches the routing layer and fails there with
//! `FailedPrecondition` while every *invalid* one is rejected earlier with `InvalidArgument`. That
//! two-code split is the assertion axis, mirroring `relay_peer_forwarding_acceptance.rs`.
//!
//! PRD: docs/ft/daemon/remote-managed-worktree.md.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use prost::Message;
use tddy_daemon_extensions::PeerForwarder;
use tddy_daemon_kernel::config::DaemonConfig;
use tddy_daemon_kernel::peer_calls::forward_start_session_relaying;
use tddy_daemon_kernel::peer_forwarding::CommonRoom;
use tddy_daemon_livekit::livekit_peer_discovery::LiveKitDiscoveryHandles;
use tddy_host_service::multi_host::{DaemonInstanceId, EligibleDaemonInfo, EligibleDaemonSource};
use tddy_rpc::{Request, Status};
use tddy_service::proto::session::start_session_event::Event;
use tddy_service::proto::session::{
    DeleteSessionRequest, SessionService as SessionServiceTrait, StartKeepAlive, StartSessionEvent,
    StartSessionRequest, StartSessionResponse,
};
use tddy_session_lifecycle::claude_cli_session::CliSessionManager;
use tddy_session_lifecycle::connection_service::{
    classify_codebase_placement, CodebasePlacement, DaemonSessionHost,
};
use tddy_session_lifecycle::test_util::{TestDaemon, TEST_TOKEN};

type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

const LOCAL_INSTANCE_ID: &str = "laptop-a";
const CODEBASE_PEER_ID: &str = "workstation-b";
const UNKNOWN_PEER_ID: &str = "nowhere-9";
const PROJECT_ID: &str = "019d105b-ac0f-78d3-9a89-409731145a36";

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

struct MockEligibleDaemonSource {
    ids: Vec<String>,
}

impl EligibleDaemonSource for MockEligibleDaemonSource {
    fn list_eligible_daemons(&self) -> Vec<EligibleDaemonInfo> {
        self.ids
            .iter()
            .map(|id| EligibleDaemonInfo {
                instance_id: DaemonInstanceId(id.clone()),
                label: id.clone(),
            })
            .collect()
    }
}

fn test_config() -> DaemonConfig {
    let yaml = format!(
        r#"
users:
  - github_user: "testuser"
    os_user: "testuser"
daemon_instance_id: "{LOCAL_INSTANCE_ID}"
"#
    );
    serde_yaml::from_str(&yaml).expect("config must parse")
}

fn user_resolver_valid() -> UserResolver {
    Arc::new(|token| {
        if token == TEST_TOKEN {
            Some("testuser".to_string())
        } else {
            None
        }
    })
}

/// A service that knows `workstation-b` as an eligible peer but holds no LiveKit room, so a valid
/// split request gets as far as routing and then fails there.
fn service_with_known_codebase_peer(sessions_base: PathBuf) -> TestDaemon {
    service_with_known_codebase_peer_and_config(sessions_base, test_config())
}

fn service_with_known_codebase_peer_and_config(
    sessions_base: PathBuf,
    config: DaemonConfig,
) -> TestDaemon {
    let resolver: SessionsBaseResolver = {
        let base = sessions_base.clone();
        Arc::new(move |_| Some(base.clone()))
    };
    let discovery = LiveKitDiscoveryHandles {
        eligible_daemon_source: Arc::new(MockEligibleDaemonSource {
            ids: vec![CODEBASE_PEER_ID.to_string()],
        }) as Arc<dyn EligibleDaemonSource>,
        common_room_livekit_room: Arc::new(tokio::sync::RwLock::new(None)),
    };
    TestDaemon::from_arc(Arc::new(
        DaemonSessionHost::new(
            tddy_fs_testing::disk_fs(),
            config.clone(),
            resolver,
            sessions_base,
            user_resolver_valid(),
            None,
            tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
            tddy_daemon_livekit::peer_routing::peer_routing_over(&config, Some(discovery)),
            Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
            Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs())),
            tddy_session_lifecycle::test_util::builtin_coding_agents(&tddy_fs_testing::disk_fs()),
            tddy_session_lifecycle_testing::a_host_assembly(),
        )
        .with_host_git(std::sync::Arc::new(tddy_git::GitCli))
        .with_harness_profiles(std::sync::Arc::new(
            tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
        )),
    ))
}

/// A managed claude-cli start request placing the codebase on `codebase_daemon_instance_id`.
fn a_split_claude_cli_request(codebase_daemon_instance_id: &str) -> StartSessionRequest {
    StartSessionRequest {
        session_token: TEST_TOKEN.to_string(),
        project_id: PROJECT_ID.to_string(),
        session_type: "claude-cli".to_string(),
        model: "claude-opus-5".to_string(),
        managed_codebase: true,
        codebase_daemon_instance_id: codebase_daemon_instance_id.to_string(),
        ..Default::default()
    }
}

/// An agent def under `<tddyhome>/agents`, the only place a YAML-defined agent resolves from. The
/// fixture passes one temp dir as both the sessions base and the daemon's data dir, so this writes
/// into the directory the service actually reads.
fn an_agent_def_on_this_host(tddy_data_dir: &Path, name: &str) {
    let agents = tddy_data_dir.join("agents");
    std::fs::create_dir_all(&agents).expect("create agents dir");
    std::fs::write(
        agents.join(format!("{name}.yaml")),
        format!(
            "name: {name}\nmodel: qwen2.5-coder:7b\nbase_url: http://127.0.0.1:11434/v1\nreplaces:\n  - Grep\n"
        ),
    )
    .expect("write agent def");
}

// ---------------------------------------------------------------------------
// classify_codebase_placement — the pure validation core
// ---------------------------------------------------------------------------

#[test]
fn an_empty_codebase_daemon_is_co_located() {
    // When
    let placement =
        classify_codebase_placement(LOCAL_INSTANCE_ID, "", &[], true, "claude-cli", true);

    // Then — every session created before this feature existed takes exactly this path
    assert_eq!(placement, Ok(CodebasePlacement::CoLocated));
}

#[test]
fn a_codebase_daemon_matching_the_local_instance_is_co_located() {
    // When
    let placement = classify_codebase_placement(
        LOCAL_INSTANCE_ID,
        LOCAL_INSTANCE_ID,
        &[CODEBASE_PEER_ID.to_string()],
        true,
        "claude-cli",
        true,
    );

    // Then — naming your own daemon is the explicit spelling of "co-located", not a split
    assert_eq!(placement, Ok(CodebasePlacement::CoLocated));
}

#[test]
fn a_known_peer_with_managed_codebase_on_a_claude_cli_session_is_a_split_placement() {
    // When
    let placement = classify_codebase_placement(
        LOCAL_INSTANCE_ID,
        CODEBASE_PEER_ID,
        &[CODEBASE_PEER_ID.to_string()],
        true,
        "claude-cli",
        true,
    );

    // Then
    assert_eq!(
        placement,
        Ok(CodebasePlacement::Split {
            codebase_instance_id: CODEBASE_PEER_ID.to_string(),
        })
    );
}

#[test]
fn a_split_placement_without_managed_codebase_is_rejected_naming_the_flag() {
    // When
    let error = classify_codebase_placement(
        LOCAL_INSTANCE_ID,
        CODEBASE_PEER_ID,
        &[CODEBASE_PEER_ID.to_string()],
        false,
        "claude-cli",
        true,
    )
    .expect_err("a split placement without managed_codebase must be refused");

    // Then — an agent that kept its native filesystem tools has nothing to proxy through
    assert!(
        error.contains("managed_codebase"),
        "the refusal must name the missing flag so the caller can fix it; got '{error}'"
    );
}

#[test]
fn a_split_placement_on_a_cursor_cli_session_is_rejected_naming_the_session_type() {
    // When
    let error = classify_codebase_placement(
        LOCAL_INSTANCE_ID,
        CODEBASE_PEER_ID,
        &[CODEBASE_PEER_ID.to_string()],
        true,
        "cursor-cli",
        false,
    )
    .expect_err("cursor-cli cannot be split in v1");

    // Then — cursor-agent has no tool-allowlist mechanism, so managed codebase is unenforceable
    assert!(
        error.contains("cursor-cli"),
        "the refusal must name the offending session type; got '{error}'"
    );
}

#[test]
fn a_split_placement_on_a_tool_session_is_rejected_naming_the_session_type() {
    // When
    let error = classify_codebase_placement(
        LOCAL_INSTANCE_ID,
        CODEBASE_PEER_ID,
        &[CODEBASE_PEER_ID.to_string()],
        true,
        "tool",
        false,
    )
    .expect_err("tddy-coder sessions cannot be split in v1");

    // Then
    assert!(
        error.contains("tool"),
        "the refusal must name the offending session type; got '{error}'"
    );
}

#[test]
fn an_unknown_codebase_daemon_is_rejected_naming_the_id_and_the_common_room() {
    // Given a peer list that does not contain the requested daemon
    let eligible = [CODEBASE_PEER_ID.to_string()];

    // When
    let error = classify_codebase_placement(
        LOCAL_INSTANCE_ID,
        UNKNOWN_PEER_ID,
        &eligible,
        true,
        "claude-cli",
        true,
    )
    .expect_err("an unreachable codebase daemon must be refused");

    // Then — matching `classify_peer_route`'s error shape, which names both so an operator knows
    // where to look
    assert!(
        error.contains(UNKNOWN_PEER_ID),
        "the refusal must name the unreachable daemon; got '{error}'"
    );
    assert!(
        error.contains("livekit.common_room"),
        "the refusal must point at the config key that governs peer visibility; got '{error}'"
    );
}

// ---------------------------------------------------------------------------
// StartSession — the request-level contract
// ---------------------------------------------------------------------------

#[tokio::test]
async fn start_session_with_a_codebase_daemon_but_without_managed_codebase_is_refused() {
    // Given
    let sessions_tmp = tempfile::tempdir().unwrap();
    let service = service_with_known_codebase_peer(sessions_tmp.path().to_path_buf());
    let request = StartSessionRequest {
        managed_codebase: false,
        ..a_split_claude_cli_request(CODEBASE_PEER_ID)
    };

    // When
    let status = service
        .start_session(Request::direct(request))
        .await
        .expect_err("split placement without managed_codebase must be refused");

    // Then — rejected as a malformed request, not silently downgraded to a co-located session
    assert_eq!(
        status.code(),
        tddy_rpc::Code::InvalidArgument,
        "expected InvalidArgument; got {:?}: {}",
        status.code(),
        status.message()
    );
    assert!(
        status.message().contains("managed_codebase"),
        "the refusal must name the missing flag; got '{}'",
        status.message()
    );
}

#[tokio::test]
async fn start_session_with_a_codebase_daemon_on_a_cursor_cli_session_is_refused() {
    // Given
    let sessions_tmp = tempfile::tempdir().unwrap();
    let service = service_with_known_codebase_peer(sessions_tmp.path().to_path_buf());
    let request = StartSessionRequest {
        session_type: "cursor-cli".to_string(),
        ..a_split_claude_cli_request(CODEBASE_PEER_ID)
    };

    // When
    let status = service
        .start_session(Request::direct(request))
        .await
        .expect_err("cursor-cli split placement must be refused in v1");

    // Then
    assert_eq!(
        status.code(),
        tddy_rpc::Code::InvalidArgument,
        "expected InvalidArgument; got {:?}: {}",
        status.code(),
        status.message()
    );
    assert!(
        status.message().contains("cursor-cli"),
        "the refusal must name the offending session type; got '{}'",
        status.message()
    );
}

#[tokio::test]
async fn start_session_with_an_unknown_codebase_daemon_is_refused() {
    // Given
    let sessions_tmp = tempfile::tempdir().unwrap();
    let service = service_with_known_codebase_peer(sessions_tmp.path().to_path_buf());

    // When
    let status = service
        .start_session(Request::direct(a_split_claude_cli_request(UNKNOWN_PEER_ID)))
        .await
        .expect_err("an unreachable codebase daemon must be refused");

    // Then
    assert_eq!(
        status.code(),
        tddy_rpc::Code::InvalidArgument,
        "expected InvalidArgument; got {:?}: {}",
        status.code(),
        status.message()
    );
    assert!(
        status.message().contains(UNKNOWN_PEER_ID),
        "the refusal must name the unreachable daemon; got '{}'",
        status.message()
    );
}

// ---------------------------------------------------------------------------
// Seeding a split session's agent roster at start
// ---------------------------------------------------------------------------
//
// An agent is placeable on any host. One co-located with the authoritative worktree reads that
// worktree directly; one anywhere else reads a clone the session's worktree sync keeps current and
// proxies its writes back. Neither of those depends on *where the codebase is*, so a split placement
// withdraws nothing from `specialized_agents` — it only decides which host the roster and the clone
// end up on.
//
// What a split placement still refuses is work with no host-independent meaning: a workflow
// recipe resolves `TDDY_REPO_DIR` on the daemon running the agent, which a split session does not
// have. A sandbox, by contrast, confines the codebase half on a split placement (the host holding
// the checkout), so it is admissible — see `a_split_start_asking_for_a_sandbox_is_admitted_and_fails_over_the_missing_room`.
//
// The fixture holds no LiveKit room, so the two codes say everything: `InvalidArgument` means the
// daemon refused the combination outright, `FailedPrecondition` means it accepted it and got as far
// as looking for the codebase host.

#[tokio::test]
async fn a_split_start_seeding_an_agent_of_this_host_is_not_refused_over_the_seed() {
    // Given a split request seeding an agent this daemon defines
    let sessions_tmp = tempfile::tempdir().unwrap();
    an_agent_def_on_this_host(sessions_tmp.path(), "fastcontext");
    let service = service_with_known_codebase_peer(sessions_tmp.path().to_path_buf());
    let request = StartSessionRequest {
        specialized_agents: vec!["fastcontext".to_string()],
        ..a_split_claude_cli_request(CODEBASE_PEER_ID)
    };

    // When
    let status = service
        .start_session(Request::direct(request))
        .await
        .expect_err("no room is connected here, so even an admissible split start cannot complete");

    // Then — the seed was admitted and the start went looking for the codebase host, which is the
    // only thing that reaches this failure; a refusal of the combination would be InvalidArgument
    assert_eq!(
        status.code(),
        tddy_rpc::Code::FailedPrecondition,
        "a seeded agent must not make a valid placement a bad request; got {:?}: {}",
        status.code(),
        status.message()
    );
    assert!(
        !status.message().contains("fastcontext"),
        "the start must fail over the missing room, not over the seed it named; got '{}'",
        status.message()
    );
}

#[tokio::test]
async fn a_split_start_seeding_an_agent_no_host_defines_is_refused_naming_that_agent() {
    // Given a split request seeding a name nothing resolves — no def on this host, and no daemon
    // qualifier pointing at one anywhere else
    let sessions_tmp = tempfile::tempdir().unwrap();
    let service = service_with_known_codebase_peer(sessions_tmp.path().to_path_buf());
    let request = StartSessionRequest {
        specialized_agents: vec!["ghost-agent".to_string()],
        ..a_split_claude_cli_request(CODEBASE_PEER_ID)
    };

    // When
    let status = service
        .start_session(Request::direct(request))
        .await
        .expect_err("a seed that resolves to nothing must fail the start, not be dropped");

    // Then — a bad request rather than a precondition failure, which is also what says the codebase
    // host was never contacted: reaching it in this fixture is what produces FailedPrecondition
    assert_eq!(
        status.code(),
        tddy_rpc::Code::InvalidArgument,
        "expected InvalidArgument; got {:?}: {}",
        status.code(),
        status.message()
    );
    assert!(
        status.message().contains("ghost-agent"),
        "the refusal must name the agent it could not resolve; got '{}'",
        status.message()
    );
}

#[tokio::test]
async fn a_split_start_asking_for_a_semantic_index_is_not_refused_over_the_index() {
    // Given a split request that also asks for a semantic index
    let sessions_tmp = tempfile::tempdir().unwrap();
    let service = service_with_known_codebase_peer(sessions_tmp.path().to_path_buf());
    let request = StartSessionRequest {
        semantic_index: true,
        ..a_split_claude_cli_request(CODEBASE_PEER_ID)
    };

    // When
    let status = service
        .start_session(Request::direct(request))
        .await
        .expect_err("no room is connected here, so even an admissible split start cannot complete");

    // Then — an index is built where the worktree is, and on a split session that host is the
    // codebase host, so the request is admissible and the start goes looking for it
    assert_eq!(
        status.code(),
        tddy_rpc::Code::FailedPrecondition,
        "a semantic index must not make a valid placement a bad request; got {:?}: {}",
        status.code(),
        status.message()
    );
    assert!(
        !status.message().contains("semantic"),
        "the start must fail over the missing room, not over the index it asked for; got '{}'",
        status.message()
    );
}

#[tokio::test]
async fn a_split_start_carrying_a_workflow_recipe_is_still_refused_naming_the_field() {
    // Given a split request that also names a workflow recipe
    let sessions_tmp = tempfile::tempdir().unwrap();
    let service = service_with_known_codebase_peer(sessions_tmp.path().to_path_buf());
    let request = StartSessionRequest {
        recipe: "plan-tdd-one-shot".to_string(),
        ..a_split_claude_cli_request(CODEBASE_PEER_ID)
    };

    // When
    let status = service
        .start_session(Request::direct(request))
        .await
        .expect_err("a recipe needs a repository beside the agent, which a split session lacks");

    // Then
    assert_eq!(
        status.code(),
        tddy_rpc::Code::InvalidArgument,
        "expected InvalidArgument; got {:?}: {}",
        status.code(),
        status.message()
    );
    assert!(
        status.message().contains("recipe"),
        "the refusal must name the field it refused; got '{}'",
        status.message()
    );
}

#[tokio::test]
async fn a_split_start_asking_for_a_sandbox_is_admitted_and_fails_over_the_missing_room() {
    // Given a split request that also asks to be sandboxed. On a split placement the sandbox
    // confines the codebase half (the host holding the checkout), not the agent half, so the
    // combination is admissible: the flag forwards to the codebase host's workspace start, which
    // is where the workspace tool sandbox lives. This fixture holds no LiveKit room, so an
    // admissible split start gets as far as routing and then fails there — the same code split as
    // `semantic_index` and `specialized_agents` above.
    let sessions_tmp = tempfile::tempdir().unwrap();
    let service = service_with_known_codebase_peer(sessions_tmp.path().to_path_buf());
    let request = StartSessionRequest {
        sandbox: true,
        ..a_split_claude_cli_request(CODEBASE_PEER_ID)
    };

    // When
    let status = service
        .start_session(Request::direct(request))
        .await
        .expect_err("no room is connected here, so even an admissible split start cannot complete");

    // Then — the request was well-formed, so this is a precondition failure rather than an
    // argument error: the distinction is what tells an operator whether to fix the request or
    // the deployment. A refusal of the combination would be InvalidArgument naming `sandbox`.
    assert_eq!(
        status.code(),
        tddy_rpc::Code::FailedPrecondition,
        "a sandboxed split placement must be admissible; got {:?}: {}",
        status.code(),
        status.message()
    );
    assert!(
        !status.message().contains("sandbox"),
        "the start must fail over the missing room, not over the sandbox it asked for; got '{}'",
        status.message()
    );
}

#[tokio::test]
async fn start_session_with_a_known_codebase_daemon_and_no_livekit_room_fails_precondition() {
    // Given a valid split request whose peer is eligible but unreachable — no room is connected
    let sessions_tmp = tempfile::tempdir().unwrap();
    let service = service_with_known_codebase_peer(sessions_tmp.path().to_path_buf());

    // When
    let status = service
        .start_session(Request::direct(a_split_claude_cli_request(
            CODEBASE_PEER_ID,
        )))
        .await
        .expect_err("a split start with no LiveKit room must fail");

    // Then — the request itself was well-formed, so this is a precondition failure rather than an
    // argument error: the distinction is what tells an operator whether to fix the request or the
    // deployment
    assert_eq!(
        status.code(),
        tddy_rpc::Code::FailedPrecondition,
        "expected FailedPrecondition; got {:?}: {}",
        status.code(),
        status.message()
    );
}

// ---------------------------------------------------------------------------
// A split start has no overall deadline
// ---------------------------------------------------------------------------
//
// A split start is served by the codebase daemon resolving the project and cutting a worktree, work
// that can run for minutes. The forward used to give up at a fixed budget, so it errored while the
// peer was still building and stranded the checkout. Now the forward is a relayed stream that only the
// peer's silence ends: a live codebase host keeps it open with keep-alives for as long as its work
// takes.
//
// The common room is a LiveKit connection this harness does not hold, so the test drives the forward a
// split start makes over a scripted codebase host, on the paused clock.

/// How often the scripted codebase host reports that it is still cutting the worktree.
const CODEBASE_KEEP_ALIVE_EVERY: Duration = Duration::from_secs(5);

/// A codebase host whose worktree cut takes `cut_takes`, reporting a keep-alive every
/// [`CODEBASE_KEEP_ALIVE_EVERY`] until it answers with its result.
struct ASlowCodebaseHost {
    cut_takes: Duration,
}

fn a_start_event(event: Event) -> Result<Vec<u8>, Status> {
    Ok(StartSessionEvent { event: Some(event) }.encode_to_vec())
}

#[async_trait::async_trait]
impl PeerForwarder for ASlowCodebaseHost {
    async fn is_connected(&self) -> bool {
        true
    }

    async fn call_unary(
        &self,
        peer_id: &str,
        service: &str,
        method: &str,
        _body: Vec<u8>,
    ) -> Result<Vec<u8>, Status> {
        Err(Status::unimplemented(format!(
            "{peer_id} serves {service}/{method} only as a stream"
        )))
    }

    async fn call_server_stream(
        &self,
        _peer_id: &str,
        _service: &str,
        _method: &str,
        _body: Vec<u8>,
    ) -> Result<tokio::sync::mpsc::Receiver<Result<Vec<u8>, Status>>, Status> {
        let (tx, rx) = tokio::sync::mpsc::channel(8);
        let keep_alives = self.cut_takes.as_secs() / CODEBASE_KEEP_ALIVE_EVERY.as_secs();
        tokio::spawn(async move {
            for _ in 0..keep_alives {
                tokio::time::sleep(CODEBASE_KEEP_ALIVE_EVERY).await;
                let keep_alive = Event::KeepAlive(StartKeepAlive {
                    activity: "worktree".to_string(),
                });
                if tx.send(a_start_event(keep_alive)).await.is_err() {
                    return;
                }
            }
            let result = Event::Result(StartSessionResponse {
                session_id: "ws-1".to_string(),
                ..Default::default()
            });
            let _ = tx.send(a_start_event(result)).await;
        });
        Ok(rx)
    }
}

#[tokio::test(start_paused = true)]
async fn a_split_start_outlives_the_old_budget_while_the_codebase_host_keeps_it_alive() {
    // Given a codebase host whose worktree cut runs past the budget the forward used to give up at,
    // keeping the stream alive the whole time
    let config = DaemonConfig::default();
    let old_budget = config.spawn_worker_request_timeout() + config.peer_forward_timeout();
    let room = CommonRoom::new(
        Arc::new(ASlowCodebaseHost {
            cut_takes: old_budget + Duration::from_secs(70),
        }),
        &config,
    );
    let started_at = tokio::time::Instant::now();

    // When the split start's forward runs
    let response = forward_start_session_relaying(
        &room,
        CODEBASE_PEER_ID,
        &StartSessionRequest::default(),
        &|_| {},
    )
    .await
    .expect("a codebase host that keeps the stream alive completes the start");

    // Then its result comes back, after the old budget had already run out
    assert_eq!(response.session_id, "ws-1");
    let elapsed = started_at.elapsed();
    assert!(
        elapsed > old_budget,
        "the start ran for {elapsed:?}, past the old budget of {old_budget:?}"
    );
}

#[tokio::test]
async fn deleting_a_split_session_refuses_while_this_daemon_cannot_reach_the_common_room() {
    // Given a split session on disk, and a daemon with no live common-room connection
    let sessions_tmp = tempfile::tempdir().unwrap();
    let service = service_with_known_codebase_peer(sessions_tmp.path().to_path_buf());
    let session_id = "019d105b-ac0f-78d3-9a89-40973114aa01";
    write_split_session_metadata(sessions_tmp.path(), session_id);

    // When the session is deleted
    let status = service
        .delete_session(Request::direct(DeleteSessionRequest {
            session_token: TEST_TOKEN.to_string(),
            session_id: session_id.to_string(),
        }))
        .await
        .expect_err("a delete that cannot reach the codebase daemon must refuse");

    // Then it refuses rather than continuing. Being unable to *ask* is not the same answer as the
    // peer saying it no longer has the session: the first leaves the worktree's fate unknown, and
    // treating unknown as "already torn down" strands a checkout on a host nobody is watching —
    // which is the very leak the paired teardown exists to prevent.
    assert_eq!(
        status.code(),
        tddy_rpc::Code::FailedPrecondition,
        "expected FailedPrecondition; got {:?}: {}",
        status.code(),
        status.message()
    );
    assert!(
        sessions_tmp
            .path()
            .join("sessions")
            .join(session_id)
            .exists(),
        "the local session must survive a refused delete, so a retry can still reach its worktree"
    );
}

// ---------------------------------------------------------------------------
// Exec-tool refusals — which daemon said no
// ---------------------------------------------------------------------------
//
// A split session's tool calls are served on the *codebase* daemon, but every failure they return
// is rendered in the agent's transcript on the *agent* daemon, where a bare "invalid or expired
// session" reads as if the host the operator is looking at refused. The two likeliest split
// misconfigurations both land in exactly these two refusals — a codebase daemon that has not learned
// the agent daemon's signing key (a session token verifies only against the key its signer
// advertised in the common room), and a GitHub user mapped on the agent host but not on the codebase
// host — so each names the daemon that refused.

/// A stopped split session: paired to a codebase daemon, with no repository of its own.
fn write_split_session_metadata(sessions_base: &std::path::Path, session_id: &str) {
    let session_dir =
        tddy_core::session_lifecycle::unified_session_dir_path(sessions_base, session_id);
    std::fs::create_dir_all(&session_dir).expect("session dir");
    let mut metadata = tddy_core::testing::a_session_metadata()
        .with_session_id(session_id)
        .with_status("exited")
        .build();
    metadata.session_type = Some("claude-cli".to_string());
    metadata.repo_path = None;
    metadata.codebase_daemon_instance_id = Some(CODEBASE_PEER_ID.to_string());
    metadata.codebase_session_id = Some("019d105b-ac0f-78d3-9a89-40973114bb02".to_string());
    tddy_core::write_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir, &metadata)
        .expect("write metadata");
}
