//! Acceptance tests: relay peer forwarding and exec-tool routing (Gap A).
//!
//! AC: `classify_peer_route` (generic rename of `classify_start_session_peer_route`) routes
//! correctly for local, matching-local, known-remote, and unknown-remote cases.
//!
//! AC: `execute_tool` and `list_exec_tools` must classify the `daemon_instance_id` BEFORE
//! session lookup so a non-local peer routes to Forward / errors instead of falling through to
//! local execution. Without a LiveKit room, routing to a known peer returns `failed_precondition`.

use std::path::PathBuf;
use std::sync::Arc;

use tddy_daemon_kernel::config::DaemonConfig;
use tddy_daemon_livekit::livekit_peer_discovery::{
    classify_peer_route, LiveKitDiscoveryHandles, PeerRoute,
};
use tddy_daemon_rpc::test_util::TestDaemon;
use tddy_host_service::multi_host::{DaemonInstanceId, EligibleDaemonInfo, EligibleDaemonSource};
use tddy_rpc::Request;
use tddy_service::proto::exec_tools::{ExecToolService, ExecuteToolRequest, ListExecToolsRequest};
use tddy_session_lifecycle::claude_cli_session::CliSessionManager;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_session_lifecycle::test_util::TEST_TOKEN;

type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

const LOCAL_INSTANCE_ID: &str = "local-relay";
const REMOTE_PEER_ID: &str = "remote-peer-1";
/// A valid UUID-format session_id (doesn't exist in any session dir).
const NONEXISTENT_SESSION_ID: &str = "019d105b-ac0f-78d3-9a89-409731145a36";

/// A test-only eligible daemon source that lists a fixed set of instance IDs as eligible.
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
daemon_instance_id: "{}"
"#,
        LOCAL_INSTANCE_ID
    );
    serde_yaml::from_str(&yaml).expect("config must parse")
}

fn sessions_resolver(base: PathBuf) -> SessionsBaseResolver {
    Arc::new(move |_| Some(base.clone()))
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

fn service_with_known_remote_peer(config: DaemonConfig, sessions_base: PathBuf) -> TestDaemon {
    let room_slot = Arc::new(tokio::sync::RwLock::new(None)); // no LiveKit room
    let discovery = LiveKitDiscoveryHandles {
        eligible_daemon_source: Arc::new(MockEligibleDaemonSource {
            ids: vec![REMOTE_PEER_ID.to_string()],
        }) as Arc<dyn EligibleDaemonSource>,
        common_room_livekit_room: room_slot,
    };
    TestDaemon::from_host(
        DaemonSessionHost::new(
            tddy_fs_testing::disk_fs(),
            config.clone(),
            sessions_resolver(sessions_base.clone()),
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
        .with_session_tools(tddy_tool_engine::session_tools())
        .with_harness_profiles(std::sync::Arc::new(
            tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
        )),
    )
}

// ── classify_peer_route unit tests (new generic name — compile error until renamed) ──────────────

/// AC: `classify_peer_route` with an empty `requested_instance_id` routes `Local`.
#[test]
fn classify_peer_route_empty_requested_id_routes_local() {
    // When / Then
    let result = classify_peer_route(LOCAL_INSTANCE_ID, "", &[]);
    assert_eq!(
        result,
        Ok(PeerRoute::Local),
        "empty requested_instance_id must route Local; got: {:?}",
        result
    );
}

/// AC: `classify_peer_route` when requested id matches local id routes `Local`.
#[test]
fn classify_peer_route_requested_matches_local_routes_local() {
    // When / Then
    let result = classify_peer_route(LOCAL_INSTANCE_ID, LOCAL_INSTANCE_ID, &[]);
    assert_eq!(
        result,
        Ok(PeerRoute::Local),
        "requested_instance_id matching local must route Local; got: {:?}",
        result
    );
}

/// AC: `classify_peer_route` with a known remote id routes `Forward { peer_instance_id }`.
#[test]
fn classify_peer_route_known_remote_id_routes_forward() {
    // Given
    let eligible = vec![REMOTE_PEER_ID.to_string()];

    // When / Then
    let result = classify_peer_route(LOCAL_INSTANCE_ID, REMOTE_PEER_ID, &eligible);
    assert_eq!(
        result,
        Ok(PeerRoute::Forward {
            peer_instance_id: REMOTE_PEER_ID.to_string()
        }),
        "known remote id must route Forward; got: {:?}",
        result
    );
}

/// AC: `classify_peer_route` with an unknown id (not in eligible list) returns `Err`.
#[test]
fn classify_peer_route_unknown_id_returns_err() {
    // When / Then
    let result = classify_peer_route(LOCAL_INSTANCE_ID, "unknown-daemon-xyz", &[]);
    assert!(
        result.is_err(),
        "unknown daemon_instance_id must return Err; got: {:?}",
        result
    );
    let msg = result.unwrap_err();
    assert!(
        msg.contains("unknown-daemon-xyz"),
        "error message must mention the unknown id; got: {:?}",
        msg
    );
}

// ── execute_tool routing ─────────────────────────────────────────────────────────────────────────

/// AC: `execute_tool` with a known non-local `daemon_instance_id` (eligible peer, no room) must
/// return `failed_precondition` — routing is applied before session lookup.
///
/// Currently `execute_tool` ignores `daemon_instance_id` and falls through to local session
/// lookup, which returns `not_found` (wrong). After the fix it returns `failed_precondition`.
#[tokio::test]
async fn execute_tool_with_known_remote_instance_id_returns_failed_precondition_without_room() {
    // Given — service knows about a remote peer but has no LiveKit room connected
    let sessions_tmp = tempfile::tempdir().unwrap();
    let service = service_with_known_remote_peer(test_config(), sessions_tmp.path().to_path_buf());

    // When
    let status = service
        .execute_tool(Request::direct(ExecuteToolRequest {
            session_token: TEST_TOKEN.to_string(),
            session_id: NONEXISTENT_SESSION_ID.to_string(),
            tool_name: "Read".to_string(),
            args_json: r#"{"path":"file.txt"}"#.to_string(),
            daemon_instance_id: REMOTE_PEER_ID.to_string(), // known peer, no LiveKit room,
            conversation_id: String::new(),
        }))
        .await
        .expect_err("execute_tool must fail when forwarding a known remote peer with no room");

    // Then
    assert_eq!(
        status.code(),
        tddy_rpc::Code::FailedPrecondition,
        "execute_tool with known remote daemon_instance_id and no room must return \
         FailedPrecondition; got {:?}: {}",
        status.code(),
        status.message()
    );
}

/// AC: `execute_tool` with an unknown (not eligible) `daemon_instance_id` must return
/// `invalid_argument` — routing is applied and the unknown peer is rejected.
///
/// Currently it falls through to local session lookup (wrong code).
#[tokio::test]
async fn execute_tool_with_unknown_remote_instance_id_returns_invalid_argument() {
    // Given — service has no eligible daemon source (only local is reachable)
    let sessions_tmp = tempfile::tempdir().unwrap();
    let service = TestDaemon::from_host(
        DaemonSessionHost::new(
            tddy_fs_testing::disk_fs(),
            test_config(),
            sessions_resolver(sessions_tmp.path().to_path_buf()),
            sessions_tmp.path().to_path_buf(),
            user_resolver_valid(),
            None,
            tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
            tddy_session_lifecycle::peer_routing::PeerRouting::local_only(&test_config()), // no livekit discovery
            Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
            Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs())),
            tddy_session_lifecycle::test_util::builtin_coding_agents(&tddy_fs_testing::disk_fs()),
            tddy_session_lifecycle_testing::a_host_assembly(),
        )
        .with_session_tools(tddy_tool_engine::session_tools())
        .with_harness_profiles(std::sync::Arc::new(
            tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
        )),
    );

    // When
    let status = service
        .execute_tool(Request::direct(ExecuteToolRequest {
            session_token: TEST_TOKEN.to_string(),
            session_id: NONEXISTENT_SESSION_ID.to_string(),
            tool_name: "Read".to_string(),
            args_json: r#"{"path":"file.txt"}"#.to_string(),
            daemon_instance_id: "totally-unknown-daemon".to_string(), // not in eligible list,
            conversation_id: String::new(),
        }))
        .await
        .expect_err("execute_tool must fail for unknown daemon_instance_id");

    // Then
    assert_eq!(
        status.code(),
        tddy_rpc::Code::InvalidArgument,
        "execute_tool with unknown daemon_instance_id must return InvalidArgument \
         (routing applied before session lookup); got {:?}: {}",
        status.code(),
        status.message()
    );
}

// ── list_exec_tools routing ──────────────────────────────────────────────────────────────────────

/// AC: `list_exec_tools` with a known non-local `daemon_instance_id` (eligible peer, no room)
/// must return `failed_precondition` — routing is applied.
///
/// Currently `list_exec_tools` ignores `daemon_instance_id` and returns the local catalog (wrong).
#[tokio::test]
async fn list_exec_tools_with_known_remote_instance_id_returns_failed_precondition_without_room() {
    // Given — service knows about a remote peer but has no LiveKit room connected
    let sessions_tmp = tempfile::tempdir().unwrap();
    let service = service_with_known_remote_peer(test_config(), sessions_tmp.path().to_path_buf());

    // When
    let status = service
        .list_exec_tools(Request::direct(ListExecToolsRequest {
            session_token: TEST_TOKEN.to_string(),
            daemon_instance_id: REMOTE_PEER_ID.to_string(), // known peer, no room
            ..Default::default()
        }))
        .await
        .expect_err(
            "list_exec_tools must fail when forwarding to a known remote peer with no room",
        );

    // Then
    assert_eq!(
        status.code(),
        tddy_rpc::Code::FailedPrecondition,
        "list_exec_tools with known remote daemon_instance_id and no room must return \
         FailedPrecondition; got {:?}: {}",
        status.code(),
        status.message()
    );
}

/// AC: `list_exec_tools` with an unknown `daemon_instance_id` must return `invalid_argument`.
///
/// Currently it returns Ok with the local tool catalog (routing is not applied).
#[tokio::test]
async fn list_exec_tools_with_unknown_instance_id_returns_invalid_argument() {
    // Given — service has no eligible daemon source
    let sessions_tmp = tempfile::tempdir().unwrap();
    let service = TestDaemon::from_host(
        DaemonSessionHost::new(
            tddy_fs_testing::disk_fs(),
            test_config(),
            sessions_resolver(sessions_tmp.path().to_path_buf()),
            sessions_tmp.path().to_path_buf(),
            user_resolver_valid(),
            None,
            tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
            tddy_session_lifecycle::peer_routing::PeerRouting::local_only(&test_config()), // no livekit discovery
            Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
            Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs())),
            tddy_session_lifecycle::test_util::builtin_coding_agents(&tddy_fs_testing::disk_fs()),
            tddy_session_lifecycle_testing::a_host_assembly(),
        )
        .with_session_tools(tddy_tool_engine::session_tools())
        .with_harness_profiles(std::sync::Arc::new(
            tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
        )),
    );

    // When
    let status = service
        .list_exec_tools(Request::direct(ListExecToolsRequest {
            session_token: TEST_TOKEN.to_string(),
            daemon_instance_id: "totally-unknown-daemon".to_string(),
            ..Default::default()
        }))
        .await
        .expect_err("list_exec_tools must fail for unknown daemon_instance_id");

    // Then
    assert_eq!(
        status.code(),
        tddy_rpc::Code::InvalidArgument,
        "list_exec_tools with unknown daemon_instance_id must return InvalidArgument; \
         got {:?}: {}",
        status.code(),
        status.message()
    );
}
